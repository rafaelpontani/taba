//! The Kafka gateway against a real node (doc 39, "Kafka"), with the protocol written by hand on the gateway's own
//! codec: the port only opens with `gateway.kafka.enabled`, the metadata shows the streams with one broker, a batch
//! produced is fetched back as it was written, the idempotent producer, the offsets, the consumer groups on the
//! stream's groups, SASL/PLAIN with a Taba token and the topic administration. The native clients run the full
//! contract in `connectors/gateway-contract-broker`.

mod common;

use common::TestNode;
use serde_json::{Value, json};
use taba_node::engine::log::{JsonRecord, encode_json_records};
use taba_node::gateway::kafka::codec::{Reader, Writer};
use taba_node::gateway::kafka::error;
use taba_node::storage::log::batch::crc32c;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const ROOT: &str = "raiz-raiz-raiz-raiz-raiz-raiz-raiz-0001";

mod api {
    pub const PRODUCE: i16 = 0;
    pub const FETCH: i16 = 1;
    pub const LIST_OFFSETS: i16 = 2;
    pub const METADATA: i16 = 3;
    pub const OFFSET_COMMIT: i16 = 8;
    pub const OFFSET_FETCH: i16 = 9;
    pub const FIND_COORDINATOR: i16 = 10;
    pub const JOIN_GROUP: i16 = 11;
    pub const HEARTBEAT: i16 = 12;
    pub const LEAVE_GROUP: i16 = 13;
    pub const SYNC_GROUP: i16 = 14;
    pub const DESCRIBE_GROUPS: i16 = 15;
    pub const LIST_GROUPS: i16 = 16;
    pub const SASL_HANDSHAKE: i16 = 17;
    pub const API_VERSIONS: i16 = 18;
    pub const CREATE_TOPICS: i16 = 19;
    pub const DELETE_TOPICS: i16 = 20;
    pub const INIT_PRODUCER_ID: i16 = 22;
    pub const OFFSET_FOR_LEADER_EPOCH: i16 = 23;
    pub const ADD_PARTITIONS_TO_TXN: i16 = 24;
    pub const DESCRIBE_CONFIGS: i16 = 32;
    pub const ALTER_CONFIGS: i16 = 33;
    pub const SASL_AUTHENTICATE: i16 = 36;
    pub const CREATE_PARTITIONS: i16 = 37;
    pub const INCREMENTAL_ALTER_CONFIGS: i16 = 44;
    pub const DESCRIBE_PRODUCERS: i16 = 61;
    pub const DESCRIBE_TRANSACTIONS: i16 = 65;
    pub const LIST_TRANSACTIONS: i16 = 66;
}

async fn kafka_node() -> TestNode {
    TestNode::builder()
        .env("TABA_GATEWAY_KAFKA_ENABLED", "true")
        .env("TABA_GATEWAY_KAFKA_PORT", "0")
        .start()
        .await
}

struct Client {
    stream: TcpStream,
    next: i32,
}

impl Client {
    async fn connect(node: &TestNode) -> Self {
        let addr = node.node.kafka_addr().expect("the Kafka port is open");
        Self {
            stream: TcpStream::connect(addr).await.unwrap(),
            next: 1,
        }
    }

    async fn send(&mut self, api: i16, version: i16, body: &[u8]) -> i32 {
        let correlation = self.next;
        self.next += 1;
        let mut w = Writer::new();
        w.i16(api)
            .i16(version)
            .i32(correlation)
            .nullable_string(Some("test"), false)
            .raw(body);
        let mut frame = (w.buf.len() as i32).to_be_bytes().to_vec();
        frame.extend_from_slice(&w.buf);
        self.stream.write_all(&frame).await.unwrap();
        correlation
    }

    /// The next response: its correlation id and body; `None` when the server closed the connection.
    async fn receive(&mut self) -> Option<(i32, Vec<u8>)> {
        let mut size = [0u8; 4];
        let read = tokio::time::timeout(
            common::events::SAFETY_NET,
            self.stream.read_exact(&mut size),
        )
        .await
        .expect("the server answers");
        read.ok()?;
        let mut body = vec![0u8; i32::from_be_bytes(size) as usize];
        self.stream.read_exact(&mut body).await.ok()?;
        let correlation = i32::from_be_bytes(body[..4].try_into().unwrap());
        Some((correlation, body[4..].to_vec()))
    }

    async fn call(&mut self, api: i16, version: i16, body: &[u8]) -> Vec<u8> {
        let sent = self.send(api, version, body).await;
        let (got, body) = self.receive().await.expect("a response");
        assert_eq!(got, sent, "the answers keep the order of the requests");
        body
    }
}

