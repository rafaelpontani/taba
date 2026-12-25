//! A `stream` topic in the simulated cluster (doc 53, level **C**): the partitions live on the ring, a publication on
//! any node goes to the partition's primary, the replicas copy the log by fetch, and the quorum decides what is
//! confirmed.

mod common;

use std::sync::Arc;

use common::TestNode;
use common::cluster::{TestCluster, eventually, eventually_some, wait_joined};
use serde_json::{Value, json};
use taba_node::engine::log::{Reset, Streams};

async fn create_stream(node: &TestNode, name: &str, partitions: u32) -> reqwest::Response {
    node.client
        .post(node.client_url("/topics"))
        .json(&json!({ "name": name, "type": "stream", "partitions": partitions }))
        .send()
        .await
        .unwrap()
}

/// No test here is about a commit that runs out of time, and a machine that stops for half a second must not make one:
/// a publication is never repeated, since the reads count the records.
const COMMIT: (&str, &str) = ("TABA_WRITE_COMMIT_TIMEOUT", "5s");

async fn start() -> TestCluster {
    TestCluster::start_with(3, &[COMMIT]).await
}

async fn publish(node: &TestNode, topic: &str, query: &str, body: &str) -> Value {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages{query}")))
        .header("content-type", "application/json")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201, "{:?}", response.text().await);
    response.json().await.unwrap()
}

async fn read(node: &TestNode, topic: &str, query: &str) -> Vec<Value> {
    let response = node
        .client_get(&format!("/topics/{topic}/messages{query}"))
        .await;
    assert_eq!(response.status(), 200);
    let page: Value = response.json().await.unwrap();
    page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["body"].clone())
        .collect()
}

fn streams(cluster: &TestCluster, number: usize) -> Arc<Streams> {
    cluster.node(number).node.streams().clone()
}

async fn topic_id(cluster: &TestCluster, name: &str) -> String {
    let topic: Value = cluster
        .node(1)
        .client_get(&format!("/topics/{name}"))
        .await
        .json()
        .await
        .unwrap();
    topic["id"].as_str().unwrap().to_owned()
}

/// The end of the partition's log on the node, if the node holds it.
fn end_on(cluster: &TestCluster, number: usize, topic_id: &str, partition: u32) -> Option<u64> {
    streams(cluster, number)
        .local(topic_id, partition)
        .map(|p| p.log.end_offset())
}

fn number_of(cluster: &TestCluster, node_id: &str) -> usize {
    (1..=cluster.nodes.len())
        .find(|n| cluster.node_id(*n) == node_id)
        .unwrap()
}

/// UC: UC-LOG-028
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_publication_on_any_node_reaches_the_primary_and_every_replica() {
    let cluster = start().await;
    let response = create_stream(cluster.node(1), "events", 3).await;
    assert_eq!(response.status(), 201);
    let id = topic_id(&cluster, "events").await;

    // From every node, to every partition: the node that receives is not always the primary.
    for number in 1..=3 {
        for partition in 0..3 {
            publish(
                cluster.node(number),
                "events",
                &format!("?partition={partition}"),
                &format!("{{\"from\":{number}}}"),
            )
            .await;
        }
    }
    for partition in 0..3 {
        // Any node reads the partition (on its primary).
        for number in 1..=3 {
            let bodies = read(
                cluster.node(number),
                "events",
                &format!("?partition={partition}&offset=0"),
            )
            .await;
            assert_eq!(
                bodies,
                vec![json!({"from":1}), json!({"from":2}), json!({"from":3})]
            );
        }
        // Every owner ends with the whole log.
        let owners = streams(&cluster, 1).owners(&id, partition);
        assert_eq!(owners.len(), 3);
        for owner in owners {
            let number = number_of(&cluster, &owner);
            let cluster = &cluster;
            let id = id.clone();
            eventually("the replica copied the partition", move || {
                end_on(cluster, number, &id, partition) == Some(3)
            })
            .await;
        }
    }
    cluster.shutdown().await;
}

/// UC: UC-LOG-029
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_quorum_publication_answers_only_when_the_quorum_has_the_record() {
    let cluster = start().await;
    assert_eq!(
        create_stream(cluster.node(1), "events", 1).await.status(),
        201
    );
    let id = topic_id(&cluster, "events").await;

    for n in 0..5 {
        let published = publish(cluster.node(2), "events", "", &n.to_string()).await;
        let offset = published["offset"].as_u64().unwrap();
        // When the answer comes, `write.quorum` (2 of 3) owners already have it.
        let holding = (1..=3)
            .filter(|number| end_on(&cluster, *number, &id, 0).is_some_and(|end| end > offset))
            .count();
        assert!(holding >= 2, "only {holding} nodes had offset {offset}");
    }
    // The primary's confirmed end covers every answered record.
    let primary = number_of(&cluster, &streams(&cluster, 1).primary_of(&id, 0).unwrap());
    let partition = streams(&cluster, primary).local(&id, 0).unwrap();
    assert_eq!(partition.committed(), 5);
    cluster.shutdown().await;
}

