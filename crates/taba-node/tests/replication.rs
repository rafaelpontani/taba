//! The replication in the simulated cluster (doc 05, section 7.2; doc 13; doc 14; doc 20b, level **C**):
//! topic definitions on all the nodes, write, delivery and ack by quorum on the responsible nodes.

mod common;

use std::time::Duration;

use serde_json::{Value, json};

use common::cluster::{NO_VOTE, TestCluster, eventually, eventually_async};
use common::{TestNode, error_code};
use taba_node::core::clock::Clock;
use taba_node::core::ring::message_position;

fn messages_of(node: &TestNode) -> std::sync::Arc<taba_node::engine::messages::Messages> {
    node.node
        .cluster()
        .and_then(|c| c.replication())
        .map(|r| r.messages.messages().clone())
        .expect("the node is in the cluster")
}

async fn create_queue(node: &TestNode, name: &str) -> reqwest::Response {
    node.client
        .post(node.client_url("/topics"))
        .json(&json!({"name": name, "type": "queue"}))
        .send()
        .await
        .expect("request")
}

async fn publish(node: &TestNode, topic: &str, body: Value) -> String {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages")))
        .json(&body)
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 201, "{:?}", response.text().await);
    let value: Value = response.json().await.unwrap();
    value["id"].as_str().unwrap().to_owned()
}

async fn consume(node: &TestNode, topic: &str, query: &str) -> Vec<Value> {
    let response = node
        .client
        .get(node.client_url(&format!("/topics/{topic}/messages?{query}")))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 200, "{:?}", response.text().await);
    let value: Value = response.json().await.unwrap();
    value["messages"].as_array().cloned().unwrap_or_default()
}

/// UC: UC-DEF-025, UC-DEF-029
#[tokio::test]
async fn topic_definitions_reach_every_node_before_the_api_answers() {
    let cluster = TestCluster::start(3).await;

    let response = create_queue(cluster.node(1), "orders").await;
    assert_eq!(response.status(), 201);
    // Already at the `201` every node knows the definition: the commit was confirmed on all.
    for number in 1..=3 {
        let node = cluster.node(number);
        let got = node
            .client
            .get(node.client_url("/topics/orders"))
            .send()
            .await
            .unwrap();
        assert_eq!(got.status(), 200, "node {number}");
    }
    let ids: Vec<Value> = {
        let mut ids = Vec::new();
        for number in 1..=3 {
            let node = cluster.node(number);
            let body: Value = node
                .client
                .get(node.client_url("/topics/orders"))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            ids.push(body["id"].clone());
        }
        ids
    };
    assert!(
        ids.windows(2).all(|w| w[0] == w[1]),
        "the same id on all: {ids:?}"
    );

    // The name already exists: `409` without leaving anything pending.
    let again = create_queue(cluster.node(2), "orders").await;
    assert_eq!(error_code(again, 409).await, "topic.already-exists");

    // Changing and removing through other nodes.
    let patch = cluster
        .node(2)
        .client
        .patch(cluster.node(2).client_url("/topics/orders"))
        .json(&json!({"tags": {"time": "payments"}}))
        .send()
        .await
        .unwrap();
    assert_eq!(patch.status(), 200);
    for number in 1..=3 {
        let node = cluster.node(number);
        let body: Value = node
            .client
            .get(node.client_url("/topics/orders"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(body["tags"]["time"], "payments", "node {number}");
    }
    let del = cluster
        .node(3)
        .client
        .delete(cluster.node(3).client_url("/topics/orders"))
        .send()
        .await
        .unwrap();
    assert_eq!(del.status(), 204);
    for number in 1..=3 {
        let node = cluster.node(number);
        let got = node
            .client
            .get(node.client_url("/topics/orders"))
            .send()
            .await
            .unwrap();
        assert_eq!(got.status(), 404, "node {number}");
    }
    cluster.shutdown().await;
}

/// UC: UC-DEF-015, UC-DEF-016
#[tokio::test]
async fn a_new_node_pulls_the_topic_table_after_it_joins() {
    let mut cluster = TestCluster::start(2).await;
    assert_eq!(create_queue(cluster.node(1), "orders").await.status(), 201);
    assert_eq!(
        create_queue(cluster.node(2), "payments").await.status(),
        201
    );

    cluster.add_node(false).await;

    let node = cluster.node(3);
    for topic in ["orders", "payments"] {
        let got = node
            .client
            .get(node.client_url(&format!("/topics/{topic}")))
            .send()
            .await
            .unwrap();
        assert_eq!(got.status(), 200, "{topic}");
    }
    // The topic listing came by stream from one of the members, not in the join response.
    assert!(cluster.network.count("list-topics") >= 1);
    assert!(cluster.network.count("list-tokens") >= 1);
    cluster.shutdown().await;
}

/// UC: UC-ESC-002, UC-ESC-003, UC-ESC-004, UC-ESC-005, UC-ENT-001, UC-ANE-008
#[tokio::test]
async fn a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;

    let mut ids = Vec::new();
    for n in 0..12 {
        ids.push(publish(cluster.node(1 + n % 3), "orders", json!({"n": n})).await);
    }
    for id in &ids {
        // The factor is 3 and there are 3 nodes: all keep the message (full durability comes next).
        for number in 1..=3 {
            let messages = messages_of(cluster.node(number));
            let topic = "orders".to_owned();
            let id = id.clone();
            eventually("the replica to keep the message", move || {
                messages.message_info(&topic, &id).unwrap().is_some()
            })
            .await;
        }
        let ring = cluster.node(1).node.cluster().unwrap().membership().ring();
        let primary = ring.primary(message_position(id)).unwrap().to_owned();
        for number in 1..=3 {
            let info = messages_of(cluster.node(number))
                .message_info("orders", id)
                .unwrap()
                .unwrap();
            assert_eq!(
                info.owned,
                cluster.node_id(number) == primary,
                "node {number}, message {id}"
            );
        }
    }
    // The body is the same on all the copies.
    let id = &ids[0];
    for number in 1..=3 {
        let (_, body) = messages_of(cluster.node(number))
            .read_message("orders", id)
            .unwrap()
            .unwrap();
        assert_eq!(body.as_ref(), br#"{"n":0}"#);
    }
    cluster.shutdown().await;
}

/// UC: UC-ENT-017
#[tokio::test]
async fn a_get_right_after_the_channels_reopen_still_asks_the_other_owners() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    let mut published = Vec::new();
    for n in 0..9 {
        published.push(publish(cluster.node(1), "orders", json!({"n": n})).await);
    }
    let ring = cluster.node(1).node.cluster().unwrap().membership().ring();
    let me = cluster.node_id(1);
    let elsewhere: Vec<String> = published
        .iter()
        .filter(|id| ring.primary(message_position(id)) != Some(me.as_str()))
        .cloned()
        .collect();
    assert!(!elsewhere.is_empty(), "nodes 2 and 3 own some");
    let signals = common::cluster::signals_of(&cluster, 1);
    eventually("node 1 to know who has ready messages", || {
        !signals.ready_peers("orders").is_empty()
    })
    .await;

    // Node 1's channels drop and reopen, and what the peers say on the new ones takes long to arrive: for that moment
    // the channels are up but the peers have not spoken on them yet.
    cluster
        .network
        .set_delay_host_kind(&host(1), "channel", Duration::from_secs(5));
    let channels = common::cluster::channels_of(&cluster, 1);
    let peers = [cluster.node_id(2), cluster.node_id(3)];
    cluster.network.isolate(&host(1));
    eventually("node 1's channels to drop", || {
        peers.iter().all(|p| !channels.is_up(p))
    })
    .await;
    cluster.network.restore(&host(1));
    eventually("node 1's channels to reopen", || {
        peers.iter().all(|p| channels.is_up(p))
    })
    .await;

    // The `GET` still asks the owners on the other end: it does not answer with node 1's messages only (D247).
    let got = consume(
        cluster.node(1),
        "orders",
        "maxMessages=10&visibilityTimeout=60",
    )
    .await;
    let ids: Vec<&str> = got.iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert!(
        elsewhere.iter().any(|id| ids.contains(&id.as_str())),
        "the GET skipped the owners whose channel had just reopened: got {ids:?}"
    );
    cluster
        .network
        .set_delay_host_kind(&host(1), "channel", Duration::ZERO);
    cluster.shutdown().await;
}

/// UC: UC-CNS-014, UC-ENT-017, UC-ENT-002, UC-INV-006, UC-INV-014
#[tokio::test]
async fn a_get_on_any_node_delivers_what_the_other_nodes_own() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let mut published = Vec::new();
    for n in 0..9 {
        published.push(publish(cluster.node(1), "orders", json!({"n": n})).await);
    }

    // A single node serves the `GET`: what it does not own comes from a `take` to the others.
    let got: Vec<Value> = common::cluster::eventually_collect("the nine deliveries", 9, || {
        consume(
            cluster.node(2),
            "orders",
            "maxMessages=10&visibilityTimeout=60",
        )
    })
    .await;
    let mut ids: Vec<String> = got
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    let mut expected = published.clone();
    expected.sort();
    assert_eq!(ids, expected, "each message delivered once");
    for message in &got {
        assert_eq!(message["deliveryCount"], 1);
        assert!(message["receiptToken"].is_string());
    }

    // The owner delivers alone and the copies learn of the delivery right after, in the background (D199): the owner
    // and at least one copy end up with the token (checking it at the moment of the answer failed under load).
    for message in &got {
        let id = message["id"].as_str().unwrap().to_owned();
        let token = message["receiptToken"].as_str().unwrap().to_owned();
        let copies: Vec<_> = (1..=3).map(|n| messages_of(cluster.node(n))).collect();
        eventually(
            "the owner and a copy with the token of the delivery",
            move || {
                copies
                    .iter()
                    .filter(|messages| {
                        messages
                            .message_info("orders", &id)
                            .unwrap()
                            .is_some_and(|i| {
                                i.meta.receipt_token.as_deref() == Some(token.as_str())
                            })
                    })
                    .count()
                    >= 2
            },
        )
        .await;
    }

    // Nothing more is delivered while they are invisible.
    let none = consume(cluster.node(3), "orders", "maxMessages=10").await;
    assert!(none.is_empty());
    cluster.shutdown().await;
}