async fn create_stream(node: &TestNode, name: &str, partitions: u32) {
    let response = node
        .client
        .post(node.client_url("/topics"))
        .json(&json!({ "name": name, "type": "stream", "partitions": partitions }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201, "{}", response.text().await.unwrap());
}

fn batch(texts: &[&str]) -> Vec<u8> {
    let records: Vec<JsonRecord> = texts
        .iter()
        .map(|t| JsonRecord {
            body: format!("\"{t}\"").into_bytes(),
            content_type: None,
            group_id: None,
            headers: Vec::new(),
            tombstone: false,
        })
        .collect();
    encode_json_records(&records, 1_700_000_000_000)
}

/// Sets the idempotent producer fields of a batch and computes its CRC again.
fn idempotent(mut bytes: Vec<u8>, producer: i64, sequence: i32) -> Vec<u8> {
    bytes[43..51].copy_from_slice(&producer.to_be_bytes());
    bytes[51..53].copy_from_slice(&0i16.to_be_bytes());
    bytes[53..57].copy_from_slice(&sequence.to_be_bytes());
    let crc = crc32c(&bytes[21..]);
    bytes[17..21].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn produce_body(topic: &str, partition: i32, acks: i16, records: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.nullable_string(None, false).i16(acks).i32(5000);
    w.array_len(1, false).string(topic, false);
    w.array_len(1, false).i32(partition).bytes(records, false);
    w.buf
}

/// Produce v8 of one partition: (error, base offset).
async fn produce(client: &mut Client, topic: &str, partition: i32, records: &[u8]) -> (i16, i64) {
    let body = client
        .call(
            api::PRODUCE,
            8,
            &produce_body(topic, partition, -1, records),
        )
        .await;
    let mut r = Reader::new(&body);
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    assert_eq!(r.string(false).unwrap(), topic);
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    assert_eq!(r.i32().unwrap(), partition);
    (r.i16().unwrap(), r.i64().unwrap())
}

struct Fetched {
    error: i16,
    high_watermark: i64,
    records: Vec<u8>,
}

/// Fetch v11 of one partition.
async fn fetch(
    client: &mut Client,
    topic: &str,
    partition: i32,
    offset: i64,
    wait_ms: i32,
) -> Fetched {
    let mut w = Writer::new();
    w.i32(-1)
        .i32(wait_ms)
        .i32(1)
        .i32(1 << 20)
        .i8(0)
        .i32(0)
        .i32(-1);
    w.array_len(1, false).string(topic, false);
    w.array_len(1, false)
        .i32(partition)
        .i32(-1)
        .i64(offset)
        .i64(-1)
        .i32(1 << 20);
    w.array_len(0, false).string("", false);
    let body = client.call(api::FETCH, 11, &w.buf).await;
    let mut r = Reader::new(&body);
    let _throttle = r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    let _session = r.i32().unwrap();
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    r.string(false).unwrap();
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    assert_eq!(r.i32().unwrap(), partition);
    let error = r.i16().unwrap();
    let high_watermark = r.i64().unwrap();
    let _last_stable = r.i64().unwrap();
    let _log_start = r.i64().unwrap();
    let _aborted = r.array_len(false).unwrap();
    let _preferred = r.i32().unwrap();
    let records = r
        .nullable_bytes(false)
        .unwrap()
        .unwrap_or_default()
        .to_vec();
    Fetched {
        error,
        high_watermark,
        records,
    }
}

/// UC: UC-GTW-042
#[tokio::test]
async fn the_kafka_port_only_opens_with_the_gateway_on() {
    let node = TestNode::single().await;
    assert!(node.node.kafka_addr().is_none());
}

/// UC: UC-GTW-042
#[tokio::test]
async fn the_metadata_shows_the_streams_with_one_broker() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 3).await;
    let queue = node
        .client
        .post(node.client_url("/topics"))
        .json(&json!({ "name": "jobs", "type": "queue" }))
        .send()
        .await
        .unwrap();
    assert_eq!(queue.status(), 201);
    let mut client = Client::connect(&node).await;
    let mut w = Writer::new();
    w.null_array(false).bool(false).bool(false).bool(false);
    let body = client.call(api::METADATA, 8, &w.buf).await;
    let mut r = Reader::new(&body);
    let _throttle = r.i32().unwrap();
    let brokers = r
        .array(false, |r| {
            let id = r.i32()?;
            let host = r.string(false)?;
            let port = r.i32()?;
            let _rack = r.nullable_string(false)?;
            Ok((id, host, port))
        })
        .unwrap();
    let addr = node.node.kafka_addr().unwrap();
    assert_eq!(
        brokers,
        vec![(0, addr.ip().to_string(), i32::from(addr.port()))]
    );
    assert_eq!(r.nullable_string(false).unwrap().as_deref(), Some("taba"));
    assert_eq!(r.i32().unwrap(), 0);
    let topics = r
        .array(false, |r| {
            let code = r.i16()?;
            let name = r.string(false)?;
            let _internal = r.bool()?;
            let partitions = r.array(false, |r| {
                let _code = r.i16()?;
                let index = r.i32()?;
                let leader = r.i32()?;
                let _epoch = r.i32()?;
                r.array(false, Reader::i32)?;
                r.array(false, Reader::i32)?;
                r.array(false, Reader::i32)?;
                Ok((index, leader))
            })?;
            let _ops = r.i32()?;
            Ok((code, name, partitions))
        })
        .unwrap();
    // Only the streams: the queue is not a Kafka topic.
    assert_eq!(
        topics,
        vec![(
            error::NONE,
            "orders".to_owned(),
            vec![(0, 0), (1, 0), (2, 0)]
        )]
    );
    // A topic asked for by name that does not exist, with the auto-creation off.
    let mut w = Writer::new();
    w.array_len(1, false)
        .string("missing", false)
        .bool(true)
        .bool(false)
        .bool(false);
    let body = client.call(api::METADATA, 8, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array(false, |r| {
        r.i32()?;
        r.string(false)?;
        r.i32()?;
        r.nullable_string(false)?;
        Ok(())
    })
    .unwrap();
    r.nullable_string(false).unwrap();
    r.i32().unwrap();
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    assert_eq!(r.i16().unwrap(), error::UNKNOWN_TOPIC_OR_PARTITION);
    // FindCoordinator: the one broker.
    let mut w = Writer::new();
    w.string("g", false).i8(0);
    let body = client.call(api::FIND_COORDINATOR, 2, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    r.nullable_string(false).unwrap();
    assert_eq!(r.i32().unwrap(), 0);
}

/// UC: UC-GTW-043, UC-GTW-044
#[tokio::test]
async fn a_batch_produced_is_fetched_back_as_written_and_listed_by_offset() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 2).await;
    let mut client = Client::connect(&node).await;
    let first = batch(&["a", "b"]);
    assert_eq!(
        produce(&mut client, "orders", 1, &first).await,
        (error::NONE, 0)
    );
    assert_eq!(
        produce(&mut client, "orders", 1, &batch(&["c"])).await,
        (error::NONE, 2)
    );
    // A partition the stream does not have.
    assert_eq!(
        produce(&mut client, "orders", 7, &batch(&["x"])).await.0,
        error::UNKNOWN_TOPIC_OR_PARTITION
    );
    assert_eq!(
        produce(&mut client, "missing", 0, &batch(&["x"])).await.0,
        error::UNKNOWN_TOPIC_OR_PARTITION
    );

    let fetched = fetch(&mut client, "orders", 1, 0, 0).await;
    assert_eq!(fetched.error, error::NONE);
    assert_eq!(fetched.high_watermark, 3);
    // The batch on disk is the client's, with the offset and the leader epoch the primary gave it.
    assert_eq!(fetched.records[16..first.len()], first[16..]);
    assert_eq!(
        i64::from_be_bytes(fetched.records[..8].try_into().unwrap()),
        0
    );

    // At the end, the fetch waits `max_wait_ms` and comes back empty: the answer is the signal.
    let empty = fetch(&mut client, "orders", 1, 3, 300).await;
    assert_eq!((empty.error, empty.records.len()), (error::NONE, 0));
    // A fetch that waits gets the records a produce on another connection writes (whether it was already waiting or
    // not: either way the answer has them).
    let mut producer = Client::connect(&node).await;
    let waiting = tokio::spawn(async move {
        let fetched = fetch(&mut client, "orders", 0, 0, 10_000).await;
        (fetched, client)
    });
    assert_eq!(
        produce(&mut producer, "orders", 0, &batch(&["late"]))
            .await
            .0,
        error::NONE
    );
    let (woken, mut client) = waiting.await.unwrap();
    assert!(!woken.records.is_empty());
    // Outside the log.
    assert_eq!(
        fetch(&mut client, "orders", 1, 99, 0).await.error,
        error::OFFSET_OUT_OF_RANGE
    );

    // ListOffsets v5: earliest and latest.
    let mut w = Writer::new();
    w.i32(-1).i8(0).array_len(1, false).string("orders", false);
    w.array_len(2, false)
        .i32(1)
        .i32(-1)
        .i64(-2)
        .i32(1)
        .i32(-1)
        .i64(-1);
    let body = client.call(api::LIST_OFFSETS, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    let offsets = r
        .array(false, |r| {
            let p = r.i32()?;
            let code = r.i16()?;
            let _ts = r.i64()?;
            let offset = r.i64()?;
            let _epoch = r.i32()?;
            Ok((p, code, offset))
        })
        .unwrap();
    assert_eq!(offsets, vec![(1, error::NONE, 0), (1, error::NONE, 3)]);

    // acks=0 has no answer at all: the next answer is the next request's.
    producer
        .send(
            api::PRODUCE,
            8,
            &produce_body("orders", 0, 0, &batch(&["fire"])),
        )
        .await;
    let versions = producer.send(api::API_VERSIONS, 0, &[]).await;
    assert_eq!(producer.receive().await.unwrap().0, versions);
}

/// The batch with its records compressed by `codec` (1 gzip, 4 zstd), as a Kafka client writes it.
fn compressed(plain: &[u8], codec: i16) -> Vec<u8> {
    use std::io::Write;
    let records = &plain[61..];
    let packed = match codec {
        1 => {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(records).unwrap();
            e.finish().unwrap()
        }
        4 => {
            ruzstd::encoding::compress_to_vec(records, ruzstd::encoding::CompressionLevel::Fastest)
        }
        _ => unreachable!(),
    };
    let mut bytes = plain[..61].to_vec();
    bytes.extend_from_slice(&packed);
    let length = i32::try_from(bytes.len() - 12).unwrap();
    bytes[8..12].copy_from_slice(&length.to_be_bytes());
    bytes[21..23].copy_from_slice(&codec.to_be_bytes());
    let crc = crc32c(&bytes[21..]);
    bytes[17..21].copy_from_slice(&crc.to_be_bytes());
    bytes
}

/// UC: UC-GTW-053
#[tokio::test]
async fn a_compressed_batch_is_produced_and_fetched_back_without_compression() {
    let node = kafka_node().await;
    create_stream(&node, "zipped", 1).await;
    let mut client = Client::connect(&node).await;
    let texts: Vec<String> = (0..20)
        .map(|i| format!("record-{i}-{}", "z".repeat(40)))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let plain = batch(&texts);
    assert_eq!(
        produce(&mut client, "zipped", 0, &compressed(&plain, 1)).await,
        (error::NONE, 0)
    );
    assert_eq!(
        produce(&mut client, "zipped", 0, &compressed(&plain, 4)).await,
        (error::NONE, 20)
    );
    let fetched = fetch(&mut client, "zipped", 0, 0, 0).await;
    assert_eq!((fetched.error, fetched.high_watermark), (error::NONE, 40));
    // Each batch is the one the client would have sent without compression: attributes 0, the same records.
    let first = &fetched.records[..plain.len()];
    assert_eq!(&first[21..23], &[0, 0], "no codec on disk");
    assert_eq!(first[61..], plain[61..]);
    let second = &fetched.records[plain.len()..2 * plain.len()];
    assert_eq!(second[61..], plain[61..]);
    assert_eq!(i64::from_be_bytes(second[..8].try_into().unwrap()), 20);
    // A native reader of the stream sees the records too.
    let page: Value = node
        .client_get("/topics/zipped/messages?partition=0&offset=38&maxMessages=5")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(page["messages"].as_array().map(Vec::len), Some(2), "{page}");
}

/// UC: UC-GTW-043
#[tokio::test]
async fn an_idempotent_producer_writes_a_repeated_batch_once() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 1).await;
    let mut client = Client::connect(&node).await;
    let mut w = Writer::new();
    w.nullable_string(None, false).i32(60_000);
    let body = client.call(api::INIT_PRODUCER_ID, 1, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    let producer = r.i64().unwrap();
    assert!(producer > 0);
    let first = idempotent(batch(&["a", "b"]), producer, 0);
    assert_eq!(
        produce(&mut client, "orders", 0, &first).await,
        (error::NONE, 0)
    );
    // The same batch again (a retry): no new records, the same answer.
    assert_eq!(
        produce(&mut client, "orders", 0, &first).await.0,
        error::NONE
    );
    assert_eq!(
        fetch(&mut client, "orders", 0, 0, 0).await.high_watermark,
        2
    );
    // A gap in the sequence.
    let gap = idempotent(batch(&["z"]), producer, 9);
    assert_eq!(
        produce(&mut client, "orders", 0, &gap).await.0,
        error::OUT_OF_ORDER_SEQUENCE_NUMBER
    );
}

