//! The transactions that stay open between calls, on one node: the coordinator, the partitions and the groups.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::open::{GroupMove, Producer, Step, Target};
use super::*;
use crate::core::clock::ManualClock;
use crate::engine::log::{
    Acks, Isolation, Position, ProduceRequest, ReadReply, ReadRequest, StreamRules,
};
use crate::storage::log::batch::{self, NewRecord};

struct Node {
    streams: Arc<Streams>,
    transactions: Arc<Transactions>,
    clock: Arc<ManualClock>,
}

fn node(dir: &Path) -> Node {
    let clock = Arc::new(ManualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    ));
    let env = crate::config::MapEnv::new([("TABA_REPLICATION_FACTOR", "1")]);
    let rules = crate::config::Config::parse(None, &env)
        .unwrap()
        .transactions;
    let streams = Streams::new(dir, "node-a".into(), StreamRules::default(), clock.clone());
    let transactions = Transactions::new(streams.clone(), clock.clone(), rules, None);
    Node {
        streams,
        transactions,
        clock,
    }
}

fn target(partition: u32) -> Target {
    Target {
        topic: "orders".into(),
        topic_id: "t1".into(),
        partition,
    }
}

impl Node {
    async fn start(&self, id: &str) -> Producer {
        // A transaction the last instance left open is being aborted: the client comes back, as a Kafka one does.
        loop {
            match self.transactions.start_producer(id, 60_000, None).await {
                Ok((producer_id, epoch)) => {
                    return Producer {
                        transactional_id: id.to_owned(),
                        producer_id,
                        epoch,
                    };
                }
                Err(e) => assert_eq!(e.code, ErrorCode::TransactionInProgress),
            }
            tokio::task::yield_now().await;
        }
    }

    async fn add(&self, producer: &Producer, partition: u32) -> Result<(), TabaError> {
        let targets = vec![target(partition)];
        self.transactions
            .step(producer.clone(), Step::Partitions { targets })
            .await
    }

    async fn end(&self, producer: &Producer, commit: bool) -> Result<(), TabaError> {
        self.transactions
            .step(producer.clone(), Step::End { commit })
            .await
    }

    async fn write(
        &self,
        producer: &Producer,
        partition: u32,
        sequence: i32,
        value: &str,
    ) -> Result<(u64, u64), TabaError> {
        let record = NewRecord {
            timestamp: 1,
            key: None,
            value: Some(value.as_bytes()),
            headers: Vec::new(),
        };
        let mut batches = batch::encode(
            &[record],
            Some(batch::Producer {
                id: producer.producer_id,
                epoch: producer.epoch,
                base_sequence: sequence,
            }),
        );
        batch::make_transactional(&mut batches);
        self.streams
            .produce(ProduceRequest {
                topic: "orders".into(),
                topic_id: "t1".into(),
                partition,
                batches,
                acks: Acks::Quorum,
                require_key: false,
                transactional_id: Some(producer.transactional_id.clone()),
                find_from_ms: None,
            })
            .await
            .map(|p| p.offsets[0])
    }

    async fn read(&self, partition: u32, isolation: Isolation, raw: bool) -> ReadReply {
        self.streams
            .read(ReadRequest {
                topic: "orders".into(),
                topic_id: "t1".into(),
                partition,
                position: Position::Earliest,
                max_records: 100,
                max_bytes: 1 << 20,
                wait_ms: 0,
                isolation,
                raw,
            })
            .await
            .unwrap()
    }

    async fn values(&self, partition: u32, isolation: Isolation) -> Vec<String> {
        self.read(partition, isolation, false)
            .await
            .records(100)
            .unwrap()
            .into_iter()
            .map(|r| String::from_utf8(r.value).unwrap())
            .collect()
    }
}