/// UC: UC-INV-008, UC-INV-010
#[tokio::test]
async fn an_ack_on_any_node_removes_the_message_everywhere_and_a_stale_token_is_refused() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;

    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=1&visibilityTimeout=60",
        )
    })
    .await;
    assert_eq!(got.len(), 1);
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();

    // The wrong token: `409`, and nothing changes.
    let stale = cluster
        .node(3)
        .client
        .delete(
            cluster
                .node(3)
                .client_url(&format!("/topics/orders/messages/{id}?receiptToken=other")),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(stale, 409).await, "message.stale-receipt");
    assert!(
        messages_of(cluster.node(1))
            .message_info("orders", &id)
            .unwrap()
            .is_some()
    );

    // The ack through another node removes the message from all.
    let ack = cluster
        .node(3)
        .client
        .delete(cluster.node(3).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 204);
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the message to disappear from the replica", move || {
            messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }
    // Ack again: the message no longer exists.
    let again = cluster
        .node(2)
        .client
        .delete(cluster.node(2).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(again, 404).await, "message.not-found");
    cluster.shutdown().await;
}

/// UC: UC-MSG-016, UC-ESC-010, UC-ESC-013, UC-ESC-014, UC-ESC-016, UC-ESC-019, UC-ESC-020, UC-ESC-022, UC-ESC-024
#[tokio::test]
async fn with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    // Node 3 falls off the network (isolated): rf 3 and quorum 2 withstand one node out, but only if it is not the
    // message's primary.
    cluster.network.isolate("10.0.0.3");

    let (mut ok_ids, mut failed) = (Vec::new(), 0);
    // The primary of each message comes from the hash of its random `id`: 14 fixed publications missed node 3 about
    // once in 300 runs ((2/3)^14). It publishes until it has seen both outcomes, at most 60 times.
    for n in 0..60 {
        if n >= 14 && !ok_ids.is_empty() && failed > 0 {
            break;
        }
        let response = cluster
            .node(1)
            .client
            .post(cluster.node(1).client_url("/topics/orders/messages"))
            .json(&json!({"n": n}))
            .send()
            .await
            .unwrap();
        match response.status().as_u16() {
            201 => {
                let body: Value = response.json().await.unwrap();
                ok_ids.push(body["id"].as_str().unwrap().to_owned());
            }
            503 => {
                assert!(response.headers().contains_key("retry-after"));
                assert_eq!(
                    error_code(response, 503).await,
                    "cluster.quorum-unavailable"
                );
                failed += 1;
            }
            other => panic!("status inesperado {other}"),
        }
    }
    assert!(
        !ok_ids.is_empty() && failed > 0,
        "ok {} failed {failed}",
        ok_ids.len()
    );

    // Nodes 1 and 2 have exactly what was accepted; the refused publishes left nothing
    // (the register was undone).
    for number in [1, 2] {
        let messages = messages_of(cluster.node(number));
        let expected = ok_ids.len() as u64;
        eventually("only the accepted ones kept", move || {
            messages.pending() == expected
        })
        .await;
    }
    assert_eq!(messages_of(cluster.node(3)).pending(), 0);

    // The coordinator counted the rollback and, after the commit ceiling, the delayed replica's warning.
    eventually_async("the commit ceiling counted", || async {
        common::series(
            &cluster.node(1).metrics().await,
            "taba_write_commit_timeouts_total",
        )
        .is_some_and(|n| n >= 1.0)
    })
    .await;
    let metrics = cluster.node(1).metrics().await;
    assert!(
        common::series(&metrics, "taba_write_rollbacks_total").is_some_and(|n| n >= 1.0),
        "{metrics}"
    );
    assert!(common::series(&metrics, "taba_write_commit_timeouts_total").is_some_and(|n| n >= 1.0));
    assert!(
        common::series(
            &metrics,
            "taba_write_coordinated_total{taba_outcome=\"failed\"}"
        )
        .is_some_and(|n| n >= 1.0)
    );

    // The node comes back: the register and the commit in the background reach it, and the block returns to the full factor.
    cluster.network.restore("10.0.0.3");
    let third = messages_of(cluster.node(3));
    let expected = ok_ids.clone();
    eventually("the delayed node to receive everything", move || {
        expected
            .iter()
            .all(|id| third.message_info("orders", id).unwrap().is_some())
    })
    .await;
    cluster.shutdown().await;
}

