use std::time::{Duration, SystemTime};

use super::*;
use crate::core::clock::ManualClock;

fn streams(dir: &Path) -> Arc<Streams> {
    let clock = Arc::new(ManualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    ));
    Streams::new(dir, "node-a".into(), StreamRules::default(), clock)
}

fn json(body: &str, group: Option<&str>) -> JsonRecord {
    JsonRecord {
        body: body.as_bytes().to_vec(),
        content_type: None,
        group_id: group.map(str::to_owned),
        headers: vec![("trace".into(), "t1".into())],
        tombstone: false,
    }
}

fn produce(topic_id: &str, partition: u32, records: &[JsonRecord], acks: Acks) -> ProduceRequest {
    ProduceRequest {
        topic: "orders".into(),
        topic_id: topic_id.into(),
        partition,
        batches: encode_json_records(records, 1_800_000_000_000),
        acks,
        require_key: false,
    }
}

fn read(partition: u32, position: Position, wait_ms: u64) -> ReadRequest {
    ReadRequest {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition,
        position,
        max_records: 100,
        max_bytes: 1 << 20,
        wait_ms,
    }
}

/// UC: UC-LOG-011
#[test]
fn murmur2_matches_the_kafka_java_client() {
    // Values from Kafka's UtilsTest.
    assert_eq!(murmur::murmur2(b"21"), -973_932_308);
    assert_eq!(murmur::murmur2(b"foobar"), -790_332_482);
    assert_eq!(murmur::murmur2(b"a-little-bit-long-string"), -985_981_536);
    assert_eq!(
        murmur::murmur2(b"a-little-bit-longer-string"),
        -1_486_304_829
    );
    assert_eq!(
        murmur::murmur2(b"lkjh234lh9fiuh90y23oiuhsafujhadof229phr9h19h89h8"),
        -58_897_971
    );
    assert_eq!(murmur::murmur2(b"abc"), 479_470_107);
    // The same key always goes to the same partition, and keys spread.
    let p = murmur::partition_of(b"order-42", 12);
    assert_eq!(murmur::partition_of(b"order-42", 12), p);
    let used: std::collections::BTreeSet<u32> = (0..200)
        .map(|i| murmur::partition_of(format!("k{i}").as_bytes(), 12))
        .collect();
    assert_eq!(used.len(), 12);
}

/// UC: UC-LOG-011
#[test]
fn the_partition_is_the_explicit_one_the_key_s_or_the_next_in_turn() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    assert_eq!(s.choose_partition(4, Some(3), Some(b"x")).unwrap(), 3);
    assert!(s.choose_partition(4, Some(4), None).is_err());
    assert_eq!(
        s.choose_partition(4, None, Some(b"abc")).unwrap(),
        murmur::partition_of(b"abc", 4)
    );
    let turns: Vec<u32> = (0..8)
        .map(|_| s.choose_partition(4, None, None).unwrap())
        .collect();
    assert_eq!(turns, vec![0, 1, 2, 3, 0, 1, 2, 3]);
}

/// UC: UC-LOG-012
#[tokio::test]
async fn a_publication_gets_offsets_and_a_read_returns_the_records_with_their_headers() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let produced = s
        .produce(produce(
            "t1",
            0,
            &[json("{\"a\":1}", Some("order-1")), json("{\"a\":2}", None)],
            Acks::Quorum,
        ))
        .await
        .unwrap();
    assert_eq!(produced.offsets, vec![(0, 1)]);
    assert!(!produced.duplicate);
    let reply = s.read(read(0, Position::Earliest, 0)).await.unwrap();
    assert_eq!(
        (reply.start_offset, reply.end_offset, reply.next_offset),
        (0, 2, 2)
    );
    let records = reply.records(10).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].value, b"{\"a\":1}");
    assert_eq!(records[0].key.as_deref(), Some(b"order-1".as_slice()));
    assert_eq!(records[0].content_type, DEFAULT_CONTENT_TYPE);
    assert_eq!(
        records[0].headers,
        vec![("trace".to_owned(), Some("t1".to_owned()))]
    );
    assert_eq!(records[1].offset, 1);
    let id = records[1].id();
    assert_eq!(id::parse_record_id(&id), Some((0, 1)));
    // From an offset in the middle of the batch, only from there.
    let reply = s.read(read(0, Position::Offset(1), 0)).await.unwrap();
    assert_eq!(reply.records(10).unwrap().len(), 1);
    // Latest is the end: nothing yet.
    let reply = s.read(read(0, Position::Latest, 0)).await.unwrap();
    assert!(reply.batches.is_empty());
    assert_eq!(reply.next_offset, 2);
}