/// UC: UC-TRX-015
#[tokio::test]
async fn a_transaction_shows_in_every_partition_or_in_none() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let p = node.start("tx").await;
    for (commit, value) in [(true, "yes"), (false, "no")] {
        let sequence = i32::from(!commit);
        for partition in [0, 1] {
            node.add(&p, partition).await.unwrap();
            node.write(&p, partition, sequence, value).await.unwrap();
        }
        let before = node.values(0, Isolation::Committed).await;
        assert!(!before.contains(&value.to_owned()));
        let all = node.values(0, Isolation::Uncommitted).await;
        assert!(all.contains(&value.to_owned()));
        node.end(&p, commit).await.unwrap();
        // Repeated because the answer was lost: the same answer.
        node.end(&p, commit).await.unwrap();
        assert_eq!(
            node.end(&p, !commit).await.unwrap_err().code,
            ErrorCode::TransactionInvalidState
        );
    }
    for partition in [0, 1] {
        assert_eq!(node.values(partition, Isolation::Committed).await, ["yes"]);
        assert_eq!(
            node.values(partition, Isolation::Uncommitted).await,
            ["yes", "no"]
        );
        // What a Kafka client gets: every batch, and which transaction it leaves out.
        let raw = node.read(partition, Isolation::Committed, true).await;
        assert_eq!((raw.end_offset, raw.stable_offset), (4, Some(4)));
        assert_eq!(raw.aborted.len(), 1);
        assert_eq!((raw.aborted[0].first, raw.aborted[0].last), (2, 3));
    }
}

/// UC: UC-TRX-016
#[tokio::test]
async fn a_batch_outside_the_open_transaction_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let p = node.start("tx").await;
    let code = |r: Result<(u64, u64), TabaError>| r.unwrap_err().code;
    assert_eq!(
        code(node.write(&p, 0, 0, "x").await),
        ErrorCode::TransactionInvalidState
    );
    node.add(&p, 0).await.unwrap();
    assert_eq!(
        code(node.write(&p, 1, 0, "x").await),
        ErrorCode::TransactionInvalidState
    );
    node.write(&p, 0, 0, "x").await.unwrap();
    node.end(&p, true).await.unwrap();
    // The same batch again is the same record; another one after the end does not open anything.
    assert_eq!(node.write(&p, 0, 0, "x").await.unwrap(), (0, 0));
    assert_eq!(
        code(node.write(&p, 0, 1, "y").await),
        ErrorCode::TransactionInvalidState
    );
    let stranger = Producer {
        producer_id: p.producer_id + 1,
        ..p.clone()
    };
    assert_eq!(
        node.add(&stranger, 0).await.unwrap_err().code,
        ErrorCode::TransactionNotFound
    );
}

/// UC: UC-TRX-017
#[tokio::test]
async fn whoever_starts_again_fences_the_last_instance_and_aborts_what_it_had_open() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let old = node.start("tx").await;
    node.add(&old, 0).await.unwrap();
    node.write(&old, 0, 0, "zombie").await.unwrap();
    let new = node.start("tx").await;
    assert_eq!(new.producer_id, old.producer_id);
    assert!(new.epoch > old.epoch);
    assert_eq!(
        node.write(&old, 0, 1, "late").await.unwrap_err().code,
        ErrorCode::StreamProducerFenced
    );
    assert_eq!(
        node.end(&old, true).await.unwrap_err().code,
        ErrorCode::StreamProducerFenced
    );
    node.add(&new, 0).await.unwrap();
    node.write(&new, 0, 0, "new").await.unwrap();
    node.end(&new, true).await.unwrap();
    assert_eq!(node.values(0, Isolation::Committed).await, ["new"]);
    // A producer that recovers says who it was; the same question again gets the same answer.
    let last = Some((new.producer_id, new.epoch));
    let start = || node.transactions.start_producer("tx", 60_000, last);
    let next = start().await.unwrap();
    assert_eq!(next, (new.producer_id, new.epoch + 1));
    assert_eq!(start().await.unwrap(), next);
    let gone = Some((new.producer_id, old.epoch));
    assert_eq!(
        node.transactions
            .start_producer("tx", 60_000, gone)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StreamProducerFenced
    );
}

/// UC: UC-TRX-018
#[tokio::test]
async fn a_transaction_open_for_longer_than_its_timeout_is_aborted() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let p = node.start("tx").await;
    node.add(&p, 0).await.unwrap();
    node.write(&p, 0, 0, "slow").await.unwrap();
    node.transactions.take_care("k:tx").await;
    node.add(&p, 1).await.expect("its time has not come");
    node.clock.advance(Duration::from_secs(61));
    node.transactions.take_care("k:tx").await;
    assert_eq!(
        node.end(&p, true).await.unwrap_err().code,
        ErrorCode::StreamProducerFenced
    );
    assert!(node.values(0, Isolation::Committed).await.is_empty());
    let partition = node.streams.local("t1", 0).unwrap();
    assert_eq!(partition.readable_end(Isolation::Committed), 2);
}