/// UC: UC-ESC-015
#[tokio::test]
async fn a_lost_call_is_retried_before_the_quorum_gives_up() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    // Loses the first two register calls to each node: with three attempts it goes through.
    for host in ["10.0.0.2", "10.0.0.3"] {
        cluster.network.lose_kind(host, "write-register", 2);
    }
    let id = publish(cluster.node(1), "orders", json!({"a": 1})).await;
    let messages = messages_of(cluster.node(1));
    assert!(
        messages.message_info("orders", &id).unwrap().is_some() || {
            eventually("the message to appear", || {
                messages.message_info("orders", &id).unwrap().is_some()
            })
            .await;
            true
        }
    );
    cluster.shutdown().await;
}

/// UC: UC-ACK-008, UC-ACK-009, UC-INV-012
#[tokio::test]
async fn an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=1&visibilityTimeout=60",
        )
    })
    .await;
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();
    let primary = cluster
        .node(1)
        .node
        .cluster()
        .unwrap()
        .membership()
        .ring()
        .primary(message_position(&id))
        .unwrap()
        .to_owned();
    let primary_number = (1..=3).find(|n| cluster.node_id(*n) == primary).unwrap();
    // The ack goes through a node that is not the primary, and the primary vanishes from the network.
    let via = (1..=3).find(|n| *n != primary_number).unwrap();
    cluster.network.isolate(&format!("10.0.0.{primary_number}"));
    let ack = cluster
        .node(via)
        .client
        .delete(cluster.node(via).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(ack, 503).await, "cluster.quorum-unavailable");
    assert!(
        messages_of(cluster.node(primary_number))
            .message_info("orders", &id)
            .unwrap()
            .is_some(),
        "the message is still there"
    );

    // The primary comes back and the same ack goes through.
    cluster.network.restore(&format!("10.0.0.{primary_number}"));
    let ack = cluster
        .node(via)
        .client
        .delete(cluster.node(via).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 204);
    cluster.shutdown().await;
}

/// UC: UC-INV-007, UC-INV-016
#[tokio::test]
async fn the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(2), "orders", json!({"x": 1})).await;
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(3),
            "orders",
            "maxMessages=1&visibilityTimeout=60",
        )
    })
    .await;
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();

    // The `PUT` through another node extends the deadline on the quorum, the owner among them, without changing the
    // counter. Not on every copy: on a plain queue the owner tells the copies of a delivery afterwards, once, and a copy
    // the publication reached after the owner delivered never learns of it (D199); the change too is only promised to
    // the quorum. Waiting for the third copy waited for something the node does not promise (KI-028).
    let put = cluster
        .node(1)
        .client
        .put(cluster.node(1).client_url(&format!(
            "/topics/orders/messages/{id}/visibility?receiptToken={token}"
        )))
        .json(&json!({"visibilityTimeout": 600}))
        .send()
        .await
        .unwrap();
    assert_eq!(put.status(), 200);
    let wanted = cluster.clock.now_millis() + 600_000;
    let primary = cluster
        .node(1)
        .node
        .cluster()
        .unwrap()
        .membership()
        .ring()
        .primary(message_position(&id))
        .unwrap()
        .to_owned();
    let owner = (1..=3).find(|n| cluster.node_id(*n) == primary).unwrap();
    let on_owner = messages_of(cluster.node(owner));
    let copies: Vec<_> = (1..=3).map(|n| messages_of(cluster.node(n))).collect();
    let quorum_id = id.clone();
    eventually("the new deadline on the owner and the quorum", move || {
        let on_the_owner = on_owner
            .message_info("orders", &quorum_id)
            .unwrap()
            .is_some_and(|i| i.meta.invisible_until_ms == wanted && i.meta.delivery_count == 1);
        let infos: Vec<_> = copies
            .iter()
            .filter_map(|m| m.message_info("orders", &quorum_id).unwrap())
            .filter(|i| i.meta.invisible_until_ms == wanted)
            .collect();
        assert!(
            infos.iter().all(|i| i.meta.delivery_count <= 1),
            "a change never raises the counter"
        );
        on_the_owner && infos.len() >= 2
    })
    .await;

    // Past the first deadline (60 s) the message stays invisible, whichever node takes the call: the new one holds.
    cluster.clock.advance(Duration::from_secs(61));
    for number in 1..=3 {
        assert!(
            consume(cluster.node(number), "orders", "maxMessages=1&waitTime=1")
                .await
                .is_empty(),
            "node {number} delivered before the new deadline"
        );
    }

    // After the new deadline the message comes back on its own, through the owner, and the next delivery raises the
    // counter.
    cluster.clock.advance(Duration::from_secs(540));
    let again = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(2),
            "orders",
            "maxMessages=1&visibilityTimeout=60",
        )
    })
    .await;
    assert_eq!(again.len(), 1);
    assert_eq!(again[0]["id"], id);
    assert_eq!(again[0]["deliveryCount"], 2);
    assert_ne!(again[0]["receiptToken"], got[0]["receiptToken"]);
    cluster.shutdown().await;
}