/// UC: UC-LOG-012
#[tokio::test]
async fn a_content_type_other_than_json_travels_in_a_reserved_header() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let mut record = json("hello", None);
    record.content_type = Some("text/plain".into());
    s.produce(produce("t1", 0, &[record], Acks::Leader))
        .await
        .unwrap();
    let records = s
        .read(read(0, Position::Earliest, 0))
        .await
        .unwrap()
        .records(10)
        .unwrap();
    assert_eq!(records[0].content_type, "text/plain");
    assert!(
        records[0]
            .headers
            .iter()
            .all(|(k, _)| !k.starts_with(RESERVED_HEADER_PREFIX))
    );
}

/// UC: UC-LOG-013
#[tokio::test]
async fn an_offset_outside_the_log_is_out_of_range_with_its_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    s.produce(produce("t1", 0, &[json("1", None)], Acks::Quorum))
        .await
        .unwrap();
    let error = s.read(read(0, Position::Offset(5), 0)).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::StreamOffsetOutOfRange);
    assert_eq!(error.details[0].message, "0");
    assert_eq!(error.details[1].message, "1");
}

/// UC: UC-LOG-013
#[tokio::test]
async fn a_read_at_the_end_waits_for_the_next_record() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let waiting = {
        let s = Arc::clone(&s);
        tokio::spawn(async move { s.read(read(0, Position::Offset(0), 5_000)).await })
    };
    tokio::task::yield_now().await;
    s.produce(produce("t1", 0, &[json("late", None)], Acks::Quorum))
        .await
        .unwrap();
    let reply = waiting.await.unwrap().unwrap();
    assert_eq!(reply.records(10).unwrap()[0].value, b"late");
}

fn idempotent(sequence: i32, values: &[&str]) -> Vec<u8> {
    let records: Vec<NewRecord<'_>> = values
        .iter()
        .map(|v| NewRecord {
            timestamp: 1,
            key: None,
            value: Some(v.as_bytes()),
            headers: vec![],
        })
        .collect();
    batch::encode(
        &records,
        Some(batch::Producer {
            id: 77,
            epoch: 0,
            base_sequence: sequence,
        }),
    )
}

/// UC: UC-LOG-014
#[tokio::test]
async fn an_idempotent_producer_writes_a_repeated_batch_once_and_refuses_a_gap() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let send = |sequence: i32, values: &[&str], acks: Acks| ProduceRequest {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition: 0,
        batches: idempotent(sequence, values),
        acks,
        require_key: false,
    };
    let first = s.produce(send(0, &["a", "b"], Acks::Quorum)).await.unwrap();
    assert_eq!(first.offsets, vec![(0, 1)]);
    let again = s.produce(send(0, &["a", "b"], Acks::Quorum)).await.unwrap();
    assert!(again.duplicate);
    assert_eq!(again.offsets, vec![(0, 1)]);
    let next = s.produce(send(2, &["c"], Acks::Quorum)).await.unwrap();
    assert_eq!(next.offsets, vec![(2, 2)]);
    let gap = s.produce(send(9, &["d"], Acks::Quorum)).await.unwrap_err();
    assert_eq!(gap.code, ErrorCode::StreamOutOfOrderSequence);
    let not_quorum = s.produce(send(3, &["d"], Acks::Leader)).await.unwrap_err();
    assert_eq!(not_quorum.code, ErrorCode::ValidationNotApplicable);
    assert_eq!(
        s.read(read(0, Position::Earliest, 0))
            .await
            .unwrap()
            .records(10)
            .unwrap()
            .len(),
        3
    );

    // A new primary (the node restarted the partition) rebuilds the table from the log.
    drop(s);
    let s = streams(tmp.path());
    let again = s.produce(send(2, &["c"], Acks::Quorum)).await.unwrap();
    assert!(again.duplicate);
    assert_eq!(again.offsets, vec![(2, 2)]);
}

/// UC: UC-LOG-015
#[tokio::test]
async fn acks_none_answers_without_offsets() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let produced = s
        .produce(produce("t1", 0, &[json("x", None)], Acks::None))
        .await
        .unwrap();
    assert!(produced.offsets.is_empty());
    assert_eq!(
        s.read(read(0, Position::Earliest, 0))
            .await
            .unwrap()
            .records(10)
            .unwrap()
            .len(),
        1
    );
}