/// The error and the producer of an `InitProducerId` with a `transactional.id`.
async fn init(client: &mut Client, id: &str, timeout: i32) -> (i16, i64, i16) {
    let mut w = Writer::new();
    w.nullable_string(Some(id), false).i32(timeout);
    let body = client.call(api::INIT_PRODUCER_ID, 1, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    (r.i16().unwrap(), r.i64().unwrap(), r.i16().unwrap())
}

/// UC: UC-GTW-062
#[tokio::test]
async fn a_transactional_producer_needs_a_timeout_within_the_limit() {
    let node = kafka_node().await;
    let mut client = Client::connect(&node).await;
    let (code, producer, epoch) = init(&mut client, "tx", 60_000).await;
    assert_eq!((code, epoch), (error::NONE, 0));
    assert_eq!(
        init(&mut client, "tx", 60_000).await,
        (error::NONE, producer, 1)
    );
    for timeout in [0, -1, i32::MAX] {
        assert_eq!(
            init(&mut client, "tx", timeout).await.0,
            error::INVALID_TRANSACTION_TIMEOUT,
            "{timeout}"
        );
    }
}

fn subscription(topics: &[&str]) -> Vec<u8> {
    let mut w = Writer::new();
    w.i16(0);
    w.array(topics, false, |w, t| {
        w.string(t, false);
    });
    w.nullable_bytes(None, false);
    w.buf
}

/// JoinGroup v5: (error, generation, member).
async fn join(client: &mut Client, group: &str, member: &str) -> (i16, i32, String) {
    let mut w = Writer::new();
    w.string(group, false)
        .i32(30_000)
        .i32(60_000)
        .string(member, false);
    w.nullable_string(None, false).string("consumer", false);
    w.array_len(1, false)
        .string("range", false)
        .bytes(&subscription(&["orders"]), false);
    let body = client.call(api::JOIN_GROUP, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    let code = r.i16().unwrap();
    let generation = r.i32().unwrap();
    let _protocol = r.string(false).unwrap();
    let leader = r.string(false).unwrap();
    let member = r.string(false).unwrap();
    if code == error::NONE {
        assert_eq!(leader, member, "every member is told it leads");
    }
    (code, generation, member)
}

async fn heartbeat(client: &mut Client, group: &str, generation: i32, member: &str) -> i16 {
    let mut w = Writer::new();
    w.string(group, false)
        .i32(generation)
        .string(member, false)
        .nullable_string(None, false);
    let body = client.call(api::HEARTBEAT, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.i16().unwrap()
}

/// SyncGroup v3: the partitions of `orders` this member got.
async fn sync(client: &mut Client, group: &str, generation: i32, member: &str) -> (i16, Vec<i32>) {
    let mut w = Writer::new();
    w.string(group, false)
        .i32(generation)
        .string(member, false)
        .nullable_string(None, false);
    w.array_len(0, false);
    let body = client.call(api::SYNC_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    let code = r.i16().unwrap();
    let assignment = r.bytes(false).unwrap();
    if code != error::NONE {
        return (code, Vec::new());
    }
    let mut a = Reader::new(assignment);
    a.i16().unwrap();
    let topics = a
        .array(false, |r| {
            Ok((r.string(false)?, r.array(false, Reader::i32)?))
        })
        .unwrap();
    (code, topics.into_iter().flat_map(|(_, p)| p).collect())
}

/// UC: UC-GTW-045, UC-GTW-046
#[tokio::test]
async fn kafka_members_share_a_group_and_commit_its_offsets() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 4).await;
    let mut one = Client::connect(&node).await;
    let mut two = Client::connect(&node).await;
    let (code, gen_one, m1) = join(&mut one, "billing", "").await;
    assert_eq!(code, error::NONE);
    let (_, gen_two, m2) = join(&mut two, "billing", "").await;
    assert_ne!(gen_one, gen_two, "a new member is a new generation");
    // The first member finds out at its heartbeat and joins again.
    assert_eq!(
        heartbeat(&mut one, "billing", gen_one, &m1).await,
        error::REBALANCE_IN_PROGRESS
    );
    let (_, again, _) = join(&mut one, "billing", &m1).await;
    assert_eq!(again, gen_two);
    let (_, mut first) = sync(&mut one, "billing", again, &m1).await;
    let (_, second) = sync(&mut two, "billing", gen_two, &m2).await;
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
    first.extend(&second);
    first.sort_unstable();
    assert_eq!(
        first,
        vec![0, 1, 2, 3],
        "the partitions are divided, none twice"
    );
    assert_eq!(
        heartbeat(&mut two, "billing", gen_two, &m2).await,
        error::NONE
    );
    assert_eq!(
        heartbeat(&mut two, "billing", gen_two, "stranger").await,
        error::UNKNOWN_MEMBER_ID
    );

    // OffsetCommit v7 and OffsetFetch v5.
    create_stream_records(&node, &mut one).await;
    let mut w = Writer::new();
    w.string("billing", false)
        .i32(again)
        .string(&m1, false)
        .nullable_string(None, false);
    w.array_len(1, false).string("orders", false);
    w.array_len(1, false)
        .i32(2)
        .i64(1)
        .i32(-1)
        .nullable_string(None, false);
    let body = one.call(api::OFFSET_COMMIT, 7, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    r.array_len(false).unwrap();
    assert_eq!((r.i32().unwrap(), r.i16().unwrap()), (2, error::NONE));
    let mut w = Writer::new();
    w.string("billing", false)
        .array_len(1, false)
        .string("orders", false);
    w.array(&[2i32, 3], false, |w, p| {
        w.i32(*p);
    });
    let body = one.call(api::OFFSET_FETCH, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    let offsets = r
        .array(false, |r| {
            let p = r.i32()?;
            let o = r.i64()?;
            let _epoch = r.i32()?;
            let _meta = r.nullable_string(false)?;
            let code = r.i16()?;
            Ok((p, o, code))
        })
        .unwrap();
    assert_eq!(offsets, vec![(2, 1, error::NONE), (3, -1, error::NONE)]);
    // The committed offset is the Taba group's.
    let partitions: Value = node
        .client
        .get(node.client_url("/topics/orders/partitions"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        partitions["partitions"][2]["groups"]["billing"]["committed"],
        1
    );

    // The second member leaves (v3): the first one is told at its heartbeat.
    let mut w = Writer::new();
    w.string("billing", false)
        .array_len(1, false)
        .string(&m2, false)
        .nullable_string(None, false);
    let body = two.call(api::LEAVE_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert_eq!(
        heartbeat(&mut one, "billing", again, &m1).await,
        error::REBALANCE_IN_PROGRESS
    );

    // A null list of topics (every topic, v2 and later) gives the partitions where the group has an offset, even
    // with no member left on this node.
    let mut w = Writer::new();
    w.string("billing", false).null_array(false);
    let body = one.call(api::OFFSET_FETCH, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    let every = r
        .array(false, |r| {
            let name = r.string(false)?;
            let partitions = r.array(false, |r| {
                let p = r.i32()?;
                let o = r.i64()?;
                let _epoch = r.i32()?;
                let _meta = r.nullable_string(false)?;
                let _code = r.i16()?;
                Ok((p, o))
            })?;
            Ok((name, partitions))
        })
        .unwrap();
    assert_eq!(every, vec![("orders".to_owned(), vec![(2, 1)])]);
}

/// Two records in partition 2 of `orders`, so an offset can be committed there.
async fn create_stream_records(_node: &TestNode, client: &mut Client) {
    assert_eq!(
        produce(client, "orders", 2, &batch(&["a", "b"])).await.0,
        error::NONE
    );
}

/// UC: UC-GTW-047
#[tokio::test]
async fn with_authentication_sasl_plain_carries_the_token() {
    let node = TestNode::builder()
        .env("TABA_GATEWAY_KAFKA_ENABLED", "true")
        .env("TABA_GATEWAY_KAFKA_PORT", "0")
        .env("TABA_AUTH_ROOT_TOKEN", ROOT)
        .production()
        .start()
        .await;
    // Before SASL, only ApiVersions is answered; anything else closes the connection.
    let mut client = Client::connect(&node).await;
    client.call(api::API_VERSIONS, 3, &[0, 0, 0]).await;
    let mut w = Writer::new();
    w.null_array(false).bool(false).bool(false).bool(false);
    client.send(api::METADATA, 8, &w.buf).await;
    assert!(client.receive().await.is_none(), "closed");

    for (token, expected) in [
        ("wrong", error::SASL_AUTHENTICATION_FAILED),
        (ROOT, error::NONE),
    ] {
        let mut client = Client::connect(&node).await;
        let mut w = Writer::new();
        w.string("PLAIN", false);
        let body = client.call(api::SASL_HANDSHAKE, 1, &w.buf).await;
        assert_eq!(Reader::new(&body).i16().unwrap(), error::NONE);
        let mut w = Writer::new();
        w.bytes(format!("\0app\0{token}").as_bytes(), false);
        let body = client.call(api::SASL_AUTHENTICATE, 1, &w.buf).await;
        assert_eq!(Reader::new(&body).i16().unwrap(), expected);
        if expected == error::NONE {
            let mut w = Writer::new();
            w.null_array(false).bool(false).bool(false).bool(false);
            let body = client.call(api::METADATA, 8, &w.buf).await;
            assert!(!body.is_empty());
        }
    }
}

/// UC: UC-GTW-048
#[tokio::test]
async fn topics_are_created_grown_and_deleted_as_streams() {
    let node = kafka_node().await;
    let mut client = Client::connect(&node).await;
    let create = |name: &str| {
        let mut w = Writer::new();
        w.array_len(1, false).string(name, false).i32(2).i16(3);
        w.array_len(0, false);
        w.array_len(1, false)
            .string("retention.ms", false)
            .nullable_string(Some("60000"), false);
        w.i32(5000).bool(false);
        w.buf
    };
    let created = |body: &[u8]| {
        let mut r = Reader::new(body);
        r.i32().unwrap();
        r.array_len(false).unwrap();
        r.string(false).unwrap();
        r.i16().unwrap()
    };
    assert_eq!(
        created(&client.call(api::CREATE_TOPICS, 4, &create("kt")).await),
        error::NONE
    );
    assert_eq!(
        created(&client.call(api::CREATE_TOPICS, 4, &create("kt")).await),
        error::TOPIC_ALREADY_EXISTS
    );
    // A Kafka name with dots is the topic with `_`, and keeps its name in the tag `kafka.name`.
    assert_eq!(
        created(
            &client
                .call(api::CREATE_TOPICS, 4, &create("orders.created"))
                .await
        ),
        error::NONE
    );
    let dotted: Value = node
        .client
        .get(node.client_url("/topics/orders_created"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(dotted["tags"]["kafka.name"], json!("orders.created"));
    assert_eq!(
        produce(&mut client, "orders.created", 0, &batch(&["a"])).await,
        (error::NONE, 0)
    );
    let topic: Value = node
        .client
        .get(node.client_url("/topics/kt"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        (
            topic["type"].clone(),
            topic["partitions"].clone(),
            topic["ttl"].clone()
        ),
        (json!("stream"), json!(2), json!(60))
    );

    let grow = |count: i32| {
        let mut w = Writer::new();
        w.array_len(1, false)
            .string("kt", false)
            .i32(count)
            .null_array(false);
        w.i32(5000).bool(false);
        w.buf
    };
    let grown = |body: &[u8]| {
        let mut r = Reader::new(body);
        r.i32().unwrap();
        r.array_len(false).unwrap();
        r.string(false).unwrap();
        r.i16().unwrap()
    };
    assert_eq!(
        grown(&client.call(api::CREATE_PARTITIONS, 1, &grow(4)).await),
        error::NONE
    );
    assert_eq!(
        grown(&client.call(api::CREATE_PARTITIONS, 1, &grow(3)).await),
        error::INVALID_PARTITIONS
    );

    let mut w = Writer::new();
    w.array_len(1, false).string("kt", false).i32(5000);
    let body = client.call(api::DELETE_TOPICS, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    let gone = node
        .client
        .get(node.client_url("/topics/kt"))
        .send()
        .await
        .unwrap();
    assert_eq!(gone.status(), 404);
}

/// ListGroups v2: the names of the groups.
async fn list_groups(client: &mut Client) -> Vec<String> {
    let body = client.call(api::LIST_GROUPS, 2, &[]).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    r.array(false, |r| {
        let name = r.string(false)?;
        assert_eq!(r.string(false)?, "consumer");
        Ok(name)
    })
    .unwrap()
}

/// DescribeGroups v4: the state and each member with its partitions of `orders`.
async fn describe_group(client: &mut Client, group: &str) -> (String, Vec<(String, Vec<i32>)>) {
    let mut w = Writer::new();
    w.array_len(1, false).string(group, false).bool(false);
    let body = client.call(api::DESCRIBE_GROUPS, 4, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert_eq!(r.string(false).unwrap(), group);
    let state = r.string(false).unwrap();
    let _protocol_type = r.string(false).unwrap();
    let _protocol = r.string(false).unwrap();
    let members = r
        .array(false, |r| {
            let member = r.string(false)?;
            let _instance = r.nullable_string(false)?;
            let client_id = r.string(false)?;
            assert_eq!(
                client_id, "test",
                "the client id is the one in the member id"
            );
            let _host = r.string(false)?;
            let _metadata = r.bytes(false)?;
            let assignment = r.bytes(false)?;
            let mut a = Reader::new(assignment);
            a.i16()?;
            let topics = a.array(false, |r| {
                Ok((r.string(false)?, r.array(false, Reader::i32)?))
            })?;
            Ok((member, topics.into_iter().flat_map(|(_, p)| p).collect()))
        })
        .unwrap();
    assert_eq!(r.i32().unwrap(), i32::MIN);
    assert_eq!(r.remaining(), 0);
    (state, members)
}

/// UC: UC-GTW-054
#[tokio::test]
async fn the_groups_are_listed_and_described_with_their_members_and_shares() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 4).await;
    let mut one = Client::connect(&node).await;
    let mut two = Client::connect(&node).await;
    assert!(list_groups(&mut one).await.is_empty());
    assert_eq!(describe_group(&mut one, "billing").await.0, "Dead");

    let (_, _, m1) = join(&mut one, "billing", "").await;
    let (_, generation, m2) = join(&mut two, "billing", "").await;
    assert_eq!(list_groups(&mut one).await, vec!["billing"]);
    let (state, mut members) = describe_group(&mut one, "billing").await;
    assert_eq!(state, "Stable");
    members.sort();
    let mut expected = vec![m1.clone(), m2.clone()];
    expected.sort();
    // The shares are the ones a SyncGroup gives: each its half, none twice.
    let (_, from_sync) = sync(&mut two, "billing", generation, &m2).await;
    for (member, partitions) in &members {
        assert_eq!(partitions.len(), 2, "{member}");
        if *member == m2 {
            assert_eq!(*partitions, from_sync);
        }
    }
    assert_eq!(
        members.iter().map(|(m, _)| m.clone()).collect::<Vec<_>>(),
        expected
    );

    // Both leave after a commit: the group is still there, with no member.
    create_stream_records(&node, &mut one).await;
    let (_, again, _) = join(&mut one, "billing", &m1).await;
    let mut w = Writer::new();
    w.string("billing", false)
        .i32(again)
        .string(&m1, false)
        .nullable_string(None, false);
    w.array_len(1, false).string("orders", false);
    w.array_len(1, false)
        .i32(2)
        .i64(1)
        .i32(-1)
        .nullable_string(None, false);
    one.call(api::OFFSET_COMMIT, 7, &w.buf).await;
    for (client, member) in [(&mut one, &m1), (&mut two, &m2)] {
        let mut w = Writer::new();
        w.string("billing", false)
            .array_len(1, false)
            .string(member, false)
            .nullable_string(None, false);
        client.call(api::LEAVE_GROUP, 3, &w.buf).await;
    }
    assert_eq!(
        describe_group(&mut one, "billing").await,
        ("Empty".to_owned(), vec![])
    );
    assert_eq!(list_groups(&mut one).await, vec!["billing"]);
}

/// DescribeConfigs v3 of a topic: each configuration and whether it is the default.
async fn describe_configs(client: &mut Client, topic: &str) -> Vec<(String, String, bool)> {
    let mut w = Writer::new();
    w.array_len(1, false)
        .i8(2)
        .string(topic, false)
        .null_array(false);
    w.bool(false).bool(false);
    let body = client.call(api::DESCRIBE_CONFIGS, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    r.nullable_string(false).unwrap();
    assert_eq!(r.i8().unwrap(), 2);
    assert_eq!(r.string(false).unwrap(), topic);
    let configs = r
        .array(false, |r| {
            let name = r.string(false)?;
            let value = r.nullable_string(false)?.unwrap_or_default();
            let _read_only = r.bool()?;
            let source = r.i8()?;
            let _sensitive = r.bool()?;
            r.array(false, |r| {
                Ok((r.string(false)?, r.nullable_string(false)?, r.i8()?))
            })?;
            let _type = r.i8()?;
            let _doc = r.nullable_string(false)?;
            Ok((name, value, source == 5))
        })
        .unwrap();
    assert_eq!(r.remaining(), 0);
    configs
}

/// The error code of the one resource of an AlterConfigs or IncrementalAlterConfigs answer.
fn altered(body: &[u8]) -> i16 {
    let mut r = Reader::new(body);
    r.i32().unwrap();
    assert_eq!(r.array_len(false).unwrap(), Some(1));
    r.i16().unwrap()
}

/// UC: UC-GTW-055
#[tokio::test]
async fn the_topic_configs_are_the_streams_fields_and_change_them() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 1).await;
    let mut client = Client::connect(&node).await;
    let configs = describe_configs(&mut client, "orders").await;
    let value = |configs: &[(String, String, bool)], name: &str| {
        configs.iter().find(|(n, _, _)| n == name).cloned().unwrap()
    };
    assert_eq!(value(&configs, "cleanup.policy").1, "delete");
    assert!(
        value(&configs, "retention.ms").2,
        "an unset ttl is the default"
    );

    // IncrementalAlterConfigs v0: SET one, the rest untouched.
    let mut w = Writer::new();
    w.array_len(1, false).i8(2).string("orders", false);
    w.array_len(1, false)
        .string("retention.ms", false)
        .i8(0)
        .nullable_string(Some("120000"), false);
    w.bool(false);
    let body = client.call(api::INCREMENTAL_ALTER_CONFIGS, 0, &w.buf).await;
    assert_eq!(altered(&body), error::NONE);
    let topic: Value = node
        .client
        .get(node.client_url("/topics/orders"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(topic["ttl"], json!(120));
    let configs = describe_configs(&mut client, "orders").await;
    assert_eq!(
        value(&configs, "retention.ms"),
        ("retention.ms".to_owned(), "120000".to_owned(), false)
    );

    // AlterConfigs v1: the whole set; what it leaves out returns to the default.
    let alter = |pairs: &[(&str, &str)]| {
        let mut w = Writer::new();
        w.array_len(1, false).i8(2).string("orders", false);
        w.array(pairs, false, |w, (k, v)| {
            w.string(k, false).nullable_string(Some(v), false);
        });
        w.bool(false);
        w.buf
    };
    let body = client
        .call(
            api::ALTER_CONFIGS,
            1,
            &alter(&[("retention.bytes", "1048576")]),
        )
        .await;
    assert_eq!(altered(&body), error::NONE);
    let configs = describe_configs(&mut client, "orders").await;
    assert!(value(&configs, "retention.ms").2);
    assert_eq!(value(&configs, "retention.bytes").1, "1048576");

    // The cleanup policy is chosen at creation.
    let body = client
        .call(
            api::ALTER_CONFIGS,
            1,
            &alter(&[("cleanup.policy", "compact")]),
        )
        .await;
    assert_eq!(altered(&body), error::INVALID_CONFIG);
}

/// UC: UC-GTW-056
#[tokio::test]
async fn the_end_of_the_leader_epoch_is_the_end_of_the_partition() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 2).await;
    let mut client = Client::connect(&node).await;
    assert_eq!(
        produce(&mut client, "orders", 1, &batch(&["a", "b", "c"])).await,
        (error::NONE, 0)
    );
    let mut w = Writer::new();
    w.i32(-1).array_len(2, false);
    for (topic, partition) in [("orders", 1), ("nothing", 0)] {
        w.string(topic, false)
            .array_len(1, false)
            .i32(partition)
            .i32(0)
            .i32(0);
    }
    let body = client.call(api::OFFSET_FOR_LEADER_EPOCH, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    let answers = r
        .array(false, |r| {
            let name = r.string(false)?;
            let partitions = r.array(false, |r| Ok((r.i16()?, r.i32()?, r.i32()?, r.i64()?)))?;
            Ok((name, partitions))
        })
        .unwrap();
    assert_eq!(
        answers,
        vec![
            ("orders".to_owned(), vec![(error::NONE, 1, 0, 3)]),
            (
                "nothing".to_owned(),
                vec![(error::UNKNOWN_TOPIC_OR_PARTITION, 0, -1, -1)]
            ),
        ]
    );
}

/// JoinGroup v5 of a group of another protocol type: (error, generation, leader, member, members with metadata).
async fn join_led(
    client: &mut Client,
    member: &str,
    metadata: &[u8],
) -> (i16, i32, String, String, Vec<(String, Vec<u8>)>) {
    let mut w = Writer::new();
    w.string("connect-cluster", false)
        .i32(10_000)
        .i32(60_000)
        .string(member, false);
    w.nullable_string(None, false).string("connect", false);
    w.array_len(1, false)
        .string("sessioned", false)
        .bytes(metadata, false);
    let body = client.call(api::JOIN_GROUP, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    let code = r.i16().unwrap();
    let generation = r.i32().unwrap();
    let protocol = r.string(false).unwrap();
    let leader = r.string(false).unwrap();
    let member = r.string(false).unwrap();
    let members = r
        .array(false, |r| {
            let name = r.string(false)?;
            let _instance = r.nullable_string(false)?;
            Ok((name, r.bytes(false)?.to_vec()))
        })
        .unwrap();
    if code == error::NONE {
        assert_eq!(protocol, "sessioned");
    }
    (code, generation, leader, member, members)
}

/// SyncGroup v3 of a group of another protocol type: (error, assignment).
async fn sync_led(
    client: &mut Client,
    generation: i32,
    member: &str,
    assignments: &[(&str, &[u8])],
) -> (i16, Vec<u8>) {
    let mut w = Writer::new();
    w.string("connect-cluster", false)
        .i32(generation)
        .string(member, false)
        .nullable_string(None, false);
    w.array(assignments, false, |w, (m, a)| {
        w.string(m, false).bytes(a, false);
    });
    let body = client.call(api::SYNC_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    (r.i16().unwrap(), r.bytes(false).unwrap().to_vec())
}

/// UC: UC-GTW-057
#[tokio::test]
async fn a_group_of_another_protocol_type_is_led_by_a_member_that_assigns_the_others() {
    let node = kafka_node().await;
    let mut one = Client::connect(&node).await;
    let mut two = Client::connect(&node).await;
    let (code, first, leader, m1, members) = join_led(&mut one, "", b"worker-one").await;
    assert_eq!((code, leader.as_str()), (error::NONE, m1.as_str()));
    assert_eq!(members, vec![(m1.clone(), b"worker-one".to_vec())]);
    let (_, generation, _, m2, _) = join_led(&mut two, "", b"worker-two").await;
    assert_ne!(first, generation);
    // The leader is the first member in order: the one that has to join again to see the other is told so.
    let (lead, lead_client, follower, follower_client) = if m1 < m2 {
        (m1.clone(), &mut one, m2.clone(), &mut two)
    } else {
        (m2.clone(), &mut two, m1.clone(), &mut one)
    };
    let (code, again, leader, _, members) = join_led(
        lead_client,
        &lead,
        if lead == m1 {
            b"worker-one"
        } else {
            b"worker-two"
        },
    )
    .await;
    assert_eq!(
        (code, again, leader.as_str()),
        (error::NONE, generation, lead.as_str())
    );
    assert_eq!(
        members.len(),
        2,
        "the leader sees every member with its metadata"
    );
    let (code, mine) = sync_led(
        lead_client,
        generation,
        &lead,
        &[(&lead, b"tasks-0"), (&follower, b"tasks-1")],
    )
    .await;
    assert_eq!((code, mine.as_slice()), (error::NONE, &b"tasks-0"[..]));
    let (code, theirs) = sync_led(follower_client, generation, &follower, &[]).await;
    assert_eq!((code, theirs.as_slice()), (error::NONE, &b"tasks-1"[..]));

    // Heartbeat and LeaveGroup of a member of such a group.
    let mut w = Writer::new();
    w.string("connect-cluster", false)
        .i32(generation)
        .string(&follower, false)
        .nullable_string(None, false);
    let body = follower_client.call(api::HEARTBEAT, 3, &w.buf).await;
    assert_eq!(Reader::new(&body[4..]).i16().unwrap(), error::NONE);
    let mut w = Writer::new();
    w.string("connect-cluster", false)
        .array_len(1, false)
        .string(&follower, false)
        .nullable_string(None, false);
    let body = follower_client.call(api::LEAVE_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    r.nullable_string(false).unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    let mut w = Writer::new();
    w.string("connect-cluster", false)
        .i32(generation)
        .string(&lead, false)
        .nullable_string(None, false);
    let body = lead_client.call(api::HEARTBEAT, 3, &w.buf).await;
    assert_eq!(
        Reader::new(&body[4..]).i16().unwrap(),
        error::REBALANCE_IN_PROGRESS,
        "one member left: a new generation"
    );
}

/// OffsetCommit v7 of partition 0 of `orders`: the error.
async fn commit(
    client: &mut Client,
    group: &str,
    generation: i32,
    member: &str,
    offset: i64,
) -> i16 {
    let mut w = Writer::new();
    w.string(group, false)
        .i32(generation)
        .string(member, false)
        .nullable_string(None, false);
    w.array_len(1, false).string("orders", false);
    w.array_len(1, false)
        .i32(0)
        .i64(offset)
        .i32(-1)
        .nullable_string(None, false);
    let body = client.call(api::OFFSET_COMMIT, 7, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    r.array_len(false).unwrap();
    r.string(false).unwrap();
    r.array_len(false).unwrap();
    r.i32().unwrap();
    r.i16().unwrap()
}

/// LeaveGroup v3 of one member.
async fn leave(client: &mut Client, group: &str, member: &str) {
    let mut w = Writer::new();
    w.string(group, false)
        .array_len(1, false)
        .string(member, false)
        .nullable_string(None, false);
    let body = client.call(api::LEAVE_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
}

/// UC: UC-GTW-060
#[tokio::test]
async fn a_commit_of_a_generation_that_is_over_is_refused_even_when_the_members_are_the_same_again()
{
    let node = kafka_node().await;
    create_stream(&node, "orders", 4).await;
    let mut one = Client::connect(&node).await;
    assert_eq!(
        produce(&mut one, "orders", 0, &batch(&["a", "b"])).await.0,
        error::NONE
    );
    let mut two = Client::connect(&node).await;
    let (_, _, m1) = join(&mut one, "billing", "").await;
    let (_, before, m2) = join(&mut two, "billing", "").await;
    assert_eq!(join(&mut one, "billing", &m1).await.1, before);
    assert_eq!(
        commit(&mut two, "billing", before, &m2, 0).await,
        error::NONE
    );
    // `m2` goes, `m1` has everything for a moment, and `m2` comes back: the members are the ones of before.
    leave(&mut two, "billing", &m2).await;
    let (_, alone, _) = join(&mut one, "billing", &m1).await;
    let (_, after, _) = join(&mut two, "billing", &m2).await;
    assert!(before < alone && alone < after, "{before} {alone} {after}");
    assert_eq!(
        commit(&mut two, "billing", before, &m2, 1).await,
        error::ILLEGAL_GENERATION
    );
    assert_eq!(
        commit(&mut one, "billing", after, "stranger", 1).await,
        error::UNKNOWN_MEMBER_ID
    );
    assert_eq!(
        commit(&mut two, "billing", after, &m2, 1).await,
        error::NONE
    );
    // A consumer that chose its partitions is in no group.
    assert_eq!(commit(&mut two, "manual", -1, "", 1).await, error::NONE);
}

/// UC: UC-GTW-061
#[tokio::test]
async fn a_consumer_with_an_assignor_of_its_own_gets_what_its_leader_assigned() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 2).await;
    let mut one = Client::connect(&node).await;
    // As Kafka Streams joins: the type `consumer`, the assignor `stream`, the tasks in the metadata.
    let mut w = Writer::new();
    w.string("app", false)
        .i32(30_000)
        .i32(60_000)
        .string("", false);
    w.nullable_string(None, false).string("consumer", false);
    w.array_len(1, false)
        .string("stream", false)
        .bytes(b"tasks of the instance", false);
    let body = one.call(api::JOIN_GROUP, 5, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    let generation = r.i32().unwrap();
    assert_eq!(r.string(false).unwrap(), "stream");
    let leader = r.string(false).unwrap();
    assert_eq!(leader, r.string(false).unwrap());
    let mut w = Writer::new();
    w.string("app", false)
        .i32(generation)
        .string(&leader, false)
        .nullable_string(None, false);
    w.array_len(1, false)
        .string(&leader, false)
        .bytes(b"task 0_1 with its user data", false);
    let body = one.call(api::SYNC_GROUP, 3, &w.buf).await;
    let mut r = Reader::new(&body);
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert_eq!(r.bytes(false).unwrap(), b"task 0_1 with its user data");
    assert_eq!(
        heartbeat(&mut one, "app", generation, &leader).await,
        error::NONE
    );
    assert_eq!(
        commit(&mut one, "app", generation, &leader, 0).await,
        error::NONE
    );
    assert_eq!(
        commit(&mut one, "app", generation + 1, &leader, 0).await,
        error::ILLEGAL_GENERATION
    );
}

/// UC: UC-GTW-065, UC-TRX-025
#[tokio::test]
async fn an_open_transaction_is_listed_and_described_with_its_partitions_and_producer() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 2).await;
    let mut client = Client::connect(&node).await;
    assert!(list_transactions(&mut client, &[]).await.is_empty());

    let (code, producer, epoch) = init(&mut client, "billing", 60_000).await;
    assert_eq!(code, error::NONE);
    assert_eq!(
        list_transactions(&mut client, &[]).await,
        [("billing".to_owned(), producer, "Empty".to_owned())]
    );
    let mut w = Writer::new();
    w.string("billing", false).i64(producer).i16(epoch);
    w.array_len(1, false).string("orders", false);
    w.array_len(1, false).i32(1);
    client.call(api::ADD_PARTITIONS_TO_TXN, 0, &w.buf).await;

    assert_eq!(
        list_transactions(&mut client, &["Ongoing"]).await,
        [("billing".to_owned(), producer, "Ongoing".to_owned())]
    );
    let list: Value = node.client_get("/transactions").await.json().await.unwrap();
    let open = &list["items"][0];
    assert_eq!(open["id"], "billing");
    assert_eq!(
        (&open["origin"], &open["status"]),
        (&json!("kafka"), &json!("open"))
    );
    assert_eq!(open["topics"], json!(["orders"]));
    assert!(open["expiresAt"].as_str() > open["startedAt"].as_str());
    assert!(
        list_transactions(&mut client, &["CompleteCommit"])
            .await
            .is_empty()
    );

    let mut w = Writer::new();
    w.tags_if(true).array_len(2, true);
    w.string("billing", true).string("nobody", true);
    w.tags_if(true);
    let body = client.call(api::DESCRIBE_TRANSACTIONS, 0, &w.buf).await;
    let mut r = Reader::new(&body);
    r.tags_if(true).unwrap();
    r.i32().unwrap();
    assert_eq!(r.array_len(true).unwrap(), Some(2));
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert_eq!(r.string(true).unwrap(), "billing");
    assert_eq!(r.string(true).unwrap(), "Ongoing");
    assert_eq!(r.i32().unwrap(), 60_000);
    assert!(r.i64().unwrap() > 0, "when it began");
    assert_eq!((r.i64().unwrap(), r.i16().unwrap()), (producer, epoch));
    let topics = r
        .array(true, |r| {
            let name = r.string(true)?;
            let partitions = r.array(true, Reader::i32)?;
            r.tags_if(true)?;
            Ok((name, partitions))
        })
        .unwrap();
    assert_eq!(topics, [("orders".to_owned(), vec![1])]);
    r.tags_if(true).unwrap();
    assert_eq!(r.i16().unwrap(), error::TRANSACTIONAL_ID_NOT_FOUND);
}

/// The transactions `ListTransactions` answers: the id, the producer and the state.
async fn list_transactions(client: &mut Client, states: &[&str]) -> Vec<(String, i64, String)> {
    let mut w = Writer::new();
    w.tags_if(true);
    w.array(states, true, |w, state| {
        w.string(state, true);
    });
    w.array_len(0, true).tags_if(true);
    let body = client.call(api::LIST_TRANSACTIONS, 0, &w.buf).await;
    let mut r = Reader::new(&body);
    r.tags_if(true).unwrap();
    r.i32().unwrap();
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert!(r.array(true, |r| r.string(true)).unwrap().is_empty());
    r.array(true, |r| {
        let one = (r.string(true)?, r.i64()?, r.string(true)?);
        r.tags_if(true)?;
        Ok(one)
    })
    .unwrap()
}

/// UC: UC-GTW-065
#[tokio::test]
async fn the_producers_of_a_partition_are_described_with_where_they_are() {
    let node = kafka_node().await;
    create_stream(&node, "orders", 1).await;
    let mut client = Client::connect(&node).await;
    let records = idempotent(batch(&["a", "b"]), 77, 0);
    assert_eq!(
        produce(&mut client, "orders", 0, &records).await.0,
        error::NONE
    );
    let mut w = Writer::new();
    w.tags_if(true).array_len(1, true).string("orders", true);
    w.array_len(2, true).i32(0).i32(9);
    w.tags_if(true).tags_if(true);
    let body = client.call(api::DESCRIBE_PRODUCERS, 0, &w.buf).await;
    let mut r = Reader::new(&body);
    r.tags_if(true).unwrap();
    r.i32().unwrap();
    assert_eq!(r.array_len(true).unwrap(), Some(1));
    assert_eq!(r.string(true).unwrap(), "orders");
    assert_eq!(r.array_len(true).unwrap(), Some(2));
    assert_eq!((r.i32().unwrap(), r.i16().unwrap()), (0, error::NONE));
    assert_eq!(r.nullable_string(true).unwrap(), None);
    let producers = r
        .array(true, |r| {
            let one = (r.i64()?, r.i32()?, r.i32()?);
            let (_at, _coordinator, open) = (r.i64()?, r.i32()?, r.i64()?);
            r.tags_if(true)?;
            Ok((one, open))
        })
        .unwrap();
    assert_eq!(producers, [((77, 0, 1), -1)]);
    r.tags_if(true).unwrap();
    assert_eq!(
        (r.i32().unwrap(), r.i16().unwrap()),
        (9, error::UNKNOWN_TOPIC_OR_PARTITION)
    );
}