/// UC: UC-MSG-027
#[tokio::test]
async fn a_delayed_message_is_invisible_on_every_copy_until_the_delay_passes() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let response = cluster
        .node(2)
        .client
        .post(
            cluster
                .node(2)
                .client_url("/topics/orders/messages?delaySeconds=60"),
        )
        .json(&json!({"x": 1}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let id = response.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // All the responsible nodes store the same absolute instant and no delivery.
    let wanted = cluster.clock.now_millis() + 60_000;
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the delay on every copy", move || {
            messages
                .message_info("orders", &id)
                .unwrap()
                .is_some_and(|i| i.meta.invisible_until_ms == wanted && i.meta.delivery_count == 0)
        })
        .await;
    }

    // No node delivers it, whichever takes the call and even if it waits a little.
    for number in 1..=3 {
        assert!(
            consume(cluster.node(number), "orders", "maxMessages=1&waitTime=1")
                .await
                .is_empty()
        );
    }

    cluster.clock.advance(Duration::from_secs(61));
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(cluster.node(3), "orders", "maxMessages=1")
    })
    .await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["id"], id);
    assert_eq!(got[0]["deliveryCount"], 1);
    cluster.shutdown().await;
}

/// UC: UC-MSG-026
#[tokio::test]
async fn delay_seconds_is_checked_on_the_api_before_anything_is_stored() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let fifo = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({"name": "ordered", "type": "queue", "fifo": true}))
        .send()
        .await
        .unwrap();
    assert_eq!(fifo.status(), 201);

    let post = |node: usize, path: &'static str| {
        let node = cluster.node(node);
        let url = node.client_url(path);
        let request = node.client.post(url);
        async move { request.json(&json!({"x": 1})).send().await.unwrap() }
    };
    // Not a number, negative: the query is refused as for `waitTime`.
    let text = post(1, "/topics/orders/messages?delaySeconds=soon").await;
    assert_eq!(error_code(text, 400).await, "validation.failed");
    let negative = post(1, "/topics/orders/messages?delaySeconds=-1").await;
    assert_eq!(error_code(negative, 400).await, "validation.out-of-range");
    // A FIFO queue, through any node (the forward to the group's primary does not carry it).
    let on_fifo = post(2, "/topics/ordered/messages?groupId=g&delaySeconds=5").await;
    assert_eq!(error_code(on_fifo, 400).await, "validation.not-applicable");

    // In a batch, an item of the wrong type refuses the whole request, as any other field of the wrong type.
    let batch = cluster
        .node(3)
        .client
        .post(cluster.node(3).client_url("/topics/orders/messages/batch"))
        .json(&json!({"messages": [
            {"body": {"n": 1}, "delaySeconds": 30},
            {"body": {"n": 2}, "delaySeconds": "soon"},
        ]}))
        .send()
        .await
        .unwrap();
    assert_eq!(
        batch.status(),
        400,
        "an item of the wrong type refuses the whole request"
    );

    let batch = cluster
        .node(3)
        .client
        .post(cluster.node(3).client_url("/topics/orders/messages/batch"))
        .json(&json!({"messages": [
            {"body": {"n": 1}, "delaySeconds": 30},
            {"body": {"n": 2}},
        ]}))
        .send()
        .await
        .unwrap();
    assert_eq!(batch.status(), 200);
    let results = batch.json::<Value>().await.unwrap()["results"].clone();
    assert_eq!(results[0]["status"], 201);
    assert_eq!(results[1]["status"], 201);
    // Only the item without a delay is there to be delivered.
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(cluster.node(1), "orders", "maxMessages=10")
    })
    .await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["body"], json!({"n": 2}));
    cluster.shutdown().await;
}

/// UC: UC-ESC-029, UC-INV-019
#[tokio::test]
async fn a_message_that_spent_its_deliveries_moves_to_the_dead_letter_on_every_node() {
    let cluster = TestCluster::start(3).await;
    let created = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({"name": "orders", "type": "queue", "maxDeliveries": 2}))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;

    for round in 1..=2 {
        let got = common::cluster::eventually_collect("a delivery", 1, || {
            consume(
                cluster.node(2),
                "orders",
                "maxMessages=1&visibilityTimeout=60",
            )
        })
        .await;
        assert_eq!(got.len(), 1, "entrega {round}");
        assert_eq!(got[0]["deliveryCount"], round);
        cluster.clock.advance(Duration::from_secs(61));
    }

    // The second invisibility expired with the deliveries spent: the owner sends it to the dead-letter, and
    // all the copies make the move.
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the move to the dead-letter", move || {
            messages
                .message_info("orders-dead-letter", &id)
                .unwrap()
                .is_some()
                && messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }
    let in_dead_letter = common::cluster::eventually_collect("a delivery", 1, || {
        consume(cluster.node(3), "orders-dead-letter", "maxMessages=1")
    })
    .await;
    assert_eq!(in_dead_letter.len(), 1);
    assert_eq!(in_dead_letter[0]["id"], id);
    assert_eq!(in_dead_letter[0]["deadLetterReason"], "max-deliveries");
    cluster.shutdown().await;
}

/// UC: UC-CNS-030, UC-ENT-023, UC-ENT-024, UC-ENT-025
#[tokio::test]
async fn a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;

    // The listener waits on node 2; the message enters through node 1 and the owner may be any one.
    let waiter = {
        let client = cluster.node(2).client.clone();
        let url = cluster
            .node(2)
            .client_url("/topics/orders/messages?waitTime=20&maxMessages=1&visibilityTimeout=60");
        tokio::spawn(async move { client.get(url).send().await.unwrap().json::<Value>().await })
    };
    // Node 2's interest reaches the others by signal, only once.
    let calls = cluster.network.clone();
    eventually("the listener signal", move || calls.count("channel") >= 2).await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;

    let body = waiter.await.unwrap().unwrap();
    assert_eq!(body["messages"][0]["id"], id);
    assert_eq!(
        cluster.node(2).long_polls_expired(),
        0,
        "the message woke it"
    );
    cluster.shutdown().await;
}

/// UC: UC-OPS-063
#[tokio::test]
async fn any_node_answers_the_empty_receives_and_the_waiting_consumers_of_the_whole_cluster() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    for number in [2, 3] {
        let response = cluster
            .node(number)
            .client_get("/topics/orders/messages")
            .await;
        assert_eq!(response.status(), 200);
    }
    let worker = {
        let client = cluster.node(2).client.clone();
        let url = cluster
            .node(2)
            .client_url("/topics/orders/messages?waitTime=20");
        tokio::spawn(async move { client.get(url).send().await.unwrap() })
    };
    cluster.node(2).until_long_polls(1).await;

    let stats: Value = cluster
        .node(1)
        .client_get("/stats/topics/orders")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(stats["emptyReceives"], 2, "{stats}");
    assert_eq!(stats["waitingConsumers"], 1, "{stats}");

    publish(cluster.node(1), "orders", json!({"x": 1})).await;
    assert_eq!(worker.await.unwrap().status(), 200);
    cluster.shutdown().await;
}