/// UC: UC-LOG-002
#[tokio::test]
async fn a_compressed_batch_is_refused_as_not_applicable() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let mut bytes = encode_json_records(&[json("x", None)], 1);
    bytes[21..23].copy_from_slice(&1i16.to_be_bytes());
    let crc = batch::crc32c(&bytes[21..]);
    bytes[17..21].copy_from_slice(&crc.to_be_bytes());
    let request = ProduceRequest {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition: 0,
        batches: bytes,
        acks: Acks::Quorum,
        require_key: false,
    };
    let error = s.produce(request).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::ValidationNotApplicable);
}

/// UC: UC-LOG-007
#[tokio::test]
async fn removing_the_topic_deletes_its_partition_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    s.produce(produce("t1", 0, &[json("x", None)], Acks::Quorum))
        .await
        .unwrap();
    assert!(
        tmp.path()
            .join("orders")
            .join("0")
            .join("partition.meta")
            .is_file()
    );
    s.remove_topic("orders");
    assert!(!tmp.path().join("orders").join("0").exists());
    assert!(s.local("t1", 0).is_none());
}

/// UC: UC-LOG-035
#[tokio::test]
async fn a_node_started_on_the_same_disk_finds_its_partitions_where_they_were() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let s = streams(tmp.path());
        s.produce(produce(
            "t1",
            0,
            &[json("a", None), json("b", None)],
            Acks::Quorum,
        ))
        .await
        .unwrap();
        s.close();
    }
    // A new life: nothing is opened until someone asks where the partition is.
    let s = streams(tmp.path());
    assert!(s.local("t1", 0).is_none());
    let found = s.position_local("orders", "t1", 0).unwrap();
    assert!(found.present);
    assert_eq!(found.end, 2);
    assert!(!found.leading);
    // A partition that was never here is absent, and asking does not create it.
    let absent = s.position_local("orders", "t1", 1).unwrap();
    assert!(!absent.present);
    assert!(!tmp.path().join("orders").join("1").exists());
    // Alone, the node takes it over and goes on after what it had.
    let produced = s
        .produce(produce("t1", 0, &[json("c", None)], Acks::Quorum))
        .await
        .unwrap();
    assert_eq!(produced.offsets, vec![(2, 2)]);
}

/// UC: UC-LOG-035
#[tokio::test]
async fn a_catch_up_read_is_served_by_a_node_that_does_not_lead() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    s.produce(produce(
        "t1",
        0,
        &[json("a", None), json("b", None)],
        Acks::Quorum,
    ))
    .await
    .unwrap();
    // Not the primary any more (as after a ring change): a normal fetch is refused, a catch-up is served.
    s.reconcile();
    let item = FetchItem {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition: 0,
        offset: 0,
        epoch: None,
        committed: 0,
    };
    let served = s.serve_catch_up(&item, 1 << 20);
    assert!(served.error.is_none());
    assert!(!served.batches.is_empty());
    let absent = s.serve_catch_up(
        &FetchItem {
            partition: 3,
            ..item
        },
        1 << 20,
    );
    assert_eq!(absent.error.as_deref(), Some("absent"));
}

/// UC: UC-LOG-045
#[test]
fn a_replica_keeps_the_groups_its_primary_reports_and_a_restore_counts_them_as_moved() {
    use super::groups::{Committed, Groups};
    let week = Duration::from_secs(7 * 24 * 3600);
    let now_ms = 1_800_000_000_000;
    let mut replica = Groups::default();
    replica.merge_offsets(&[("billing".into(), 4)], now_ms);
    replica.expire(Instant::now(), now_ms + 60_000, week);
    assert_eq!(replica.committed("billing").map(|c| c.offset), Some(4));

    let mut restored = Groups::default();
    let saved = [(
        "billing".to_owned(),
        Committed {
            offset: 4,
            at_ms: 1,
        },
    )];
    restored.restore(&saved, true, now_ms);
    restored.expire(Instant::now(), now_ms, week);
    assert_eq!(restored.committed("billing").map(|c| c.offset), Some(4));
    // A reset to an earlier offset is not undone by an old copy of the bucket.
    restored.reset("billing", 1, now_ms);
    restored.restore(&saved, false, now_ms);
    assert_eq!(restored.committed("billing").map(|c| c.offset), Some(1));
}