/// UC: UC-TRX-019
#[tokio::test]
async fn the_offsets_move_with_the_commit_and_are_pending_until_then() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let p = node.start("tx").await;
    // Something to have an offset of.
    node.add(&p, 0).await.unwrap();
    for n in 0..5 {
        node.write(&p, 0, n, "r").await.unwrap();
    }
    node.end(&p, true).await.unwrap();
    let group = || "app".to_owned();
    let offsets = |offset| Step::Offsets {
        group: group(),
        moves: vec![GroupMove {
            group: group(),
            target: target(0),
            offset,
        }],
    };
    let step = |step| node.transactions.step(p.clone(), step);
    let committed = || node.streams.local("t1", 0).unwrap().group_offset("app");
    assert_eq!(
        step(offsets(3)).await.unwrap_err().code,
        ErrorCode::TransactionInvalidState
    );
    for (commit, offset, expected) in [(false, 3, None), (true, 4, Some(4)), (true, 2, Some(2))] {
        let before = committed();
        step(Step::Group { group: group() }).await.unwrap();
        // Which partitions is not known yet: it may be any.
        let pending = node.transactions.pending_offsets("app").await.unwrap();
        assert!(pending.has("t1", 7));
        step(offsets(offset)).await.unwrap();
        let pending = node.transactions.pending_offsets("app").await.unwrap();
        assert!(pending.has("t1", 0) && !pending.has("t1", 7));
        let other = node.transactions.pending_offsets("another").await.unwrap();
        assert!(!other.has("t1", 0));
        assert_eq!(committed(), before);
        node.end(&p, commit).await.unwrap();
        let pending = node.transactions.pending_offsets("app").await.unwrap();
        assert!(!pending.has("t1", 0));
        assert_eq!(committed(), expected);
    }
}

/// UC: UC-TRX-020
#[tokio::test]
async fn a_decided_transaction_is_applied_by_the_next_coordinator() {
    let tmp = tempfile::tempdir().unwrap();
    let producer = {
        let node = node(tmp.path());
        let p = node.start("tx").await;
        node.add(&p, 0).await.unwrap();
        node.write(&p, 0, 0, "decided").await.unwrap();
        // The decision was written and the coordinator stopped there.
        let entry = node.transactions.log.entry("k:tx").await.unwrap();
        let mut record: open::Record = entry.get().unwrap();
        record.state = open::State::Committing;
        record.due_ms = 0;
        entry.put(Some(&record)).await.unwrap();
        drop(entry);
        assert!(node.values(0, Isolation::Committed).await.is_empty());
        node.streams.close();
        p
    };
    let node = node(tmp.path());
    assert!(node.transactions.ready().await);
    node.streams.open("orders", "t1", 0).unwrap();
    node.transactions.take_care("k:tx").await;
    assert_eq!(node.values(0, Isolation::Committed).await, ["decided"]);
    // The same coordinator state, for the client that asks again.
    node.end(&producer, true).await.unwrap();
}

/// UC: UC-TRX-021
#[tokio::test]
async fn an_open_transaction_no_coordinator_knows_is_aborted_in_the_partition() {
    let tmp = tempfile::tempdir().unwrap();
    let node = node(tmp.path());
    let lost = node.start("lost").await;
    let known = node.start("known").await;
    for (partition, p) in [(0, &lost), (1, &known)] {
        node.add(p, partition).await.unwrap();
        node.write(p, partition, 0, "x").await.unwrap();
    }
    let entry = node.transactions.log.entry("k:lost").await.unwrap();
    entry.put::<open::Record>(None).await.unwrap();
    drop(entry);
    let end = |partition| {
        node.streams
            .local("t1", partition)
            .unwrap()
            .readable_end(Isolation::Committed)
    };
    node.clock.advance(Duration::from_secs(10));
    node.streams.end_abandoned(60_000).await;
    assert_eq!((end(0), end(1)), (0, 0), "too early");
    node.clock.advance(Duration::from_secs(60));
    node.streams.end_abandoned(60_000).await;
    assert_eq!((end(0), end(1)), (2, 0));
    assert!(node.values(0, Isolation::Committed).await.is_empty());
}
