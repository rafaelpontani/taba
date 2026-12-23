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
        transactional_id: None,
        find_from_ms: None,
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
        isolation: Isolation::Committed,
        raw: false,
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
        transactional_id: None,
        find_from_ms: None,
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

/// The batch `plain` with its records gzipped, as a Kafka client writes it.
fn gzipped(plain: &[u8], codec: i16) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(&plain[batch::HEADER_LEN..]).unwrap();
    let mut bytes = plain[..batch::HEADER_LEN].to_vec();
    bytes.extend_from_slice(&e.finish().unwrap());
    let length = i32::try_from(bytes.len() - batch::LENGTH_PREFIX).unwrap();
    bytes[8..12].copy_from_slice(&length.to_be_bytes());
    bytes[21..23].copy_from_slice(&codec.to_be_bytes());
    let crc = batch::crc32c(&bytes[21..]);
    bytes[17..21].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn produce_bytes(bytes: Vec<u8>) -> ProduceRequest {
    ProduceRequest {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition: 0,
        batches: bytes,
        acks: Acks::Quorum,
        require_key: false,
        transactional_id: None,
        find_from_ms: None,
    }
}

/// UC: UC-LOG-002, UC-LOG-049
#[tokio::test]
async fn a_compressed_batch_is_stored_written_out_and_an_unknown_codec_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let s = streams(tmp.path());
    let plain = encode_json_records(&[json("x", None), json("y", None)], 1);
    let produced = s.produce(produce_bytes(gzipped(&plain, 1))).await.unwrap();
    assert_eq!(produced.offsets.len(), 1);
    let stored = s.read(read(0, Position::Earliest, 0)).await.unwrap();
    // The log holds the batch as if the client had not compressed it.
    let records = stored.records(10).unwrap();
    assert_eq!(records.len(), 2);
    let raw = &stored.batches;
    let header = batch::parse_header(raw).unwrap();
    assert_eq!(header.attributes & 0x07, 0, "stored without a codec");
    assert_eq!(
        &raw[batch::HEADER_LEN..header.size],
        &plain[batch::HEADER_LEN..]
    );

    let error = s
        .produce(produce_bytes(gzipped(&plain, 6)))
        .await
        .unwrap_err();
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
        groups_version: None,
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
            version: OffsetsVersion::default(),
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

/// UC: UC-LOG-051
#[test]
fn a_new_primary_keeps_the_latest_move_of_each_group_and_a_copy_follows_its_primary() {
    use super::groups::Groups;
    let mut primary = Groups::default();
    primary.lead(3);
    primary.commit("billing", 9, 1);
    let mut near = Groups::default();
    near.adopt(&primary.versioned(), primary.version(), 1);
    // The group goes back: the copy of a moment ago is older, though its offset is further ahead.
    primary.reset("billing", 2, 1);
    primary.commit("audit", 5, 1);
    let mut far = Groups::default();
    far.adopt(&primary.versioned(), primary.version(), 1);
    for (mut heir, other) in [(near, far), {
        let mut near = Groups::default();
        near.merge_offsets(&[("billing".into(), 9)], 1);
        let mut far = Groups::default();
        far.adopt(&primary.versioned(), primary.version(), 1);
        (far, near)
    }] {
        heir.merge_versioned(&other.versioned(), 2);
        heir.lead(4);
        assert_eq!(
            heir.offsets_snapshot(),
            vec![("audit".into(), 5), ("billing".into(), 2)]
        );
        assert!(heir.version() > primary.version());
    }
    // A copy does not forget a group by itself; when the primary forgets it, the copy does too.
    let mut copy = Groups::default();
    copy.adopt(&primary.versioned(), primary.version(), 1);
    let (now, week) = (Instant::now(), Duration::from_secs(7 * 24 * 3600));
    let later = 2 + u64::try_from(week.as_millis()).unwrap();
    copy.expire(now, later, week);
    assert_eq!(copy.names().len(), 2);
    primary.expire(now, later, week);
    assert!(primary.version() > copy.version());
    copy.adopt(&primary.versioned(), primary.version(), later);
    assert!(copy.names().is_empty());
}

