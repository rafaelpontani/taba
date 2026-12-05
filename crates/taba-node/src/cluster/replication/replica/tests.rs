use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::cluster::protocol::MessageRecord;
use crate::config::{Config, MapEnv};
use crate::core::clock::ManualClock;
use crate::core::id;
use crate::engine::messages::MessageRules;
use crate::engine::topics::{CreateTopic, Kind, TopicRules};
use crate::storage::messages::MessageStore;
use crate::storage::topics::MemoryTopicStore;

struct Harness {
    replica: Arc<Replica>,
    clock: Arc<ManualClock>,
    messages: Arc<Messages>,
    _dir: tempfile::TempDir,
}

async fn harness() -> Harness {
    let config = Config::parse(None, &MapEnv::new([("TABA_REPLICATION_FACTOR", "1")])).unwrap();
    let clock = Arc::new(ManualClock::at_doc_epoch());
    let topics = Arc::new(Topics::new(
        TopicRules::from_config(&config),
        Arc::new(MemoryTopicStore::default()),
        clock.clone(),
        Vec::new(),
    ));
    topics
        .create(CreateTopic {
            stream: Default::default(),
            name: "orders".into(),
            kind: Kind::Queue,
            tags: None,
            prefixes: None,
            volatile: None,
            idle_timeout: None,
            fifo: None,
            max_message_bytes: None,
            ttl: None,
            max_deliveries: None,
        })
        .await
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MessageStore::new(dir.path(), config.storage.db_synchronous));
    let messages = Messages::new(
        topics.clone(),
        clock.clone(),
        MessageRules::from_config(&config),
        store,
    );
    let replica = Replica::new(
        messages.clone(),
        topics,
        clock.clone(),
        Arc::new(Telemetry::from_config(&config, "n")),
        Duration::from_secs(60),
    );
    Harness {
        replica,
        clock,
        messages,
        _dir: dir,
    }
}

fn record(topic: &str, id: &str) -> MessageRecord {
    MessageRecord {
        id: id.to_owned(),
        topic: topic.to_owned(),
        body: b"hello".to_vec().into(),
        content_type: "text/plain".into(),
        group_id: None,
        deduplication_id: None,
        delivery_count: 0,
        invisible_until_ms: None,
        receipt_token: None,
        dead_lettered_ms: None,
        dead_letter_reason: None,
        delete_at_ms: None,
    }
}

fn register(operation_id: &str, topic: &str, message: &str) -> Step<MessageRegisterRequest> {
    Step::Register(MessageRegisterRequest {
        operation_id: operation_id.to_owned(),
        coordinator_id: "coordinator".into(),
        kind: WriteKind::Publish,
        message: record(topic, message),
        source_topic: None,
    })
}

fn commit(operation_id: &str) -> Step<MessageRegisterRequest> {
    Step::Commit(OperationRef {
        operation_id: operation_id.to_owned(),
    })
}

fn rollback(operation_id: &str) -> Step<MessageRegisterRequest> {
    Step::Rollback(OperationRef {
        operation_id: operation_id.to_owned(),
    })
}

fn expected(operation_id: &str) -> Ack {
    Ack {
        operation_id: operation_id.to_owned(),
        accepted: true,
    }
}

/// UC: UC-ESC-026
#[tokio::test]
async fn repeating_register_or_commit_returns_the_same_ack_without_a_new_effect() {
    let h = harness().await;
    let message = id::new_at(1_791_288_000_000);
    let op = id::new_at(1_791_288_000_001);
    let write = |step| h.replica.write("orders", &message, step);

    assert_eq!(
        write(register(&op, "orders", &message)).await.unwrap(),
        expected(&op)
    );
    assert_eq!(
        write(register(&op, "orders", &message)).await.unwrap(),
        expected(&op),
        "the repeated register confirms again"
    );
    assert_eq!(
        h.replica.pending(),
        1,
        "and does not open a second operation"
    );
    assert!(
        h.messages
            .message_info("orders", &message)
            .unwrap()
            .is_none(),
        "nothing is visible before the commit"
    );

    assert_eq!(write(commit(&op)).await.unwrap(), expected(&op));
    assert_eq!(write(commit(&op)).await.unwrap(), expected(&op));
    assert_eq!(h.replica.pending(), 0);
    assert!(
        h.messages
            .message_info("orders", &message)
            .unwrap()
            .is_some()
    );

    // Proof that the repeated commit applies nothing: the message goes away and a new commit or
    // register of the same `operationId` does not bring it back.
    h.messages.apply_ack("orders", &message).unwrap();
    assert!(
        h.messages
            .message_info("orders", &message)
            .unwrap()
            .is_none()
    );
    assert_eq!(write(commit(&op)).await.unwrap(), expected(&op));
    assert_eq!(
        write(register(&op, "orders", &message)).await.unwrap(),
        expected(&op),
        "a register after the commit is still the same Ack"
    );
    assert_eq!(h.replica.pending(), 0);
    assert!(
        h.messages
            .message_info("orders", &message)
            .unwrap()
            .is_none()
    );
}

