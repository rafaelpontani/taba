//! The stream core in a cluster (doc 12, "Pushed delivery: the stream core"): one session on a node, subscribed to
//! several queues whose messages live on every node, receives them as they are published anywhere, never above its
//! credit, and what it did not acknowledge comes back when the visibility ends.

mod common;

use std::collections::HashSet;
use std::time::Duration;

use common::cluster::{TestCluster, create_queue, replication_of};
use serde_json::Value;
use taba_node::engine::stream::Session;
use tokio::sync::mpsc;

async fn publish(node: &common::TestNode, topic: &str, body: &str) {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages")))
        .header("content-type", "text/plain")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201, "{topic}");
}

/// UC: UC-ENT-033
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_session_on_one_node_receives_from_many_queues_published_on_any_node() {
    let cluster = TestCluster::start(3).await;
    let queues = ["alpha", "beta", "gamma"];
    for queue in queues {
        create_queue(cluster.node(1), queue).await;
    }
    let session = Session::new(replication_of(cluster.node(1)).messages.clone());
    let subscriptions: Vec<u64> = queues.iter().map(|q| session.subscribe(q, 30, 5)).collect();
    let (tx, mut rx) = mpsc::channel(64);
    let task = session.clone().spawn(tx);

    for (n, queue) in queues.iter().cycle().take(18).enumerate() {
        publish(cluster.node(2 + n % 2), queue, &format!("{queue}-{n}")).await;
    }
    // Credit 5 per subscription: 15 of the 18 arrive and the rest wait in the queues.
    let mut got = Vec::new();
    while got.len() < 15 {
        let outcome = tokio::time::timeout(common::events::SAFETY_NET, rx.recv())
            .await
            .expect("the session delivers")
            .expect("open");
        assert!(outcome.ended.is_empty(), "{:?}", outcome.ended);
        got.extend(outcome.deliveries);
    }
    for (queue, subscription) in queues.iter().zip(&subscriptions) {
        let mine: Vec<_> = got
            .iter()
            .filter(|d| d.subscription == *subscription)
            .collect();
        assert_eq!(mine.len(), 5, "{queue}");
        assert!(mine.iter().all(|d| d.topic == *queue));
    }
    let ids: HashSet<&str> = got.iter().map(|d| d.message.id.as_str()).collect();
    assert_eq!(ids.len(), 15, "no message twice");

    // One more of credit on `beta`: its last message arrives.
    session.add_credit(subscriptions[1], 1);
    let outcome = tokio::time::timeout(common::events::SAFETY_NET, rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outcome.deliveries.len(), 1);
    assert_eq!(outcome.deliveries[0].topic, "beta");

    // Closed without acknowledging: after the visibility, everything is delivered again, to anyone.
    session.close();
    task.await.unwrap();
    cluster.clock.advance(Duration::from_secs(31));
    // Each queue had six: the long polling answers as they become visible again; the deadline is only the safety net.
    for queue in queues {
        let all = async {
            let mut again = 0;
            while again < 6 {
                let response = cluster
                    .node(3)
                    .client_get(&format!(
                        "/topics/{queue}/messages?maxMessages=10&waitTime=20"
                    ))
                    .await;
                let body: Value = response.json().await.unwrap();
                again += body["messages"].as_array().unwrap().len();
            }
            again
        };
        let again = tokio::time::timeout(common::events::SAFETY_NET, all)
            .await
            .unwrap_or_else(|_| panic!("{queue}: the six messages come back"));
        assert_eq!(again, 6, "{queue}");
    }
    cluster.shutdown().await;
}
