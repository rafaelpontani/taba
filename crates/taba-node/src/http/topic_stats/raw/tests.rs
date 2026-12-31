use serde_json::{Map, Value};

use super::*;
use crate::core::time::format_ms;

fn queue(visible: u64, invisible: u64, oldest_ms: Option<u64>) -> RawQueue {
    RawQueue {
        visible,
        invisible,
        oldest_ms,
        published: 10,
        ..RawQueue::default()
    }
}

fn node(node_id: &str, queue: RawQueue) -> NodeStats {
    NodeStats {
        node_id: node_id.into(),
        memory_total_bytes: 100,
        topics: vec![RawTopic {
            name: "orders".into(),
            kind: RawKind::Queue(Box::new(queue)),
        }],
    }
}

/// Each node says how many messages it is the **owner** of, so the cluster's view is the sum: the
/// replicas are not in the numbers, and the replication factor does not multiply them.
///
/// UC: UC-OPS-023
#[test]
fn the_cluster_view_adds_what_each_primary_counts_and_takes_the_oldest_date() {
    let a = queue(3, 1, Some(2_000));
    let b = queue(4, 2, Some(1_000));
    let c = queue(0, 0, None);

    let mut joined = a.clone();
    joined.join(&b);
    joined.join(&c);
    assert_eq!((joined.visible, joined.invisible), (7, 3));
    assert_eq!(joined.snapshot().depth(), 10, "depth = visible + invisible");
    assert_eq!(
        joined.oldest_ms,
        Some(1_000),
        "the oldest date is the smallest; a node without messages does not count"
    );
    assert_eq!(joined.published, 30, "the counters add up too");

    // The order the nodes answer in changes nothing.
    let mut reversed = c;
    reversed.join(&b);
    reversed.join(&a);
    assert_eq!(
        (reversed.visible, reversed.invisible, reversed.oldest_ms),
        (joined.visible, joined.invisible, joined.oldest_ms)
    );

    // The same through what the node that answers does with the answers of every member.
    let source = super::super::Source::of(
        vec![
            node("n1", a.clone()),
            node("n2", b.clone()),
            node("n3", queue(0, 0, None)),
        ],
        Vec::new(),
    );
    let seen = &source.queues["orders"];
    assert_eq!(
        (seen.visible, seen.invisible, seen.oldest_ms),
        (7, 3, Some(1_000))
    );
    assert_eq!(source.memory_total, 300);
    assert!(!source.partial());

    // `oldestAge = now - oldestMessageAt`, in seconds.
    let mut out = Map::new();
    super::super::oldest_fields(&mut out, joined.oldest_ms, 11_000);
    assert_eq!(out["oldestMessageAt"], Value::from(format_ms(1_000)));
    assert_eq!(out["oldestAge"], Value::from(10.0));
    let mut empty = Map::new();
    super::super::oldest_fields(&mut empty, None, 11_000);
    assert!(empty.is_empty(), "no message, no oldest date and no age");
}

fn buckets(values: &[(f64, u64)]) -> Vec<u64> {
    let mut h = Histogram::new(LATENCY_BOUNDS);
    for (value, times) in values {
        for _ in 0..*times {
            h.record(*value);
        }
    }
    h.buckets().to_vec()
}

/// The percentiles of the cluster come from the sum of the nodes' histograms, not from the largest node's: a
/// slow node with few messages no longer sets the p50 of the whole topic. A node of an older version, which sends
/// only its percentiles, makes the join go back to the maximum.
///
/// UC: UC-OPS-059
#[test]
fn the_cluster_percentiles_come_from_the_sum_of_the_nodes_histograms() {
    // Node a: 98 fast publications (1 ms). Node b: 2 slow ones (1 s).
    let mut a = queue(0, 0, None);
    a.publish_buckets = Some(buckets(&[(0.001, 98)]));
    a.publish_latency = RawPercentiles {
        p50: Some(0.001),
        p95: Some(0.001),
        p99: Some(0.001),
    };
    let mut b = queue(0, 0, None);
    b.publish_buckets = Some(buckets(&[(1.0, 2)]));
    b.publish_latency = RawPercentiles {
        p50: Some(1.0),
        p95: Some(1.0),
        p99: Some(1.0),
    };

    let mut joined = a.clone();
    joined.join(&b);
    let p = joined.snapshot().publish_latency;
    assert_eq!(p.p50, Some(0.001), "half of the 100 took 1 ms");
    assert_eq!(p.p95, Some(0.001), "95 of the 100 took 1 ms");
    assert_eq!(p.p99, Some(1.0), "the 99th is one of the slow ones");
    assert_eq!(
        joined.snapshot().consume_latency.p50,
        None,
        "no consumption, no percentile"
    );

    // What crosses the wire carries the buckets, and an answer without them still reads.
    let wire = serde_json::to_value(&joined).unwrap();
    assert!(wire.get("publishBuckets").is_some(), "{wire}");
    let mut old = wire.clone();
    old.as_object_mut().unwrap().remove("publishBuckets");
    old.as_object_mut().unwrap().remove("consumeBuckets");
    let old: RawQueue = serde_json::from_value(old).unwrap();
    assert!(old.publish_buckets.is_none());

    // An older node in the cluster: the join falls back to the maximum of the percentiles.
    let mut mixed = a.clone();
    let mut older = b.clone();
    older.publish_buckets = None;
    mixed.join(&older);
    assert!(mixed.publish_buckets.is_none());
    assert_eq!(mixed.snapshot().publish_latency.p50, Some(1.0));
}

/// UC: UC-OPS-063
#[test]
fn the_empty_receives_and_the_waiting_consumers_add_up_and_an_older_node_has_none() {
    let seen = |empty: u64, rate: f64, waiting: u64| RawQueue {
        empty_receives: empty,
        empty_receive_rate: rate,
        waiting_consumers: waiting,
        ..RawQueue::default()
    };
    let mut joined = seen(3, 0.5, 2);
    joined.join(&seen(4, 0.25, 1));

    // What a node of an older version sends has none of the three fields.
    let mut old = serde_json::to_value(seen(9, 9.0, 9)).unwrap();
    for field in ["emptyReceives", "emptyReceiveRate", "waitingConsumers"] {
        assert!(old.as_object_mut().unwrap().remove(field).is_some());
    }
    joined.join(&serde_json::from_value(old).unwrap());

    let snapshot = joined.snapshot();
    assert_eq!(snapshot.counters.empty_receives, 7);
    assert_eq!(snapshot.empty_receive_rate, 0.75);
    assert_eq!(snapshot.waiting_consumers, 3);
}