/// UC: UC-LOG-051
#[test]
fn the_offsets_file_reads_back_with_its_versions_and_without_them() {
    use super::groups::{GROUPS_FILE, Groups};
    let tmp = tempfile::tempdir().unwrap();
    // As an earlier release wrote it.
    std::fs::write(
        tmp.path().join(GROUPS_FILE),
        br#"{"billing":{"offset":4,"atMs":7}}"#,
    )
    .unwrap();
    let mut groups = Groups::load(tmp.path());
    assert_eq!(groups.offsets_snapshot(), vec![("billing".into(), 4)]);
    groups.lead(2);
    groups.reset("billing", 1, 8);
    groups.save(tmp.path());
    let again = Groups::load(tmp.path());
    assert_eq!(again.versioned(), groups.versioned());
    assert_eq!(again.version(), groups.version());
}

/// UC: UC-GTW-054
#[test]
fn the_live_members_of_each_group_are_the_ones_whose_lease_has_not_run_out() {
    use super::groups::Groups;
    let mut groups = Groups::default();
    let now = tokio::time::Instant::now();
    let lease = Duration::from_secs(10);
    groups.heartbeat("billing", "b", lease, now);
    groups.heartbeat("billing", "a", lease, now);
    groups.heartbeat("audit", "c", Duration::from_secs(1), now);
    groups.heartbeat("gone", "d", lease, now);
    groups.leave("gone", "d");
    assert_eq!(
        groups.live_members(now),
        vec![
            ("audit".to_owned(), vec!["c".to_owned()]),
            ("billing".to_owned(), vec!["a".to_owned(), "b".to_owned()]),
        ]
    );
    // After a second, the member of `audit` is no longer live, and a group with none is left out.
    assert_eq!(
        groups.live_members(now + Duration::from_secs(2)),
        vec![("billing".to_owned(), vec!["a".to_owned(), "b".to_owned()])]
    );
}

mod coordinated_groups {
    use std::sync::Arc;
    use std::time::Duration;

    use super::super::coordinated::{
        Assignment, CoordinateReply, CoordinateRequest, Coordinated, Protocol,
    };
    use tokio::time::Instant;

    fn join(member: &str, protocols: &[(&str, &str)]) -> CoordinateRequest {
        CoordinateRequest::Join {
            group: "workers".into(),
            member: member.into(),
            protocol_type: "connect".into(),
            protocols: protocols
                .iter()
                .map(|(name, meta)| Protocol {
                    name: (*name).into(),
                    metadata: meta.as_bytes().to_vec(),
                })
                .collect(),
            session_ms: 10_000,
        }
    }

    fn joined(reply: CoordinateReply) -> (i32, String, String, Vec<(String, String)>) {
        match reply {
            CoordinateReply::Joined {
                generation,
                protocol,
                leader,
                members,
            } => (
                generation,
                protocol,
                leader,
                members
                    .into_iter()
                    .map(|p| (p.name, String::from_utf8(p.metadata).unwrap()))
                    .collect(),
            ),
            other => panic!("not joined: {other:?}"),
        }
    }

    fn heartbeat(member: &str, generation: i32) -> CoordinateRequest {
        CoordinateRequest::Heartbeat {
            group: "workers".into(),
            member: member.into(),
            generation,
        }
    }

    fn sync(
        member: &str,
        generation: i32,
        assignments: &[(&str, &str)],
        wait_ms: u64,
    ) -> CoordinateRequest {
        CoordinateRequest::Sync {
            group: "workers".into(),
            member: member.into(),
            generation,
            assignments: assignments
                .iter()
                .map(|(m, a)| Assignment {
                    member: (*m).into(),
                    assignment: a.as_bytes().to_vec(),
                })
                .collect(),
            wait_ms,
        }
    }