/// UC: UC-ESC-026
#[tokio::test]
async fn repeating_rollback_returns_the_same_ack_and_the_message_never_appears() {
    let h = harness().await;
    let message = id::new_at(1_791_288_000_010);
    let op = id::new_at(1_791_288_000_011);
    let write = |step| h.replica.write("orders", &message, step);

    write(register(&op, "orders", &message)).await.unwrap();
    assert_eq!(h.replica.pending(), 1);
    assert_eq!(write(rollback(&op)).await.unwrap(), expected(&op));
    assert_eq!(
        write(rollback(&op)).await.unwrap(),
        expected(&op),
        "the repeated rollback confirms again"
    );
    assert_eq!(h.replica.pending(), 0);
    assert_eq!(
        write(register(&op, "orders", &message)).await.unwrap(),
        expected(&op),
        "the register of a decided operation opens nothing"
    );
    assert_eq!(h.replica.pending(), 0);
    assert!(
        h.messages
            .message_info("orders", &message)
            .unwrap()
            .is_none()
    );
}

/// UC: UC-CNS-023
#[tokio::test]
async fn only_the_pendings_past_the_ttl_expire_and_the_newer_ones_stay() {
    let h = harness().await;
    let old_message = id::new_at(1_791_288_000_020);
    let old_op = id::new_at(1_791_288_000_021);
    let new_message = id::new_at(1_791_288_000_022);
    let new_op = id::new_at(1_791_288_000_023);

    h.replica
        .write(
            "orders",
            &old_message,
            register(&old_op, "orders", &old_message),
        )
        .await
        .unwrap();
    h.clock.advance(Duration::from_secs(40));
    h.replica
        .write(
            "orders",
            &new_message,
            register(&new_op, "orders", &new_message),
        )
        .await
        .unwrap();
    assert_eq!(h.replica.pending(), 2);

    // The pending TTL of the harness is 60 s: the first is 70 s old, the second 30 s.
    h.clock.advance(Duration::from_secs(30));
    assert_eq!(h.replica.pending(), 1, "only the old one expired");
    let late = h
        .replica
        .write("orders", &old_message, commit(&old_op))
        .await
        .unwrap_err();
    assert_eq!(late.code, ErrorCode::ClusterOperationUnknown);
    assert_eq!(
        h.replica
            .write("orders", &new_message, commit(&new_op))
            .await
            .unwrap(),
        expected(&new_op)
    );
    assert_eq!(h.replica.pending(), 0);

    // The slot of the expired message is free again.
    h.replica
        .write(
            "orders",
            &old_message,
            register("another-op", "orders", &old_message),
        )
        .await
        .unwrap();
    assert_eq!(h.replica.pending(), 1);
}