const ROOT: &str = "raiz-raiz-raiz-raiz-raiz-raiz-raiz-0001";

async fn create_token(node: &TestNode) -> (String, String) {
    let response = node
        .client
        .post(node.client_url("/tokens"))
        .header("authorization", format!("Bearer {ROOT}"))
        .json(&json!({"name": "app", "permissions": ["consume"], "topicPrefixes": []}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    (
        body["id"].as_str().unwrap().to_owned(),
        body["token"].as_str().unwrap().to_owned(),
    )
}

async fn status_with(node: &TestNode, token: &str) -> u16 {
    node.client
        .get(node.client_url("/topics"))
        .header("authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

/// UC: UC-DEF-034, UC-DEF-022, UC-ESC-030
#[tokio::test]
async fn tokens_reach_every_node_and_a_new_node_pulls_them() {
    let mut cluster = TestCluster::start_with(2, &[("TABA_AUTH_ROOT_TOKEN", ROOT)]).await;
    let (revoked_id, revoked) = create_token(cluster.node(1)).await;
    let (_, kept) = create_token(cluster.node(2)).await;

    // The token created by one node counts on both (the creation only answers with all confirming).
    for number in [1, 2] {
        assert_eq!(status_with(cluster.node(number), &revoked).await, 200);
        assert_eq!(status_with(cluster.node(number), &kept).await, 200);
    }

    // The revocation through another node counts on all.
    let response = cluster
        .node(2)
        .client
        .delete(cluster.node(2).client_url(&format!("/tokens/{revoked_id}")))
        .header("authorization", format!("Bearer {ROOT}"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 204);
    for number in [1, 2] {
        assert_eq!(status_with(cluster.node(number), &revoked).await, 401);
        assert_eq!(status_with(cluster.node(number), &kept).await, 200);
    }

    // The new node pulls the tokens along with the topics: what is valid, is valid; what was revoked, is not.
    cluster.add_node(false).await;
    assert_eq!(status_with(cluster.node(3), &kept).await, 200);
    assert_eq!(status_with(cluster.node(3), &revoked).await, 401);
    cluster.shutdown().await;
}

/// UC: UC-RET-006
#[tokio::test]
async fn every_node_expires_its_own_copies_by_ttl_without_propagating() {
    let cluster = TestCluster::start(3).await;
    let created = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({"name": "orders", "type": "queue", "ttl": 60}))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the stored copy", move || {
            messages.message_info("orders", &id).unwrap().is_some()
        })
        .await;
    }
    cluster.network.clear_calls();

    // Time passes for all; each node's sweep deletes its copy, without a call between nodes.
    cluster.clock.advance(Duration::from_secs(61));
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the expired copy deleted", move || {
            messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }
    assert!(
        cluster
            .network
            .calls()
            .iter()
            .all(|c| !c.request.starts_with("write") && !c.request.starts_with("ack")),
        "the expiration is local and deterministic"
    );
    cluster.shutdown().await;
}

/// The nodes responsible for a message, in order (primary, secondary, tertiary), as a number.
fn owners_of(cluster: &TestCluster, id: &str) -> Vec<usize> {
    let ring = cluster.node(1).node.cluster().unwrap().membership().ring();
    ring.owners(message_position(id), 3)
        .into_iter()
        .map(|owner| (1..=3).find(|n| cluster.node_id(*n) == owner).unwrap())
        .collect()
}

fn host(number: usize) -> String {
    format!("10.0.0.{number}")
}

/// Delivers the message through the `GET` on the given node and returns the `receiptToken`.
async fn deliver_at(node: &TestNode) -> String {
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(node, "orders", "maxMessages=1&visibilityTimeout=300")
    })
    .await;
    assert_eq!(got.len(), 1);
    got[0]["receiptToken"].as_str().unwrap().to_owned()
}

/// UC: UC-INV-008, UC-INV-010
///
/// The message no longer exists on any owner: the ack answers `404`, even if the answers of the two
/// owners that are not the primary arrive before its own. The error that counts is the primary's, and not the
/// `503` of the quorum count (on a slow node the arrival order changes).
#[tokio::test]
async fn an_ack_of_a_gone_message_answers_404_even_when_the_primary_answers_last() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let token = deliver_at(cluster.node(1)).await;
    let ack = cluster
        .node(1)
        .client
        .delete(cluster.node(1).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 204);
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the message to disappear from the replica", move || {
            messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }

    let primary = owners_of(&cluster, &id)[0];
    cluster
        .network
        .set_delay_host_kind(&host(primary), "ack-register", Duration::from_millis(300));
    let via = (1..=3).find(|n| *n != primary).unwrap();
    let again = cluster
        .node(via)
        .client
        .delete(cluster.node(via).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(again, 404).await, "message.not-found");
    cluster.shutdown().await;
}

/// UC: UC-MSG-014, UC-MSG-015, UC-ESC-004, UC-ESC-006, UC-ESC-007, UC-ESC-011
#[tokio::test]
async fn the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    for n in 0..12usize {
        let via = 1 + n % 3;
        let id = publish(cluster.node(via), "orders", json!({"n": n})).await;
        // In the response the primary already has the message and owns it, and the quorum of 2 already has it
        // committed: without waiting.
        let owners = owners_of(&cluster, &id);
        let primary = messages_of(cluster.node(owners[0]))
            .message_info("orders", &id)
            .unwrap()
            .expect("the primary already has it");
        assert!(primary.owned);
        let holders = (1..=3)
            .filter(|n| {
                messages_of(cluster.node(*n))
                    .message_info("orders", &id)
                    .unwrap()
                    .is_some()
            })
            .count();
        assert!(holders >= 2, "message {n}: only {holders} nodes have it");
    }
    cluster.shutdown().await;
}