    /// UC: UC-GTW-057
    #[test]
    fn the_first_member_leads_sees_every_members_metadata_and_a_new_member_is_a_new_generation() {
        let groups = Coordinated::default();
        let now = Instant::now();
        let (alone, protocol, leader, members) =
            joined(groups.handle_now(join("b", &[("sessioned", "mb"), ("default", "mb0")]), now));
        assert_eq!((protocol.as_str(), leader.as_str()), ("sessioned", "b"));
        assert_eq!(members, vec![("b".into(), "mb".into())]);
        // `a` joins: it sorts first and leads; the protocol is the first of the leader's that both have.
        let (both, protocol, leader, members) =
            joined(groups.handle_now(join("a", &[("default", "ma"), ("sessioned", "ma1")]), now));
        assert_ne!(alone, both);
        assert_eq!((protocol.as_str(), leader.as_str()), ("default", "a"));
        assert_eq!(
            members,
            vec![("a".into(), "ma".into()), ("b".into(), "mb0".into())]
        );
        // `b` finds out at its heartbeat and joins again: a follower's answer has no member.
        assert_eq!(
            groups.handle_now(heartbeat("b", alone), now),
            CoordinateReply::Rebalance
        );
        let (again, _, leader, members) =
            joined(groups.handle_now(join("b", &[("sessioned", "mb"), ("default", "mb0")]), now));
        assert_eq!((again, leader.as_str(), members.len()), (both, "a", 0));
        assert_eq!(
            groups.handle_now(heartbeat("b", both), now),
            CoordinateReply::Done
        );
        // New metadata of a member is a new generation (a worker that read a new configuration).
        let (changed, ..) = joined(groups.handle_now(join("a", &[("default", "ma2")]), now));
        assert_ne!(changed, both);
    }

    /// UC: UC-GTW-057
    #[test]
    fn the_followers_get_the_part_the_leader_gave_them_and_an_old_generation_joins_again() {
        let groups = Coordinated::default();
        let now = Instant::now();
        groups.handle_now(join("a", &[("default", "x")]), now);
        let (generation, ..) = joined(groups.handle_now(join("b", &[("default", "y")]), now));
        // Before the leader's sync, a follower that cannot wait is told to join again.
        assert_eq!(
            groups.handle_now(sync("b", generation, &[], 0), now),
            CoordinateReply::Rebalance
        );
        assert_eq!(
            groups.handle_now(
                sync("a", generation, &[("a", "task-0"), ("b", "task-1")], 0),
                now
            ),
            CoordinateReply::Synced {
                assignment: b"task-0".to_vec()
            }
        );
        assert_eq!(
            groups.handle_now(sync("b", generation, &[], 0), now),
            CoordinateReply::Synced {
                assignment: b"task-1".to_vec()
            }
        );
        assert_eq!(
            groups.handle_now(sync("b", generation + 1, &[], 0), now),
            CoordinateReply::Rebalance
        );
        // A member that left, or whose session ran out, is unknown; the rest is a new generation.
        assert_eq!(
            groups.handle_now(
                CoordinateRequest::Leave {
                    group: "workers".into(),
                    member: "b".into()
                },
                now
            ),
            CoordinateReply::Done
        );
        assert_eq!(
            groups.handle_now(heartbeat("b", generation), now),
            CoordinateReply::UnknownMember
        );
        assert_eq!(
            groups.handle_now(heartbeat("a", generation), now),
            CoordinateReply::Rebalance
        );
        let later = now + Duration::from_secs(11);
        assert_eq!(
            groups.handle_now(heartbeat("a", generation), later),
            CoordinateReply::UnknownMember
        );
    }

    /// UC: UC-GTW-057
    #[tokio::test]
    async fn a_follower_waits_for_the_leaders_sync() {
        let groups = Arc::new(Coordinated::default());
        let now = Instant::now();
        groups.handle_now(join("a", &[("default", "x")]), now);
        let (generation, ..) = joined(groups.handle_now(join("b", &[("default", "y")]), now));
        let waiting = tokio::spawn({
            let groups = Arc::clone(&groups);
            async move { groups.handle(sync("b", generation, &[], 60_000)).await }
        });
        // The follower's sync is parked; the leader's wakes it with its part.
        groups
            .handle(sync("a", generation, &[("b", "yours")], 0))
            .await;
        assert_eq!(
            waiting.await.unwrap(),
            CoordinateReply::Synced {
                assignment: b"yours".to_vec()
            }
        );
    }