/// UC: UC-ESC-026
#[test]
fn the_memory_of_decided_operations_forgets_the_oldest_first_and_stays_bounded() {
    let mut decided = Decided::default();
    decided.remember("first", Finished::RolledBack);
    for n in 0..FINISHED_MEMORY {
        decided.remember(&format!("op-{n}"), Finished::Committed);
    }
    assert_eq!(decided.get("first"), None, "the oldest left to make room");
    assert_eq!(decided.get("op-0"), Some(Finished::Committed));
    assert_eq!(
        decided.get(&format!("op-{}", FINISHED_MEMORY - 1)),
        Some(Finished::Committed)
    );
    assert_eq!(decided.outcomes.len(), FINISHED_MEMORY);

    // Deciding again replaces the outcome and counts as the newest.
    decided.remember("op-0", Finished::RolledBack);
    assert_eq!(decided.get("op-0"), Some(Finished::RolledBack));
    decided.remember("extra", Finished::Committed);
    assert_eq!(
        decided.get("op-0"),
        Some(Finished::RolledBack),
        "refreshed, it stays"
    );
    assert_eq!(decided.get("op-1"), None, "the next oldest left");
}

/// UC: UC-INV-010
#[tokio::test]
async fn a_register_holds_the_message_while_its_check_runs() {
    let h = harness().await;
    let message = id::new_at(1_791_288_000_000);
    let (release, gate) = tokio::sync::oneshot::channel::<()>();

    // The check of the first register is slow (the engine is busy): in this window another operation tries to
    // register and commit, and must not get through (PRB-077).
    let first = {
        let replica = h.replica.clone();
        let message = message.clone();
        tokio::spawn(async move {
            replica
                .register("op-ack", "orders", &message, Action::Ack, async {
                    let _ = gate.await;
                    Ok(())
                })
                .await
        })
    };
    while h.replica.pending() == 0 {
        tokio::task::yield_now().await;
    }

    let other = h
        .replica
        .register("op-move", "orders", &message, Action::Ack, async { Ok(()) })
        .await
        .unwrap_err();
    assert_eq!(other.code, ErrorCode::ClusterConflict);

    release.send(()).unwrap();
    assert_eq!(first.await.unwrap().unwrap(), expected("op-ack"));
    assert_eq!(h.replica.pending(), 1, "the first register stays pending");
}

/// UC: UC-INV-010
#[tokio::test]
async fn a_register_whose_check_fails_releases_the_message() {
    let h = harness().await;
    let message = id::new_at(1_791_288_000_000);

    let refused = h
        .replica
        .register("op-1", "orders", &message, Action::Ack, async {
            Err(TabaError::new(ErrorCode::MessageNotFound, "gone"))
        })
        .await
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::MessageNotFound);
    assert_eq!(h.replica.pending(), 0, "a refused register leaves nothing");

    // A register whose caller gave up (the future dropped in the middle of the check) leaves nothing either.
    let (reached, checking) = tokio::sync::oneshot::channel();
    tokio::select! {
        _ = h.replica.register("op-2", "orders", &message, Action::Ack, async move {
            reached.send(()).unwrap();
            std::future::pending().await
        }) => panic!("the check never ends"),
        signal = checking => signal.expect("the register reached its check"),
    }
    assert_eq!(h.replica.pending(), 0);

    h.replica
        .register("op-3", "orders", &message, Action::Ack, async { Ok(()) })
        .await
        .unwrap();
}

/// UC: UC-MSG-024
#[tokio::test]
async fn the_hold_of_the_node_alone_excludes_a_pending_operation_on_the_same_message() {
    let h = harness().await;
    let message = id::new_at(1_791_288_000_000);
    let op = id::new_at(1_791_288_000_001);

    // A message held by the node alone: another operation's register is a conflict until the hold goes.
    let held = h.replica.hold("orders", &message).unwrap();
    let refused = h
        .replica
        .write("orders", &message, register(&op, "orders", &message))
        .await
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::ClusterConflict);
    assert!(
        h.replica.hold("orders", &message).is_err(),
        "one hold at a time"
    );
    assert!(
        h.replica.hold("orders", "another").is_ok(),
        "another message is free"
    );
    drop(held);
    assert_eq!(
        h.replica
            .write("orders", &message, register(&op, "orders", &message))
            .await
            .unwrap(),
        expected(&op)
    );

    // And a pending operation refuses the hold until its commit.
    assert_eq!(
        h.replica.hold("orders", &message).err().map(|e| e.code),
        Some(ErrorCode::ClusterConflict)
    );
    h.replica
        .write("orders", &message, commit(&op))
        .await
        .unwrap();
    assert!(h.replica.hold("orders", &message).is_ok());
}
