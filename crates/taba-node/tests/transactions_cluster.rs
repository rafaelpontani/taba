//! The coordinators of the transactions on three nodes (doc 55): the internal stream they keep their state in, on the
//! in-memory network.

mod common;

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::TestNode;
use common::cluster::{
    PortHold, TestCluster, eventually, eventually_async, eventually_collect, eventually_some,
    host_of, settled, wait_joined,
};
use common::events::events;
use reqwest::Method;
use serde_json::{Value, json};
use taba_node::cluster::transport::PeerAddr;
use taba_node::core::clock::Clock;
use taba_node::core::error::ErrorCode;
use taba_node::core::id;
use taba_node::engine::log::{Acks, INTERNAL_TOPIC, ProduceRequest};
use taba_node::engine::txn::log::partition_of;
use taba_node::engine::txn::open::{GroupMove, Producer, Step, Target};
use taba_node::storage::log::batch::{self, NewRecord};

/// The node of the test that leads the internal partition of the group's generation.
fn coordinator_of(cluster: &TestCluster, asked: usize, group: &str) -> usize {
    leader_of(
        cluster,
        asked,
        taba_node::engine::txn::group_partition(group),
    )
}

fn leader_of(cluster: &TestCluster, asked: usize, partition: u32) -> usize {
    let id = cluster
        .node(asked)
        .node
        .streams()
        .primary_of(INTERNAL_TOPIC, partition)
        .expect("the partition has a primary");
    (1..=cluster.nodes.len())
        .find(|n| cluster.node_id(*n) == id)
        .expect("a node of the cluster")
}