    /// UC: UC-GTW-057
    #[test]
    fn a_member_of_another_protocol_type_or_with_no_common_protocol_is_refused() {
        let groups = Coordinated::default();
        let now = Instant::now();
        groups.handle_now(join("a", &[("default", "x")]), now);
        let mut other = join("b", &[("default", "y")]);
        if let CoordinateRequest::Join { protocol_type, .. } = &mut other {
            *protocol_type = "sr".into();
        }
        assert_eq!(
            groups.handle_now(other, now),
            CoordinateReply::InconsistentProtocol
        );
        assert_eq!(
            groups.handle_now(join("b", &[("v2", "y")]), now),
            CoordinateReply::InconsistentProtocol
        );
        // The refused member is not kept: the group is still `a` alone.
        let (_, _, leader, members) =
            joined(groups.handle_now(join("a", &[("default", "x")]), now));
        assert_eq!((leader.as_str(), members.len()), ("a", 1));
    }
}

/// Runs the fetches of `replica` from `primary` until one brings nothing; panics if they never end.
fn follow(primary: &Streams, replica: &Streams) {
    for _ in 0..20 {
        let p = replica.open("orders", "t1", 0).unwrap();
        let item = FetchItem {
            topic: "orders".into(),
            topic_id: "t1".into(),
            partition: 0,
            offset: p.log.end_offset(),
            epoch: p.log.latest_epoch().map(|(e, _)| e),
            committed: 0,
            groups_version: None,
        };
        let fetched = primary.serve_catch_up(&item, 1 << 20);
        assert_eq!(fetched.error, None);
        replica.apply_fetch("orders", &fetched).unwrap();
        if fetched.batches.is_empty() && fetched.truncate_to.is_none() {
            return;
        }
    }
    panic!("the replica never catches up");
}

/// UC: UC-LOG-052
#[test]
fn a_replica_with_an_epoch_the_primary_never_had_cuts_it_and_catches_up() {
    // The epochs, with how many records each one wrote, on the primary and on the replica.
    type Epochs<'a> = &'a [(u32, usize)];
    let cases: [(Epochs, Epochs); 4] = [
        // Both empty: the replica led for a while and nobody published.
        (&[(4, 0)], &[(2, 0), (3, 0)]),
        (&[(1, 2), (4, 1)], &[(1, 2), (3, 0)]),
        // What the replica wrote ends before the primary's log does.
        (&[(1, 5), (4, 3)], &[(1, 2), (3, 2)]),
        (&[(1, 2), (4, 0)], &[(1, 2), (3, 4)]),
    ];
    for (theirs, mine) in cases {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (primary, replica) = (streams(a.path()), streams(b.path()));
        let mut ends = Vec::new();
        for (node, epochs) in [(&primary, theirs), (&replica, mine)] {
            let log = node.open("orders", "t1", 0).unwrap();
            for (epoch, records) in epochs {
                log.log.begin_epoch(*epoch).unwrap();
                for n in 0..*records {
                    let body = json(&format!("\"{epoch}-{n}\""), None);
                    let batch = encode_json_records(&[body], 0);
                    log.log.append(&mut [batch], *epoch, 0).unwrap();
                }
            }
            ends.push(log.log.end_offset());
        }
        follow(&primary, &replica);
        let read = |node: &Arc<Streams>| {
            let log = node.open("orders", "t1", 0).unwrap();
            // One read stays in one segment.
            let mut bytes = Vec::new();
            let mut offset = 0;
            while offset < log.log.end_offset() {
                let read = log.log.read(offset, 1 << 20, u64::MAX).unwrap();
                offset = read.next_offset;
                bytes.extend(read.bytes);
            }
            bytes
        };
        assert_eq!(read(&replica), read(&primary), "{theirs:?} {mine:?}");
    }
}

/// UC: UC-LOG-056
#[test]
fn the_producers_of_the_transactions_of_one_millisecond_do_not_repeat() {
    let dir = tempfile::tempdir().unwrap();
    // The clock stands still: only the random part of an id tells it from the others.
    let streams = streams(dir.path());
    let ids: std::collections::HashSet<i64> = (0..20_000)
        .map(|_| streams.new_once_producer_id())
        .collect();
    assert_eq!(ids.len(), 20_000);
    let once = crate::storage::log::producers::is_once;
    assert!(ids.iter().all(|id| once(*id)));
    assert!(!once(streams.new_producer_id()));
}