/// UC: UC-ACK-010, UC-ESC-020, UC-ESC-021, UC-ESC-024
#[tokio::test]
async fn an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let owners = owners_of(&cluster, &id);
    let (primary, secondary, tertiary) = (owners[0], owners[1], owners[2]);
    let token = deliver_at(cluster.node(primary)).await;
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        let token = token.clone();
        eventually("the delivery on all the copies", move || {
            messages
                .message_info("orders", &id)
                .unwrap()
                .is_some_and(|i| i.meta.receipt_token.as_deref() == Some(token.as_str()))
        })
        .await;
    }

    // The tertiary falls: the ack (primary + secondary) is decided and is not undone.
    cluster.network.isolate(&host(tertiary));
    let ack = cluster
        .node(secondary)
        .client
        .delete(cluster.node(secondary).client_url(&format!(
            "/topics/orders/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 204);
    for number in [primary, secondary] {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the ack in the quorum", move || {
            messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }
    assert!(
        messages_of(cluster.node(tertiary))
            .message_info("orders", &id)
            .unwrap()
            .is_some(),
        "the node that fell still has the copy"
    );

    // When it comes back, the coordinator, which insisted in the background, reaches it.
    cluster.network.restore(&host(tertiary));
    let messages = messages_of(cluster.node(tertiary));
    let wanted = id.clone();
    eventually("the ack to reach the delayed replica", move || {
        messages.message_info("orders", &wanted).unwrap().is_none()
    })
    .await;
    cluster.shutdown().await;
}

/// UC: UC-ENT-032
#[tokio::test]
async fn on_a_plain_queue_a_get_delivers_even_when_no_other_node_learns_of_the_delivery() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"n": 1})).await;
    let owner = owners_of(&cluster, &id)[0];

    // D199: the owner delivers alone; the other nodes learn of it after, and here nothing reaches them. (On FIFO the
    // delivery still needs the quorum: `fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_...`.)
    for number in 1..=3 {
        cluster
            .network
            .lose_kind(&host(number), "visibility-register", 1_000_000);
    }
    let token = deliver_at(cluster.node(owner)).await;
    assert!(!token.is_empty());
    let copies = owners_of(&cluster, &id)[1..]
        .iter()
        .map(|n| {
            common::cluster::replication_of(cluster.node(*n))
                .messages
                .messages()
                .clone()
        })
        .collect::<Vec<_>>();
    for messages in copies {
        let info = messages.message_info("orders", &id).unwrap().unwrap();
        assert_eq!(
            info.meta.delivery_count, 0,
            "the copy keeps the delivery before"
        );
    }
    cluster.shutdown().await;
}

/// UC: UC-CNS-023, UC-ESC-017, UC-ACK-008
#[tokio::test]
async fn a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself() {
    let cluster = TestCluster::start(3).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let owners = owners_of(&cluster, &id);
    let (primary, secondary, tertiary) = (owners[0], owners[1], owners[2]);
    let token = deliver_at(cluster.node(primary)).await;

    // The ack enters through the tertiary: the register does not reach the primary, the quorum does not close, and the
    // rollback does not reach the secondary (which had already registered).
    cluster
        .network
        .lose_kind(&host(primary), "ack-register", 1_000_000);
    cluster
        .network
        .lose_kind(&host(secondary), "ack-rollback", 1_000_000);
    let ack_url = format!("/topics/orders/messages/{id}?receiptToken={token}");
    let first = cluster
        .node(tertiary)
        .client
        .delete(cluster.node(tertiary).client_url(&ack_url))
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(first, 503).await, "cluster.quorum-unavailable");
    let replica = cluster
        .node(secondary)
        .node
        .cluster()
        .unwrap()
        .replication()
        .unwrap()
        .replica
        .clone();
    // The coordinator answers as soon as the primary fails, while the secondary's register may still be on the way.
    let waiting = replica.clone();
    eventually("the register to stay pending on the secondary", move || {
        waiting.pending() == 1
    })
    .await;
    for number in 1..=3 {
        assert!(
            messages_of(cluster.node(number))
                .message_info("orders", &id)
                .unwrap()
                .is_some(),
            "the message is still on all"
        );
    }

    // `write.pending.ttl` (30 s) passes and the pending one disappears on its own; the same ack now goes through.
    cluster.network.lose_kind(&host(primary), "ack-register", 0);
    cluster
        .network
        .lose_kind(&host(secondary), "ack-rollback", 0);
    cluster.clock.advance(Duration::from_secs(31));
    assert_eq!(replica.pending(), 0);
    let again = cluster
        .node(tertiary)
        .client
        .delete(cluster.node(tertiary).client_url(&ack_url))
        .send()
        .await
        .unwrap();
    assert_eq!(again.status(), 204);
    cluster.shutdown().await;
}

#[tokio::test]
async fn a_lost_ready_signal_is_corrected_by_the_periodic_repeat() {
    // Losing the channel frames brings the channels down and refuses them while the test publishes: without NO_VOTE, a
    // slow publication outlasts the reconnect attempts and the nodes exclude each other (KI-011).
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    // No signal reaches anyone while the messages are published.
    for number in 1..=3 {
        cluster
            .network
            .lose_kind(&host(number), "channel", 1_000_000);
    }
    let mut published = Vec::new();
    for n in 0..9 {
        published.push(publish(cluster.node(1), "orders", json!({"n": n})).await);
    }
    // Node 2 only knows its own; the rest appears when the state is repeated.
    for number in 1..=3 {
        cluster.network.lose_kind(&host(number), "channel", 0);
    }
    let got: Vec<Value> =
        common::cluster::eventually_collect("the repeated state", published.len(), || {
            consume(
                cluster.node(2),
                "orders",
                "maxMessages=10&visibilityTimeout=300",
            )
        })
        .await;
    assert_eq!(
        got.len(),
        published.len(),
        "the repeated state fixed the table"
    );
    cluster.shutdown().await;
}

