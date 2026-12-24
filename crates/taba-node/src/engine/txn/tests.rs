use std::path::Path;
use std::time::{Duration, SystemTime};

use super::*;
use crate::core::clock::ManualClock;
use crate::engine::log::StreamRules;
use crate::engine::log::coordinated::Protocol;

fn node(dir: &Path) -> (Arc<Streams>, Arc<Transactions>) {
    let clock = Arc::new(ManualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    ));
    let rules = crate::config::Config::parse(
        None,
        &crate::config::MapEnv::new([("TABA_REPLICATION_FACTOR", "1")]),
    )
    .unwrap()
    .transactions;
    let streams = Streams::new(dir, "node-a".into(), StreamRules::default(), clock.clone());
    let transactions = Transactions::new(streams.clone(), clock, rules, None);
    (streams, transactions)
}

async fn enter(transactions: &Transactions, members: &[&str]) -> i32 {
    transactions
        .group_enter(
            "billing",
            members.join(","),
            members.iter().map(|m| (*m).to_owned()).collect(),
        )
        .await
        .unwrap()
}

/// UC: UC-TRX-001
#[tokio::test]
async fn the_state_is_what_the_log_says_after_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let (streams, transactions) = node(tmp.path());
        assert!(streams.probe_internal().await);
        transactions
            .log
            .entry("n:1")
            .await
            .unwrap()
            .put(Some(&"open"))
            .await
            .unwrap();
        let entry = transactions.log.entry("n:1").await.unwrap();
        entry.put(Some(&"committed")).await.unwrap();
        assert_eq!(entry.get::<String>().as_deref(), Some("committed"));
        drop(entry);
        let gone = transactions.log.entry("n:2").await.unwrap();
        gone.put(Some(&"open")).await.unwrap();
        gone.put::<String>(None).await.unwrap();
        assert_eq!(gone.get::<String>(), None);
        drop(gone);
        streams.close();
    }
    let (streams, transactions) = node(tmp.path());
    assert!(streams.probe_internal().await);
    let mut found: Vec<(String, String)> = Vec::new();
    for partition in 0..crate::engine::log::INTERNAL_PARTITIONS {
        found.extend(transactions.log.scan(partition, "n:", "").await.unwrap());
    }
    assert_eq!(found, vec![("n:1".to_owned(), "committed".to_owned())]);
    // The internal stream does not show up among the partitions the metrics list.
    assert!(streams.led_partitions().is_empty());
}

/// UC: UC-TRX-002
#[tokio::test]
async fn a_member_that_left_and_came_back_is_in_a_later_generation() {
    let tmp = tempfile::tempdir().unwrap();
    let (_streams, transactions) = node(tmp.path());
    let first = enter(&transactions, &["a", "b"]).await;
    assert_eq!(enter(&transactions, &["a", "b"]).await, first);
    let alone = enter(&transactions, &["a"]).await;
    let again = enter(&transactions, &["a", "b"]).await;
    assert!(first < alone && alone < again);
    let check =
        |member: &'static str, generation| transactions.group_check("billing", member, generation);
    assert_eq!(check("b", first).await.unwrap(), Standing::Illegal);
    assert_eq!(check("b", again).await.unwrap(), Standing::Current);
    assert_eq!(check("c", again).await.unwrap(), Standing::Unknown);
}

/// UC: UC-TRX-002
#[tokio::test]
async fn a_group_led_by_a_member_has_increasing_generations_too() {
    let tmp = tempfile::tempdir().unwrap();
    let (streams, _transactions) = node(tmp.path());
    assert!(streams.probe_internal().await);
    let join = async |member: &str| {
        let request = CoordinateRequest::Join {
            group: "app".into(),
            member: member.into(),
            protocol_type: "consumer".into(),
            protocols: vec![Protocol {
                name: "stream".into(),
                metadata: member.as_bytes().to_vec(),
            }],
            session_ms: 60_000,
        };
        match streams.coordinate(request).await.unwrap() {
            CoordinateReply::Joined { generation, .. } => generation,
            other => panic!("not joined: {other:?}"),
        }
    };
    let heartbeat = |generation| {
        streams.coordinate(CoordinateRequest::Heartbeat {
            group: "app".into(),
            member: "a".into(),
            generation,
        })
    };
    let alone = join("a").await;
    let both = join("b").await;
    assert_eq!(heartbeat(alone).await.unwrap(), CoordinateReply::Rebalance);
    assert_eq!(join("a").await, both);
    assert_eq!(heartbeat(both).await.unwrap(), CoordinateReply::Done);
    streams
        .coordinate(CoordinateRequest::Leave {
            group: "app".into(),
            member: "b".into(),
        })
        .await
        .unwrap();
    let again = join("a").await;
    assert!(alone < both && both < again, "{alone} {both} {again}");
    assert_eq!(heartbeat(alone).await.unwrap(), CoordinateReply::Rebalance);
}