fn members(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// UC: UC-TRX-003
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_generations_go_on_from_where_they_were_when_their_coordinator_is_lost() {
    let cluster = TestCluster::start_with(3, &[("TABA_DRAIN_TIMEOUT", "1s")]).await;
    settled(&cluster).await;
    let number = coordinator_of(&cluster, 1, "billing");
    let rest: Vec<usize> = (1..=3).filter(|n| *n != number).collect();
    let on = |n: usize| cluster.node(n).node.transactions().clone();
    let first = eventually_some("the coordinator answers", || async {
        on(rest[0])
            .group_enter("billing", "a,b".into(), members(&["a", "b"]))
            .await
            .ok()
    })
    .await;
    let second = on(rest[1])
        .group_enter("billing", "a".into(), members(&["a"]))
        .await
        .unwrap();
    assert_eq!(second, first + 1);

    let gone = cluster.node_id(number);
    cluster.network.isolate(&host_of(number));
    eventually("the coordinator was excluded", || {
        rest.iter().all(|n| {
            cluster
                .table(*n)
                .is_some_and(|t| t.members.iter().all(|m| m.node_id != gone))
        })
    })
    .await;
    // The members of before `a` was alone are a new generation, not the first one again.
    let third = eventually_some("the new coordinator answers", || async {
        on(rest[0])
            .group_enter("billing", "a,b".into(), members(&["a", "b"]))
            .await
            .ok()
    })
    .await;
    assert_eq!(third, second + 1);
    // The one that was cut off can no longer give a generation: no quorum follows it.
    let lost = on(number)
        .group_enter("billing", "z".into(), members(&["z"]))
        .await;
    assert!(lost.is_err(), "{lost:?}");
    cluster.shutdown().await;
}

async fn call(node: &TestNode, method: Method, path: &str, body: &Value) -> (u16, Value) {
    let response = node
        .client
        .request(method, node.client_url(path))
        .json(body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn consume(node: &TestNode, topic: &str) -> Vec<Value> {
    let path = format!("/topics/{topic}/messages?maxMessages=10&visibilityTimeout=600");
    let (status, body) = call(node, Method::GET, &path, &Value::Null).await;
    if status == 200 {
        body["messages"].as_array().unwrap().clone()
    } else {
        Vec::new()
    }
}

/// An id whose coordinator is not node 1, the one the tests call; and its coordinator.
fn id_elsewhere(cluster: &TestCluster) -> (String, usize) {
    loop {
        let id = id::new_at(cluster.clock.now_millis());
        let number = leader_of(cluster, 1, partition_of(&format!("n:{id}")));
        if number != 1 {
            return (id, number);
        }
    }
}

/// Receives one message of `orders` on node 1 and writes the transaction that turns it into an invoice, a step (FIFO)
/// and a record.
async fn prepared(cluster: &TestCluster) -> (String, usize, Value) {
    let node = cluster.node(1);
    for body in [
        json!({ "name": "orders", "type": "queue" }),
        json!({ "name": "invoices", "type": "queue" }),
        json!({ "name": "steps", "type": "queue", "fifo": true }),
        json!({ "name": "log", "type": "stream", "partitions": 1 }),
    ] {
        let (status, answer) = call(node, Method::POST, "/topics", &body).await;
        assert_eq!(status, 201, "{answer}");
    }
    let (status, _) = call(node, Method::POST, "/topics/orders/messages", &json!(1)).await;
    assert_eq!(status, 201);
    let order = eventually_collect("the order", 1, || consume(node, "orders"))
        .await
        .remove(0);
    // Turns the coordinators on, so that the partitions have a primary.
    eventually_async("the transactions are on", || async {
        let path = "/transactions/018f0000-0000-7000-8000-000000000000";
        call(node, Method::GET, path, &Value::Null).await.0 == 404
    })
    .await;
    let (id, coordinator) = id_elsewhere(cluster);
    let request = json!({
        "id": id,
        "settle": [{
            "topic": "orders", "id": order["id"], "receiptToken": order["receiptToken"],
        }],
        "publish": [
            { "topic": "invoices", "body": "invoice" },
            { "topic": "steps", "groupId": "g", "body": "step" },
            { "topic": "log", "body": "record" },
        ],
    });
    (id, coordinator, request)
}

/// The same `id` until it says what happened, as a client does.
async fn settled_transaction(node: &TestNode, request: &Value) -> Value {
    eventually_some("the transaction ends", || async {
        let (status, body) = call(node, Method::POST, "/transactions", request).await;
        assert!(
            matches!(status, 200 | 202 | 409 | 503 | 504 | 502),
            "{status} {body}"
        );
        (status == 200 || body["code"] == "transaction.aborted").then_some(body)
    })
    .await
}

/// Everything of the transaction is there once, and the order is gone.
async fn applied_once(cluster: &TestCluster, node: &TestNode) {
    for topic in ["invoices", "steps"] {
        let got = eventually_collect(topic, 1, || consume(node, topic)).await;
        assert_eq!(got.len(), 1, "{topic}");
    }
    let end = eventually_some("the end of the stream", || async {
        let (status, body) = call(node, Method::GET, "/topics/log/partitions", &Value::Null).await;
        (status == 200).then(|| body["partitions"][0]["endOffset"].clone())
    })
    .await;
    assert_eq!(end, 1, "one record");
    cluster.clock.advance(Duration::from_secs(700));
    // A `GET` on the queue looks for the messages that are due: the order is not one of them.
    assert!(consume(node, "orders").await.is_empty());
}

async fn exclude(cluster: &TestCluster, number: usize) {
    let gone = cluster.node_id(number);
    cluster.network.isolate(&host_of(number));
    eventually("the coordinator was excluded", || {
        (1..=3).filter(|n| *n != number).all(|n| {
            cluster
                .table(n)
                .is_some_and(|t| t.members.iter().all(|m| m.node_id != gone))
        })
    })
    .await;
}

/// UC: UC-TRX-011, UC-TRX-025, UC-TRX-026
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_transaction_is_the_same_from_every_node() {
    let cluster = TestCluster::start_with(3, &[("TABA_DRAIN_TIMEOUT", "1s")]).await;
    settled(&cluster).await;
    let (id, _, request) = prepared(&cluster).await;
    let answer = settled_transaction(cluster.node(1), &request).await;
    assert_eq!(answer["status"], "committed", "{answer}");
    // The `GET` is the answer of the `POST` and what the transaction asked for, whichever node is asked.
    let mut detail = answer.clone();
    detail["settle"] = json!([{
        "topic": "orders", "id": request["settle"][0]["id"], "action": "ack",
    }]);
    detail["offsets"] = json!([]);
    for n in 1..=3 {
        assert_eq!(settled_transaction(cluster.node(n), &request).await, answer);
        let path = format!("/transactions/{id}");
        let (status, asked) = call(cluster.node(n), Method::GET, &path, &Value::Null).await;
        assert_eq!((status, asked), (200, detail.clone()));
    }
    // Every node lists the transactions of every coordinator.
    for n in 1..=3 {
        let (status, list) =
            call(cluster.node(n), Method::GET, "/transactions", &Value::Null).await;
        assert_eq!(status, 200, "{list}");
        assert_eq!(list["items"][0]["id"], id.as_str());
        assert_eq!(list["items"][0]["status"], "committed");
    }
    applied_once(&cluster, cluster.node(2)).await;
    cluster.shutdown().await;
}

/// UC: UC-TRX-012, UC-TRX-025
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_decided_transaction_is_applied_by_the_next_coordinator() {
    let cluster = TestCluster::start_with(3, &[("TABA_DRAIN_TIMEOUT", "1s")]).await;
    settled(&cluster).await;
    let (id, coordinator, request) = prepared(&cluster).await;
    // Nothing the decision writes gets anywhere: the coordinator is lost with all of it left to do.
    cluster.network.hold_kind("write-register");
    let mark = events().cursor();
    let (status, answer) = call(cluster.node(1), Method::POST, "/transactions", &request).await;
    assert_eq!(status, 202, "{answer}");
    assert_eq!(answer["status"], "committing");
    let (_, list) = call(cluster.node(1), Method::GET, "/transactions", &Value::Null).await;
    assert_eq!(list["items"][0]["id"], id.as_str());
    assert_eq!(list["items"][0]["status"], "committing");
    exclude(&cluster, coordinator).await;
    cluster.network.release_kind("write-register");
    let rest: Vec<String> = (1..=3)
        .filter(|n| *n != coordinator)
        .map(|n| cluster.node_id(n))
        .collect();
    events()
        .wait_after_where(
            mark,
            "taba.transaction.applied",
            &[("transaction", &id)],
            |e| rest.iter().any(|node| node == e.field("node")),
        )
        .await;
    let ended = settled_transaction(cluster.node(1), &request).await;
    assert_eq!(ended["status"], "committed", "{ended}");
    assert_eq!(ended["results"][0]["id"], answer["results"][0]["id"]);
    applied_once(&cluster, cluster.node(1)).await;
    cluster.shutdown().await;
}

/// UC: UC-TRX-013
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_transaction_whose_coordinator_was_lost_before_deciding_can_be_sent_again() {
    let cluster = TestCluster::start_with(3, &[("TABA_DRAIN_TIMEOUT", "1s")]).await;
    settled(&cluster).await;
    let (_, coordinator, request) = prepared(&cluster).await;
    // The messages are being held when the coordinator is lost.
    cluster.network.hold_kind("visibility-commit");
    let seen = cluster.network.count("visibility-commit");
    let node = cluster.node(1);
    let (client, url) = (node.client.clone(), node.client_url("/transactions"));
    let body = request.clone();
    let first = tokio::spawn(async move { client.post(url).json(&body).send().await });
    eventually("the hold is under way", || {
        cluster.network.count("visibility-commit") > seen
    })
    .await;
    exclude(&cluster, coordinator).await;
    cluster.network.release_kind("visibility-commit");
    let _ = first.await;
    let ended = settled_transaction(node, &request).await;
    assert_eq!(ended["status"], "committed", "{ended}");
    applied_once(&cluster, node).await;
    cluster.shutdown().await;
}

/// UC: UC-TRX-014
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_process_that_restarts_with_its_disk_joins_while_the_transactions_are_in_use() {
    let mut cluster = TestCluster::start_with(3, &[("TABA_DRAIN_ON_STOP", "false")]).await;
    settled(&cluster).await;
    let (_, _, request) = prepared(&cluster).await;
    let answer = settled_transaction(cluster.node(1), &request).await;
    assert_eq!(answer["status"], "committed", "{answer}");

    let port = cluster.node(3).node.cluster_addr().port();
    let TestNode { node, dir, .. } = cluster.nodes.pop().unwrap();
    node.shutdown().await;
    cluster.network.unregister(&PeerAddr::new(host_of(3), port));
    let hold = PortHold::new(port);
    let storage = dir.path().join("taba").display().to_string();
    hold.release();
    let number = cluster
        .respawn_node(3, |builder| {
            builder
                .env("TABA_CLUSTER_PORT", &port.to_string())
                .env("TABA_STORAGE_DIR", &storage)
        })
        .await
        .expect("the process restarts");
    wait_joined(cluster.node(number)).await;
    assert_eq!(
        settled_transaction(cluster.node(number), &request).await,
        answer
    );
    applied_once(&cluster, cluster.node(number)).await;
    cluster.shutdown().await;
    drop(dir);
}

/// A producer with a `transactional.id`, as the Kafka gateway is one, on whichever node.
struct KafkaProducer<'a> {
    cluster: &'a TestCluster,
    topic_id: String,
    producer: Producer,
}

const PARTITIONS: u32 = 12;

impl KafkaProducer<'_> {
    fn target(&self, partition: u32) -> Target {
        Target {
            topic: "events".into(),
            topic_id: self.topic_id.clone(),
            partition,
        }
    }

    /// The step, again while the answer says that it is not known or that somebody is on it, as a client does.
    async fn step(&self, on: usize, step: Step) {
        let transactions = self.cluster.node(on).node.transactions().clone();
        eventually_some("the step is done", || async {
            match transactions.step(self.producer.clone(), step.clone()).await {
                Ok(()) => Some(()),
                Err(e) => {
                    assert!(
                        e.status() >= 500 || e.code == ErrorCode::TransactionInProgress,
                        "{e:?}"
                    );
                    None
                }
            }
        })
        .await;
    }

    async fn write(&self, on: usize, sequence: i32, value: &str) {
        let streams = self.cluster.node(on).node.streams().clone();
        for partition in 0..PARTITIONS {
            let record = NewRecord {
                timestamp: 1,
                key: None,
                value: Some(value.as_bytes()),
                headers: Vec::new(),
            };
            let producer = batch::Producer {
                id: self.producer.producer_id,
                epoch: self.producer.epoch,
                base_sequence: sequence,
            };
            let mut batches = batch::encode(&[record], Some(producer));
            batch::make_transactional(&mut batches);
            let request = ProduceRequest {
                topic: "events".into(),
                topic_id: self.topic_id.clone(),
                partition,
                batches,
                acks: Acks::Quorum,
                require_key: false,
                transactional_id: Some(self.producer.transactional_id.clone()),
                find_from_ms: None,
            };
            eventually_some("the batch is written", || async {
                match streams.produce(request.clone()).await {
                    Ok(_) => Some(()),
                    Err(e) => {
                        assert!(e.status() >= 500, "{e:?}");
                        None
                    }
                }
            })
            .await;
        }
    }
}

/// What a native reader finds in each partition of `events`.
async fn everything(node: &TestNode, isolation: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for partition in 0..PARTITIONS {
        let path = format!(
            "/topics/events/messages?partition={partition}&from=earliest&maxMessages=100&isolation={isolation}"
        );
        out.push(
            eventually_some("the partition is read", || async {
                let (status, body) = call(node, Method::GET, &path, &Value::Null).await;
                (status == 200).then(|| {
                    let messages = body["messages"].as_array().unwrap();
                    messages
                        .iter()
                        .map(|m| {
                            let body = STANDARD.decode(m["body"].as_str().unwrap()).unwrap();
                            String::from_utf8(body).unwrap()
                        })
                        .collect()
                })
            })
            .await,
        );
    }
    out
}

/// UC: UC-TRX-020, UC-TRX-023
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led() {
    let cluster = TestCluster::start_with(3, &[("TABA_DRAIN_TIMEOUT", "1s")]).await;
    settled(&cluster).await;
    let body = json!({ "name": "events", "type": "stream", "partitions": PARTITIONS });
    let (status, topic) = call(cluster.node(1), Method::POST, "/topics", &body).await;
    assert_eq!(status, 201, "{topic}");
    let topic_id = topic["id"].as_str().unwrap().to_owned();
    // A coordinator that is not node 1, the one the test talks to.
    let id = (0..)
        .map(|n| format!("tx-{n}"))
        .find(|id| leader_of(&cluster, 1, partition_of(&format!("k:{id}"))) != 1)
        .unwrap();
    let coordinator = leader_of(&cluster, 1, partition_of(&format!("k:{id}")));
    let start = cluster.node(1).node.transactions().clone();
    let (producer_id, epoch) = eventually_some("the producer starts", || async {
        start.start_producer(&id, 600_000, None).await.ok()
    })
    .await;
    let producer = KafkaProducer {
        cluster: &cluster,
        topic_id: topic_id.clone(),
        producer: Producer {
            transactional_id: id,
            producer_id,
            epoch,
        },
    };
    let targets: Vec<Target> = (0..PARTITIONS).map(|p| producer.target(p)).collect();
    let partitions = || Step::Partitions {
        targets: targets.clone(),
    };
    let group = || "app".to_owned();
    producer.step(1, partitions()).await;
    producer.write(1, 0, "before").await;
    producer.step(1, Step::Group { group: group() }).await;
    let moves = (0..PARTITIONS)
        .map(|p| GroupMove {
            group: group(),
            target: producer.target(p),
            offset: 1,
        })
        .collect();
    producer
        .step(
            1,
            Step::Offsets {
                group: group(),
                moves,
            },
        )
        .await;
    let led = (0..PARTITIONS)
        .filter(|p| {
            let primary = cluster.node(1).node.streams().primary_of(&topic_id, *p);
            primary == Some(cluster.node_id(coordinator))
        })
        .count();
    assert!(led > 0, "the node also leads partitions of the stream");

    exclude(&cluster, coordinator).await;
    // The new primaries know that it is open.
    let none = vec![Vec::<String>::new(); PARTITIONS as usize];
    assert_eq!(everything(cluster.node(1), "committed").await, none);
    producer.write(1, 1, "after").await;
    producer.step(1, Step::End { commit: true }).await;
    let committed = vec![vec!["before".to_owned(), "after".to_owned()]; PARTITIONS as usize];
    let read = || async { everything(cluster.node(1), "committed").await == committed };
    eventually_async("every partition shows the transaction", read).await;
    let transactions = cluster.node(1).node.transactions().clone();
    eventually_async("the offsets are where the transaction put them", || async {
        let pending = transactions.pending_offsets("app").await;
        if !pending.is_ok_and(|p| (0..PARTITIONS).all(|n| !p.has(&topic_id, n))) {
            return false;
        }
        let (_, body) = call(
            cluster.node(1),
            Method::GET,
            "/topics/events/partitions",
            &Value::Null,
        )
        .await;
        body["partitions"]
            .as_array()
            .is_some_and(|all| all.iter().all(|p| p["groups"]["app"]["committed"] == 1))
    })
    .await;

    // And one that is aborted shows only to who asks for everything.
    producer.step(1, partitions()).await;
    producer.write(1, 2, "gone").await;
    producer.step(1, Step::End { commit: false }).await;
    eventually_async("the transaction ended", || async {
        let (_, body) = call(
            cluster.node(1),
            Method::GET,
            "/topics/events/partitions",
            &Value::Null,
        )
        .await;
        body["partitions"]
            .as_array()
            .is_some_and(|all| all.iter().all(|p| p["endOffset"] == 5))
    })
    .await;
    assert_eq!(everything(cluster.node(1), "committed").await, committed);
    for partition in everything(cluster.node(1), "uncommitted").await {
        assert_eq!(partition, ["before", "after", "gone"]);
    }
    cluster.shutdown().await;
}