/// UC: UC-CHS-005
///
/// The ack was decided and the replicas applied it, but the register on the owner expired (`write.pending.ttl`) while
/// the commit to it was on the way, and another operation took the message in the meantime. The coordinator registers
/// the ack again, gets a conflict and must keep trying until the other operation is gone, not give up: the owner
/// would keep a message that no longer exists on the replicas (PRB-076, found by the chaos run).
#[tokio::test]
async fn an_ack_the_replicas_applied_reaches_the_owner_even_if_another_operation_took_the_message()
{
    use taba_node::cluster::protocol::{AckRegisterRequest, OperationRef, Step};

    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=1&visibilityTimeout=600",
        )
    })
    .await;
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();
    let owner_id = cluster
        .node(1)
        .node
        .cluster()
        .unwrap()
        .membership()
        .ring()
        .primary(message_position(&id))
        .unwrap()
        .to_owned();
    let owner = (1..=3).find(|n| cluster.node_id(*n) == owner_id).unwrap();
    let via = (1..=3).find(|n| *n != owner).unwrap();
    let owner_host = common::cluster::host_of(owner);
    let replica = cluster
        .node(owner)
        .node
        .cluster()
        .and_then(|c| c.replication())
        .map(|r| r.replica.clone())
        .unwrap();

    // The commit to the owner is held: the register lands at once, and the commit is still on the way.
    cluster.network.hold_host_kind(&owner_host, "ack-commit");
    let client = cluster.node(via);
    let url = client.client_url(&format!(
        "/topics/orders/messages/{id}?receiptToken={token}"
    ));
    let http = client.client.clone();
    let ack = tokio::spawn(async move { http.delete(url).send().await });

    // While the commit is on the way: the register of the owner expires, and another operation takes the message.
    eventually("the commit to the owner to be on the way", || {
        cluster
            .network
            .calls()
            .iter()
            .any(|c| c.request == "ack-commit" && c.to.host == owner_host)
    })
    .await;
    cluster.clock.advance(Duration::from_secs(31));
    replica
        .ack(
            "orders",
            &id,
            Step::Register(AckRegisterRequest {
                operation_id: "another-operation".into(),
                coordinator_id: "test".into(),
                receipt_token: String::new(),
                delete_at_ms: None,
                discard: true,
            }),
        )
        .await
        .expect("the other operation registers");

    // The commit reaches the owner, finds nothing and registers again against the other operation. It must keep trying:
    // the coordinator counts the retry of the commit to the owner.
    cluster.network.release_host_kind(&owner_host, "ack-commit");
    let coordinator = cluster.node(via).node.cluster().unwrap().clone();
    eventually("the commit to the owner to be retried", || {
        coordinator
            .telemetry()
            .registry
            .get(
                &taba_node::telemetry::metrics::WRITE_RETRIES,
                &[("taba.peer", &owner_id), ("taba.phase", "commit")],
            )
            .is_some_and(|n| n >= 1.0)
    })
    .await;
    replica
        .ack(
            "orders",
            &id,
            Step::Rollback(OperationRef {
                operation_id: "another-operation".into(),
            }),
        )
        .await
        .expect("the other operation ends");

    let _ = ack.await;
    let owner_messages = messages_of(cluster.node(owner));
    eventually("the owner to apply the ack too", move || {
        owner_messages
            .message_info("orders", &id)
            .unwrap()
            .is_none()
    })
    .await;
    cluster.shutdown().await;
}

/// UC: UC-ENT-032
#[tokio::test(flavor = "multi_thread")]
async fn an_ack_that_reaches_the_copies_before_the_publication_waits_for_them_instead_of_failing() {
    // D199: the owner delivers a message as soon as the publication is committed on it, and a consumer can ack it before
    // the commit reaches the other nodes; their register of the ack must wait for the publication, not refuse the ack.
    // A backoff long enough for a `GET` to fall in the window (the tests use 10 ms).
    let cluster = TestCluster::start_with(3, &[("TABA_WRITE_RETRY_BACKOFF", "300ms")]).await;
    create_queue(cluster.node(1), "orders").await;
    let node = cluster.node(1);
    let mut in_the_window = 0;
    for _ in 0..20 {
        // The commit of the publication does not reach the other nodes at the first attempt: it comes back after
        // `write.retry.backoff`, and in between only the owner has the message.
        for number in 2..=3 {
            cluster.network.lose_kind(&host(number), "write-commit", 1);
        }
        let publishing = {
            let (client, url) = (
                node.client.clone(),
                node.client_url("/topics/orders/messages"),
            );
            tokio::spawn(async move {
                client
                    .post(url)
                    .json(&json!({"n": 1}))
                    .send()
                    .await
                    .unwrap()
                    .status()
            })
        };
        let deadline = tokio::time::Instant::now() + Duration::from_secs(common::cluster::WAIT);
        let got = loop {
            let got = consume(node, "orders", "maxMessages=1&visibilityTimeout=60").await;
            if !got.is_empty() {
                break got;
            }
            assert!(tokio::time::Instant::now() < deadline, "never delivered");
            tokio::task::yield_now().await;
        };
        assert_eq!(got.len(), 1);
        if !publishing.is_finished() {
            in_the_window += 1;
        }
        let response = node
            .client
            .delete(node.client_url(&format!(
                "/topics/orders/messages/{}?receiptToken={}",
                got[0]["id"].as_str().unwrap(),
                got[0]["receiptToken"].as_str().unwrap()
            )))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 204, "{:?}", response.text().await);
        assert_eq!(publishing.await.unwrap(), 201);
    }
    assert!(
        in_the_window > 0,
        "no ack reached the copies before the publication"
    );
    cluster.shutdown().await;
}

/// UC: UC-CHS-006
///
/// The wall clock jumps forward past `write.pending.ttl` while an ack is between its register and its commit (an NTP
/// correction, a virtual machine that resumes). The register must not expire: if it did, the owner would see the
/// invisibility over with the deliveries spent and move the message to the dead-letter in the gap, and the late
/// commit of the ack would then register again with no check and be confirmed, so the client would get `204` for a
/// message that is also in the dead-letter (I5 of doc 37; KI-010, PRB-085, found by the chaos run).
#[tokio::test]
async fn a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    let created = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({"name": "orders", "type": "queue", "maxDeliveries": 1}))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=1&visibilityTimeout=5",
        )
    })
    .await;
    assert_eq!(got.len(), 1, "the only delivery");
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();

    // The commits of the ack are held: the registers land at once, and the commits are on the way.
    cluster.network.hold_kind("ack-commit");
    let log = common::events::events();
    let mark = log.cursor();
    // The ack goes through a node that is not the owner: the owner then sees only the registers of the ack, and its
    // own sweep tries the move to the dead-letter. (When the owner coordinates the ack itself, it never takes the
    // message for expired, and there is no race to check.)
    let owner_id = cluster
        .node(1)
        .node
        .cluster()
        .unwrap()
        .membership()
        .ring()
        .primary(message_position(&id))
        .unwrap()
        .to_owned();
    let via = (1..=3).find(|n| cluster.node_id(*n) != owner_id).unwrap();
    let client = cluster.node(via);
    let url = client.client_url(&format!(
        "/topics/orders/messages/{id}?receiptToken={token}"
    ));
    let http = client.client.clone();
    let ack = tokio::spawn(async move { http.delete(url).send().await.unwrap().status() });

    // While the commits are on the way, the wall clock jumps past the invisibility and past `write.pending.ttl`.
    eventually("the commits of the ack to be on the way", || {
        cluster.network.count("ack-commit") > 0
    })
    .await;
    cluster.clock.jump(Duration::from_secs(31));
    // The owner sees the invisibility over with the only delivery spent and tries the move to the dead-letter, which
    // the registers of the ack, still alive, refuse.
    let tried = log
        .wait_after(mark, "taba.dead_letter.move_ended", &[("message.id", &id)])
        .await;
    assert_eq!(tried.field("outcome"), "failed", "{tried}");
    cluster.network.release_kind("ack-commit");

    let status = ack.await.unwrap();
    let in_dead_letter: Vec<usize> = (1..=3)
        .filter(|n| {
            messages_of(cluster.node(*n))
                .message_info("orders-dead-letter", &id)
                .unwrap()
                .is_some()
        })
        .collect();
    assert!(
        !(status == 204 && !in_dead_letter.is_empty()),
        "the ack was confirmed ({status}) and the message is also in the dead-letter on nodes {in_dead_letter:?}"
    );
    assert_eq!(status, 204, "the ack waited for its commits");
    for number in 1..=3 {
        let messages = messages_of(cluster.node(number));
        let id = id.clone();
        eventually("the ack to apply on every node", move || {
            messages.message_info("orders", &id).unwrap().is_none()
        })
        .await;
    }
    cluster.shutdown().await;
}