/// UC: UC-LOG-030
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stream_waits_until_every_node_runs_the_version_that_knows_it() {
    let mut cluster = TestCluster::empty();
    for version in ["0.0.1", "0.0.1", "0.0.2"] {
        let number = cluster.nodes.len() + 1;
        let builder = cluster
            .builder(number, number == 1)
            .program_version(version);
        cluster
            .spawn_node(builder)
            .await
            .expect("the node should start");
        wait_joined(cluster.nodes.last().expect("just added")).await;
        cluster.publish_backends(cluster.nodes.len());
    }
    let response = create_stream(cluster.node(3), "events", 1).await;
    assert_eq!(response.headers()["retry-after"], "5");
    assert_eq!(common::error_code(response, 409).await, "cluster.conflict");
    // A queue is not held back.
    let response = cluster
        .node(3)
        .client
        .post(cluster.node(3).client_url("/topics"))
        .json(&json!({ "name": "orders", "type": "queue" }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    cluster.shutdown().await;
}

/// UC: UC-LOG-031
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_consumer_group_on_any_node_shares_the_partitions() {
    let cluster = start().await;
    assert_eq!(
        create_stream(cluster.node(1), "events", 4).await.status(),
        201
    );
    for partition in 0..4 {
        publish(
            cluster.node(1),
            "events",
            &format!("?partition={partition}"),
            &partition.to_string(),
        )
        .await;
    }
    let group_read = |number: usize, member: &'static str| {
        let node = cluster.node(number);
        async move {
            let response = node
                .client_get(&format!(
                    "/topics/events/messages?consumerGroup=g&consumerId={member}&autoOffsetReset=earliest&maxMessages=10"
                ))
                .await;
            assert_eq!(response.status(), 200);
            let page: Value = response.json().await.unwrap();
            page
        }
    };
    // Two members through two nodes: the members are counted on partition 0's primary, wherever they ask.
    group_read(2, "a").await;
    let b = group_read(3, "b").await;
    let a = group_read(2, "a").await;
    let mut shares: Vec<u64> = a["partitions"]
        .as_array()
        .unwrap()
        .iter()
        .chain(b["partitions"].as_array().unwrap())
        .map(|p| p.as_u64().unwrap())
        .collect();
    shares.sort_unstable();
    assert_eq!(shares, vec![0, 1, 2, 3]);
    assert_eq!(a["partitions"].as_array().unwrap().len(), 2);
    cluster.shutdown().await;
}

async fn fill(node: &TestNode, partitions: u32, per_partition: u32) {
    for partition in 0..partitions {
        for n in 0..per_partition {
            publish(
                node,
                "events",
                &format!("?partition={partition}"),
                &format!("{{\"p\":{partition},\"n\":{n}}}"),
            )
            .await;
        }
    }
}

/// Every node reads every partition whole: what the quorum confirmed survives the change.
async fn every_node_reads_everything(
    cluster: &TestCluster,
    numbers: &[usize],
    partitions: u32,
    per_partition: u32,
) {
    for &number in numbers {
        for partition in 0..partitions {
            let expected: Vec<Value> = (0..per_partition)
                .map(|n| json!({"p": partition, "n": n}))
                .collect();
            let node = cluster.node(number);
            common::cluster::eventually_async("the partition reads whole", || {
                let expected = expected.clone();
                async move {
                    let response = node
                        .client_get(&format!(
                            "/topics/events/messages?partition={partition}&offset=0&maxMessages=100"
                        ))
                        .await;
                    if response.status() != 200 {
                        return false;
                    }
                    let page: Value = response.json().await.unwrap();
                    let bodies: Vec<Value> = page["messages"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|m| m["body"].clone())
                        .collect();
                    bodies == expected
                }
            })
            .await;
        }
    }
}

/// UC: UC-LOG-032
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_node_that_joins_copies_a_partition_before_leading_it() {
    let mut cluster = start().await;
    // With 32 partitions the new node leads some of them except about once in 10 000 rings.
    assert_eq!(
        create_stream(cluster.node(1), "events", 32).await.status(),
        201
    );
    let id = topic_id(&cluster, "events").await;
    fill(cluster.node(1), 32, 2).await;

    cluster.add_node(false).await;
    wait_joined(cluster.node(4)).await;
    let me = cluster.node_id(4);
    let led: Vec<u32> = (0..32)
        .filter(|p| streams(&cluster, 1).primary_of(&id, *p).as_deref() == Some(me.as_str()))
        .collect();
    assert!(!led.is_empty(), "the new node leads some partition");
    every_node_reads_everything(&cluster, &[1, 2, 3, 4], 32, 2).await;
    // The new primary writes after what it copied.
    let partition = led[0];
    let published = publish(
        cluster.node(2),
        "events",
        &format!("?partition={partition}"),
        "{\"late\":true}",
    )
    .await;
    assert_eq!(published["offset"], 2);
    cluster.shutdown().await;
}

/// UC: UC-LOG-033
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_drained_primary_hands_its_partitions_to_the_replicas() {
    let cluster = start().await;
    assert_eq!(
        create_stream(cluster.node(1), "events", 3).await.status(),
        201
    );
    fill(cluster.node(1), 3, 4).await;

    let response = cluster
        .node(3)
        .client
        .post(cluster.node(3).operations_url("/node/drain"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 202);
    let gone = cluster.node_id(3);
    eventually("node 3 left the table", || {
        cluster
            .table(1)
            .is_some_and(|t| t.members.iter().all(|m| m.node_id != gone))
    })
    .await;
    every_node_reads_everything(&cluster, &[1, 2], 3, 4).await;
    cluster.shutdown().await;
}

/// UC: UC-LOG-034
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn when_a_primary_is_excluded_a_replica_takes_over_with_every_confirmed_record() {
    let cluster = start().await;
    common::cluster::settled(&cluster).await;
    assert_eq!(
        create_stream(cluster.node(1), "events", 3).await.status(),
        201
    );
    fill(cluster.node(1), 3, 4).await;

    cluster.network.isolate(&common::cluster::host_of(3));
    let gone = cluster.node_id(3);
    eventually("node 3 was excluded", || {
        [1, 2].iter().all(|n| {
            cluster
                .table(*n)
                .is_some_and(|t| t.members.iter().all(|m| m.node_id != gone))
        })
    })
    .await;
    every_node_reads_everything(&cluster, &[1, 2], 3, 4).await;
    // Writing goes on with the two that are left.
    publish(
        cluster.node(1),
        "events",
        "?partition=0",
        "{\"after\":true}",
    )
    .await;
    cluster.shutdown().await;
}

/// The committed offset of a group on the node's copy of partition 0.
fn group_offset_on(cluster: &TestCluster, number: usize, id: &str, group: &str) -> Option<u64> {
    streams(cluster, number)
        .local(id, 0)
        .and_then(|p| p.group_offset(group))
}

/// UC: UC-LOG-050
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_groups_offset_is_answered_with_the_quorum_and_survives_its_primary_in_both_directions() {
    // The node that is cut off has nobody to hand its offsets to when it stops.
    let cluster = TestCluster::start_with(3, &[COMMIT, ("TABA_DRAIN_TIMEOUT", "1s")]).await;
    common::cluster::settled(&cluster).await;
    assert_eq!(
        create_stream(cluster.node(1), "events", 1).await.status(),
        201
    );
    let id = topic_id(&cluster, "events").await;
    for n in 0..5 {
        publish(cluster.node(1), "events", "", &n.to_string()).await;
    }
    // Forward, back and forward again: at each answer, `write.quorum` (2 of 3) nodes have the offset.
    for offset in [5, 1, 3, 2] {
        let moved = streams(&cluster, 1)
            .group_reset("events", &id, 0, "billing", Reset::Offset(offset))
            .await
            .unwrap();
        assert_eq!(moved, offset);
        let holding = (1..=3)
            .filter(|n| group_offset_on(&cluster, *n, &id, "billing") == Some(offset))
            .count();
        assert!(holding >= 2, "only {holding} nodes had offset {offset}");
    }
    // The primary goes: whoever takes over goes on from the last offset, also when it went back.
    let gone = streams(&cluster, 1).primary_of(&id, 0).unwrap();
    let number = number_of(&cluster, &gone);
    cluster.network.isolate(&common::cluster::host_of(number));
    let rest: Vec<usize> = (1..=3).filter(|n| *n != number).collect();
    eventually("the primary was excluded", || {
        rest.iter().all(|n| {
            cluster
                .table(*n)
                .is_some_and(|t| t.members.iter().all(|m| m.node_id != gone))
        })
    })
    .await;
    let one = streams(&cluster, rest[0]);
    let info = common::cluster::eventually_some("the new primary answers", || async {
        one.partition_info("events", &id, 0).await.ok()
    })
    .await;
    assert_eq!(info.groups, vec![("billing".to_owned(), 2)]);
    cluster.shutdown().await;
}

/// UC: UC-LOG-037
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn delete_if_empty_keeps_a_stream_whose_records_the_quorum_has_not_confirmed() {
    let cluster = start().await;
    let node = cluster.node(1);
    assert_eq!(create_stream(node, "events", 1).await.status(), 201);
    // No replica tells the primary what it has: the record is in the primary's log and the confirmed end stays at 0, as
    // right after the primary restarts (KI-056).
    cluster.network.hold_kind("stream-fetch");
    publish(node, "events", "?partition=0&acks=leader", "{\"n\":1}").await;
    let partitions: Value = node
        .client_get("/topics/events/partitions")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(partitions["partitions"][0]["endOffset"], 0, "{partitions}");

    let response = node
        .client
        .delete(node.client_url("/topics/events?ifEmpty=true"))
        .send()
        .await
        .unwrap();
    assert_eq!(common::error_code(response, 409).await, "topic.not-empty");

    cluster.network.release_kind("stream-fetch");
    let kept = eventually_some("the record is confirmed", || async {
        let kept = read(node, "events", "?partition=0&offset=0").await;
        (!kept.is_empty()).then_some(kept)
    })
    .await;
    assert_eq!(kept, vec![json!({"n":1})]);
    cluster.shutdown().await;
}
