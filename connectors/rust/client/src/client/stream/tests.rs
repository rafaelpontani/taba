use super::*;
use crate::client::Config;
use crate::testing::{client, MockTransport};

fn rig() -> (std::sync::Arc<MockTransport>, Client) {
    let mock = MockTransport::new();
    let client = client(Config::new("http://taba:8080"), &mock);
    (mock, client)
}

/// UC: UC-CNT-045
#[test]
fn create_stream_sends_the_type_and_only_what_was_filled_in() {
    let (mock, client) = rig();
    mock.reply(
        201,
        &[],
        r#"{"id":"t1","name":"events","type":"stream","partitions":6,"createdAt":"x"}"#,
    );
    let topic = client
        .create_stream(&StreamRequest {
            partitions: Some(6),
            ttl: Some(60),
            ..StreamRequest::new("events")
        })
        .unwrap();
    assert_eq!(topic.topic_type, "stream");
    let seen = mock.seen();
    assert_eq!(seen[0].request.target, "/topics");
    assert_eq!(
        seen[0].body_text(),
        r#"{"name":"events","type":"stream","partitions":6,"ttl":60}"#
    );
}

/// UC: UC-CNT-045
#[test]
fn a_record_goes_with_its_key_headers_partition_and_acks_in_the_query() {
    let (mock, client) = rig();
    mock.reply(201, &[], r#"{"id":"r1","partition":2,"offset":7}"#);
    let produced = client
        .publish_record(
            "events",
            &Record::new(&b"{\"a\":1}"[..])
                .group_id("order-1")
                .header("source", "web")
                .partition(2),
            Acks::Leader,
        )
        .unwrap();
    assert_eq!(produced.partition, 2);
    assert_eq!(produced.offset, Some(7));
    assert_eq!(produced.id.as_deref(), Some("r1"));
    let target = &mock.seen()[0].request.target;
    assert!(target.starts_with("/topics/events/messages?"), "{target}");
    for part in ["groupId=order-1", "partition=2", "acks=leader", "headers="] {
        assert!(target.contains(part), "{target} lacks {part}");
    }
}

/// UC: UC-CNT-045
#[test]
fn json_batch_items_carry_headers_and_partition() {
    let (mock, client) = rig();
    mock.reply(
        200,
        &[],
        r#"{"results":[{"status":201,"id":"r1","partition":0,"offset":0}]}"#,
    );
    let results = client
        .publish_records(
            "events",
            &[Record::text("hi").header("k", "v").partition(0)],
            Acks::Quorum,
        )
        .unwrap();
    assert!(results[0].is_ok());
    let body = mock.seen()[0].body_text();
    assert!(body.contains(r#""headers":{"k":"v"}"#), "{body}");
    assert!(body.contains(r#""partition":0"#), "{body}");
    assert!(!mock.seen()[0].request.target.contains("acks"));
}

/// UC: UC-CNT-046
#[test]
fn murmur2_and_the_partition_match_the_kafka_java_client() {
    assert_eq!(murmur2(b"21"), -973_932_308);
    assert_eq!(murmur2(b"foobar"), -790_332_482);
    assert_eq!(murmur2(b"a-little-bit-long-string"), -985_981_536);
    assert_eq!(murmur2(b"abc"), 479_470_107);
    assert_eq!(
        partition_of(b"21", 12),
        ((-973_932_308i32 & 0x7fff_ffff) as u32) % 12
    );
}

/// UC: UC-CNT-046
#[test]
fn an_encoded_batch_is_a_record_batch_v2_with_a_valid_crc() {
    let records = [
        Record::new(&b"{}"[..]).group_id("k"),
        Record::text("hello").header("h", "1"),
    ];
    let bytes = encode_batch(
        records.iter(),
        1_700_000_000_000,
        Some(BatchProducer {
            id: 7,
            epoch: 0,
            base_sequence: 3,
        }),
    );
    // Length, magic, record count, producer and sequence where Kafka puts them.
    let length = i32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(length + 12, bytes.len());
    assert_eq!(bytes[16], 2);
    assert_eq!(i32::from_be_bytes(bytes[57..61].try_into().unwrap()), 2);
    assert_eq!(i32::from_be_bytes(bytes[23..27].try_into().unwrap()), 1);
    assert_eq!(i64::from_be_bytes(bytes[43..51].try_into().unwrap()), 7);
    assert_eq!(i32::from_be_bytes(bytes[53..57].try_into().unwrap()), 3);
    let crc = u32::from_be_bytes(bytes[17..21].try_into().unwrap());
    assert_eq!(crc, crc32c(&bytes[21..]));
    // The content type other than JSON travels as the reserved header.
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains(CONTENT_TYPE_HEADER));
    // The known CRC-32C check value.
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
}

/// UC: UC-CNT-046
#[test]
fn an_idempotent_producer_numbers_its_batches_per_partition() {
    let (mock, client) = rig();
    mock.reply(
        200,
        &[],
        r#"{"id":"t1","name":"events","type":"stream","partitions":4,"createdAt":"x"}"#,
    );
    mock.reply(201, &[], r#"{"producerId":42,"producerEpoch":0}"#);
    let mut producer = client.idempotent_producer("events").unwrap();
    assert_eq!(producer.producer_id(), 42);
    for _ in 0..2 {
        mock.reply(
            201,
            &[],
            r#"{"partition":1,"offsets":[{"base":0,"last":1}]}"#,
        );
    }
    let records = [
        Record::text("a").partition(1),
        Record::text("b").partition(1),
    ];
    let first = producer.send(&client, &records).unwrap();
    assert_eq!(first[0].offsets, vec![(0, 1)]);
    producer.send(&client, &records).unwrap();
    let seen = mock.seen();
    let sequences: Vec<i32> = seen[2..]
        .iter()
        .map(|s| i32::from_be_bytes(s.request.body[53..57].try_into().unwrap()))
        .collect();
    assert_eq!(sequences, vec![0, 2]);
    assert_eq!(seen[2].header("content-type"), Some(BATCH_MEDIA_TYPE));
    assert!(seen[2].request.target.contains("partition=1"));
}

/// UC: UC-CNT-047
#[test]
fn a_plain_read_names_the_partition_and_where_to_start() {
    let (mock, client) = rig();
    mock.reply(
        200,
        &[],
        r#"{"messages":[{"id":"r1","body":{"a":1},"contentType":"application/json","publishedAt":"t","partition":0,"offset":5,"groupId":"k","headers":{"h":"1","n":null}}],"partition":0,"nextOffset":6}"#,
    );
    let page = client
        .read_partition(
            "events",
            &ReadOptions {
                partition: Some(0),
                start: Some(StartAt::Offset(5)),
                max_messages: Some(10),
                wait_time: Some(1),
            },
        )
        .unwrap();
    assert_eq!(page.next_offset, 6);
    let record = &page.messages[0];
    assert_eq!(record.offset, 5);
    assert_eq!(record.body, br#"{"a":1}"#);
    assert_eq!(record.header("h"), Some("1"));
    assert_eq!(record.headers.len(), 2);
    assert!(record.receipt_token.is_none());
    let target = &mock.seen()[0].request.target;
    for part in ["partition=0", "offset=5", "maxMessages=10", "waitTime=1"] {
        assert!(target.contains(part), "{target} lacks {part}");
    }
}

/// UC: UC-CNT-047
#[test]
fn a_group_read_commits_through_the_ack_route_and_moves_the_group() {
    let (mock, client) = rig();
    mock.reply(
        200,
        &[],
        r#"{"messages":[{"id":"r1","body":1,"contentType":"application/json","publishedAt":"t","partition":3,"offset":0,"headers":{},"receiptToken":"tok"}],"partitions":[1,3]}"#,
    );
    let page = client
        .consume_group(
            "events",
            &GroupOptions {
                consumer_group: "billing".into(),
                consumer_id: "w1".into(),
                auto_offset_reset: Some("earliest".into()),
                ..GroupOptions::default()
            },
        )
        .unwrap();
    assert_eq!(page.partitions, vec![1, 3]);
    mock.reply(204, &[], "");
    client.commit("events", &page.messages[0]).unwrap();
    mock.reply(200, &[], r#"{"offsets":{"0":0,"1":4}}"#);
    let moved = client
        .reset_offsets("events", "billing", &ResetTo::Earliest)
        .unwrap();
    assert_eq!(moved, vec![(0, 0), (1, 4)]);
    mock.reply(204, &[], "");
    client.leave_group("events", "billing", "w1").unwrap();
    let seen = mock.seen();
    assert!(seen[0].request.target.contains("consumerGroup=billing"));
    assert!(seen[0].request.target.contains("autoOffsetReset=earliest"));
    assert_eq!(seen[1].request.method, "DELETE");
    assert_eq!(
        seen[1].request.target,
        "/topics/events/messages/r1?receiptToken=tok"
    );
    assert_eq!(
        seen[2].body_text(),
        r#"{"consumerGroup":"billing","to":"earliest"}"#
    );
    assert_eq!(
        seen[3].request.target,
        "/topics/events/leases/w1?consumerGroup=billing"
    );
    // A record read without a group has nothing to commit.
    let plain = StreamMessage {
        receipt_token: None,
        ..page.messages[0].clone()
    };
    assert!(client.commit("events", &plain).is_err());
}

/// UC: UC-CNT-047
#[test]
fn the_partitions_list_the_owners_offsets_and_lag() {
    let (mock, client) = rig();
    mock.reply(
        200,
        &[],
        r#"{"partitions":[{"partition":0,"primary":"n1","replicas":["n2","n3"],"startOffset":0,"endOffset":9,"groups":{"g":{"committed":4,"lag":5}}}]}"#,
    );
    let partitions = client.partitions("events").unwrap();
    assert_eq!(
        partitions,
        vec![PartitionInfo {
            partition: 0,
            primary: Some("n1".into()),
            replicas: vec!["n2".into(), "n3".into()],
            start_offset: Some(0),
            end_offset: Some(9),
            groups: vec![("g".into(), 4, 5)],
        }]
    );
}