/// A `GET` without `waitTime` on a node with nothing ready, while the owners that the signals say have ready
/// messages are behind a channel that dropped, answers `200` with no messages, not an error: the client just
/// repeats the call, and gets them when the channel is back (D247.1).
/// UC: UC-ENT-034
#[tokio::test]
async fn a_get_without_wait_answers_empty_while_the_owners_with_ready_messages_are_out_of_reach() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    create_queue(cluster.node(1), "orders").await;
    let mut published = Vec::new();
    for n in 0..12 {
        published.push(publish(cluster.node(1), "orders", json!({"n": n})).await);
    }
    let ring = cluster.node(1).node.cluster().unwrap().membership().ring();
    let me = cluster.node_id(1);
    let mine = published
        .iter()
        .filter(|id| ring.primary(message_position(id)) == Some(me.as_str()))
        .count();
    assert!(mine < published.len(), "nodes 2 and 3 own some");
    // Node 1 delivers what it owns (it takes its own first), so nothing of its own is left ready.
    if mine > 0 {
        let got = consume(
            cluster.node(1),
            "orders",
            &format!("maxMessages={mine}&visibilityTimeout=3600"),
        )
        .await;
        assert_eq!(got.len(), mine);
    }
    let signals = common::cluster::signals_of(&cluster, 1);
    eventually("node 1 to know who has ready messages", || {
        !signals.ready_peers("orders").is_empty()
    })
    .await;

    let channels = common::cluster::channels_of(&cluster, 1);
    let peers = [cluster.node_id(2), cluster.node_id(3)];
    cluster.network.isolate(&host(1));
    eventually("node 1's channels to drop", || {
        peers.iter().all(|p| !channels.is_up(p))
    })
    .await;

    let response = cluster
        .node(1)
        .client
        .get(
            cluster
                .node(1)
                .client_url("/topics/orders/messages?maxMessages=10&visibilityTimeout=60"),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "{response:?}");
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["messages"], json!([]), "nothing, and no error");

    // The channel comes back and the repeated call gets the messages of the other owners.
    cluster.network.restore(&host(1));
    let got = common::cluster::eventually_collect("the messages of the other owners", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=10&visibilityTimeout=60",
        )
    })
    .await;
    assert!(!got.is_empty());
    cluster.shutdown().await;
}

/// The register of an ack expires on the owner (a real pause longer than `write.pending.ttl` between the
/// register and the commit: a long partition, a stopped process): the owner moves the message to the dead-letter in
/// the gap, and the late commit of the ack must not be confirmed for a message that is in the dead-letter (I5 of
/// doc 37, PRB-085).
/// UC: UC-CHS-007
#[tokio::test]
async fn an_ack_whose_register_expired_is_not_confirmed_when_the_message_went_to_the_dead_letter() {
    let cluster = TestCluster::start_with(3, NO_VOTE).await;
    let created = cluster
        .node(1)
        .client
        .post(cluster.node(1).client_url("/topics"))
        .json(&json!({"name": "orders", "type": "queue", "maxDeliveries": 1}))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let id = publish(cluster.node(1), "orders", json!({"x": 1})).await;
    let got = common::cluster::eventually_collect("a delivery", 1, || {
        consume(
            cluster.node(1),
            "orders",
            "maxMessages=1&visibilityTimeout=5",
        )
    })
    .await;
    assert_eq!(got.len(), 1, "the only delivery");
    let token = got[0]["receiptToken"].as_str().unwrap().to_owned();

    // The commits of the ack are held: the registers land at once, and the commits are on the way.
    cluster.network.hold_kind("ack-commit");
    let log = common::events::events();
    let mark = log.cursor();
    // The ack goes through a node that is not the owner: the owner then sees only the registers of the ack, and its
    // own sweep tries the move to the dead-letter. (When the owner coordinates the ack itself, it never takes the
    // message for expired, and there is no race to check.)
    let owner_id = cluster
        .node(1)
        .node
        .cluster()
        .unwrap()
        .membership()
        .ring()
        .primary(message_position(&id))
        .unwrap()
        .to_owned();
    let via = (1..=3).find(|n| cluster.node_id(*n) != owner_id).unwrap();
    let client = cluster.node(via);
    let url = client.client_url(&format!(
        "/topics/orders/messages/{id}?receiptToken={token}"
    ));
    let http = client.client.clone();
    let ack = tokio::spawn(async move { http.delete(url).send().await.unwrap().status() });

    // The commits of the ack are on the way.
    eventually("the commits of the ack to be on the way", || {
        cluster.network.count("ack-commit") > 0
    })
    .await;
    // Real time passes past `write.pending.ttl`: the registers of the ack expire, and the owner sees the invisibility
    // over with the only delivery spent and moves the message to the dead-letter.
    cluster.clock.advance(Duration::from_secs(31));
    let moved = log
        .wait_after(mark, "taba.dead_letter.move_ended", &[("message.id", &id)])
        .await;
    assert_eq!(moved.field("outcome"), "moved", "{moved}");
    cluster.network.release_kind("ack-commit");

    let status = ack.await.unwrap();
    let in_dead_letter: Vec<usize> = (1..=3)
        .filter(|n| {
            messages_of(cluster.node(*n))
                .message_info("orders-dead-letter", &id)
                .unwrap()
                .is_some()
        })
        .collect();
    assert!(
        !(status == 204 && !in_dead_letter.is_empty()),
        "the ack was confirmed ({status}) and the message is also in the dead-letter on nodes {in_dead_letter:?}"
    );
    assert!(
        !in_dead_letter.is_empty(),
        "the message went to the dead-letter"
    );
    assert_ne!(status, 204, "the late ack is not confirmed");
    cluster.shutdown().await;
}
