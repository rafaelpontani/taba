//! The exact targets of a distributor and the dead-letter route against real nodes (doc 16, "Routing by key" and
//! "Dead-letter on request"): `POST`/`DELETE /topics/{topic}/targets`, the `routingKey` and `routingHeaders` of a
//! publication, and `POST /topics/{topic}/messages/dead-letter`.

mod common;

use common::cluster::{TestCluster, eventually_async, wait_joined};
use common::{TestNode, error_code};
use serde_json::{Value, json};

async fn create(node: &TestNode, body: Value) {
    let response = node
        .client
        .post(node.client_url("/topics"))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201, "{body}");
}

async fn queues(node: &TestNode, names: &[&str]) {
    for name in names {
        create(node, json!({ "name": name, "type": "queue" })).await;
    }
}

async fn add(node: &TestNode, distributor: &str, target: Value) -> reqwest::Response {
    node.client
        .post(node.client_url(&format!("/topics/{distributor}/targets")))
        .json(&target)
        .send()
        .await
        .unwrap()
}

async fn added(node: &TestNode, distributor: &str, target: Value) -> Value {
    let response = add(node, distributor, target.clone()).await;
    assert_eq!(response.status(), 200, "{target}");
    response.json().await.unwrap()
}

async fn publish(node: &TestNode, topic: &str, query: &str, body: &str) {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages{query}")))
        .header("content-type", "text/plain")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success(), "{topic}{query}");
}

async fn consume(node: &TestNode, topic: &str) -> Vec<Value> {
    let response = node
        .client_get(&format!(
            "/topics/{topic}/messages?maxMessages=10&waitTime=0"
        ))
        .await;
    assert_eq!(response.status(), 200, "{topic}");
    let body: Value = response.json().await.unwrap();
    body["messages"].as_array().unwrap().clone()
}

/// Reads until `count` messages came (long polling: the wait is the signal).
async fn take(node: &TestNode, topic: &str, count: usize) -> Vec<Value> {
    let mut taken = Vec::new();
    while taken.len() < count {
        let response = node
            .client_get(&format!(
                "/topics/{topic}/messages?maxMessages=10&waitTime=20"
            ))
            .await;
        assert_eq!(response.status(), 200, "{topic}");
        let body: Value = response.json().await.unwrap();
        let got = body["messages"].as_array().unwrap().clone();
        assert!(!got.is_empty(), "{topic} had {} of {count}", taken.len());
        taken.extend(got);
    }
    taken
}

fn bodies(messages: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = messages
        .iter()
        .map(|m| m["body"].as_str().unwrap().to_owned())
        .collect();
    out.sort();
    out
}

fn query(key: &str) -> String {
    format!("?routingKey={key}")
}

/// UC: UC-DST-019
#[tokio::test]
async fn a_target_is_added_once_listed_with_the_topic_and_removed() {
    let node = TestNode::single().await;
    queues(&node, &["eu"]).await;
    create(&node, json!({ "name": "orders", "type": "distributor" })).await;
    let target = json!({ "queue": "eu", "match": "topic", "pattern": "orders.eu.#" });
    let topic = added(&node, "orders", target.clone()).await;
    assert_eq!(topic["targets"], json!([target]));
    // The same binding again changes nothing.
    let again = added(&node, "orders", target.clone()).await;
    assert_eq!(again["targets"], json!([target]));
    let read: Value = node
        .client_get("/topics/orders")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(read["targets"], json!([target]));

    let removed = node
        .client
        .delete(node.client_url("/topics/orders/targets"))
        .json(&target)
        .send()
        .await
        .unwrap();
    assert_eq!(removed.status(), 200);
    let topic: Value = removed.json().await.unwrap();
    assert!(topic.get("targets").is_none(), "{topic}");
}

/// UC: UC-DST-019
#[tokio::test]
async fn a_bad_target_is_refused_naming_the_field() {
    let node = TestNode::single().await;
    queues(&node, &["eu"]).await;
    create(&node, json!({ "name": "orders", "type": "distributor" })).await;
    let code = |response| error_code(response, 400);
    assert_eq!(
        code(add(&node, "orders", json!({ "queue": "eu", "match": "fuzzy" })).await).await,
        "validation.failed"
    );
    assert_eq!(
        code(add(&node, "orders", json!({ "queue": "eu", "other": 1 })).await).await,
        "validation.unknown-field"
    );
    assert_eq!(
        error_code(
            add(&node, "orders", json!({ "queue": "missing" })).await,
            404
        )
        .await,
        "topic.not-found"
    );
    // Targets belong to a distributor.
    assert_eq!(
        code(add(&node, "eu", json!({ "queue": "eu" })).await).await,
        "validation.not-applicable"
    );
}

/// UC: UC-DST-020
#[tokio::test]
async fn a_publication_reaches_the_targets_its_routing_key_and_headers_match() {
    let node = TestNode::single().await;
    queues(&node, &["all", "exact", "topic", "pdf"]).await;
    create(&node, json!({ "name": "orders", "type": "distributor" })).await;
    added(&node, "orders", json!({ "queue": "all", "match": "all" })).await;
    added(
        &node,
        "orders",
        json!({ "queue": "exact", "match": "exact", "pattern": "red" }),
    )
    .await;
    added(
        &node,
        "orders",
        json!({ "queue": "topic", "match": "topic", "pattern": "*.eu.#" }),
    )
    .await;
    added(
        &node,
        "orders",
        json!({ "queue": "pdf", "match": "headers", "headers": { "format": "pdf" }, "headersMatch": "all" }),
    )
    .await;

    publish(&node, "orders", &query("red"), "red").await;
    publish(&node, "orders", &query("orders.eu.created"), "eu").await;
    publish(
        &node,
        "orders",
        "?routingHeaders=%7B%22format%22%3A%22pdf%22%7D",
        "pdf",
    )
    .await;
    publish(&node, "orders", "", "plain").await;

    assert_eq!(
        bodies(&consume(&node, "all").await),
        ["eu", "pdf", "plain", "red"]
    );
    assert_eq!(bodies(&consume(&node, "exact").await), ["red"]);
    assert_eq!(bodies(&consume(&node, "topic").await), ["eu"]);
    assert_eq!(bodies(&consume(&node, "pdf").await), ["pdf"]);

    let long = "k".repeat(256);
    let response = node
        .client
        .post(node.client_url(&format!("/topics/orders/messages{}", query(&long))))
        .body("x")
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(response, 400).await, "validation.failed");
}

/// UC: UC-DST-021
#[tokio::test]
async fn a_chain_of_distributors_routes_again_and_a_cycle_is_refused() {
    let node = TestNode::single().await;
    queues(&node, &["eu"]).await;
    create(&node, json!({ "name": "first", "type": "distributor" })).await;
    create(&node, json!({ "name": "second", "type": "distributor" })).await;
    added(
        &node,
        "first",
        json!({ "distributor": "second", "match": "topic", "pattern": "a.#" }),
    )
    .await;
    added(
        &node,
        "second",
        json!({ "queue": "eu", "match": "exact", "pattern": "a.eu" }),
    )
    .await;

    publish(&node, "first", &query("a.eu"), "through").await;
    publish(&node, "first", &query("a.us"), "stops").await;
    assert_eq!(bodies(&consume(&node, "eu").await), ["through"]);

    let cycle = add(&node, "second", json!({ "distributor": "first" })).await;
    assert_eq!(error_code(cycle, 400).await, "validation.failed");
}

/// UC: UC-DST-019, UC-DST-020
#[tokio::test]
async fn a_target_added_on_one_node_routes_on_every_node() {
    let cluster = TestCluster::start(3).await;
    let first = cluster.node(1);
    queues(first, &["eu"]).await;
    create(first, json!({ "name": "orders", "type": "distributor" })).await;
    added(
        first,
        "orders",
        json!({ "queue": "eu", "match": "exact", "pattern": "eu" }),
    )
    .await;
    for number in [2, 3] {
        let node = cluster.node(number);
        eventually_async("the target reached the node", || async {
            let topic: Value = node
                .client_get("/topics/orders")
                .await
                .json()
                .await
                .unwrap();
            topic["targets"].as_array().is_some_and(|t| t.len() == 1)
        })
        .await;
        publish(node, "orders", &query("eu"), &format!("from {number}")).await;
        publish(node, "orders", &query("us"), "nowhere").await;
    }
    assert_eq!(bodies(&take(first, "eu", 2).await), ["from 2", "from 3"]);
    cluster.shutdown().await;
}

/// UC: UC-DST-022
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn targets_wait_until_every_node_runs_the_version_that_knows_them() {
    let mut cluster = TestCluster::empty();
    // Two nodes of an earlier version and one of a later one: three active, so the upgrade waits and nobody drains.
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
    let newest = cluster.node(3);
    queues(newest, &["eu"]).await;
    create(newest, json!({ "name": "orders", "type": "distributor" })).await;
    let response = add(newest, "orders", json!({ "queue": "eu" })).await;
    assert_eq!(response.headers()["retry-after"], "5");
    assert_eq!(error_code(response, 409).await, "cluster.conflict");
    let topic: Value = newest
        .client_get("/topics/orders")
        .await
        .json()
        .await
        .unwrap();
    assert!(topic.get("targets").is_none(), "{topic}");
    cluster.shutdown().await;
}

async fn dead_letter(node: &TestNode, topic: &str, body: Value) -> Vec<Value> {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages/dead-letter")))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "{body}");
    let body: Value = response.json().await.unwrap();
    body["results"].as_array().unwrap().clone()
}

fn item(message: &Value) -> Value {
    json!({ "id": message["id"], "receiptToken": message["receiptToken"] })
}

/// UC: UC-MSG-029
#[tokio::test]
async fn a_delivered_message_goes_to_the_dead_letter_on_request_with_its_reason() {
    let node = TestNode::single().await;
    queues(&node, &["orders"]).await;
    publish(&node, "orders", "", "bad").await;
    publish(&node, "orders", "", "late").await;
    let taken = consume(&node, "orders").await;
    assert_eq!(taken.len(), 2);
    let bad = taken.iter().find(|m| m["body"] == "bad").unwrap();
    let late = taken.iter().find(|m| m["body"] == "late").unwrap();

    let results = dead_letter(&node, "orders", json!({ "messages": [item(bad)] })).await;
    assert_eq!(results[0]["status"], 204);
    let results = dead_letter(
        &node,
        "orders",
        json!({ "messages": [item(late)], "reason": "max-deliveries" }),
    )
    .await;
    assert_eq!(results[0]["status"], 204);
    // A receipt that is no longer valid fails alone.
    let results = dead_letter(&node, "orders", json!({ "messages": [item(bad)] })).await;
    assert_ne!(results[0]["status"], 204);

    let dead = consume(&node, "orders-dead-letter").await;
    let reason =
        |body: &str| dead.iter().find(|m| m["body"] == body).unwrap()["deadLetterReason"].clone();
    assert_eq!(reason("bad"), "rejected");
    assert_eq!(reason("late"), "max-deliveries");
    assert!(consume(&node, "orders").await.is_empty());

    let unknown = node
        .client
        .post(node.client_url("/topics/orders/messages/dead-letter"))
        .json(&json!({ "messages": [item(bad)], "reason": "bored" }))
        .send()
        .await
        .unwrap();
    assert_eq!(error_code(unknown, 400).await, "validation.failed");
}

/// UC: UC-MSG-029
#[tokio::test]
async fn the_dead_letter_route_reaches_the_owner_from_any_node() {
    let cluster = TestCluster::start(3).await;
    queues(cluster.node(1), &["orders"]).await;
    for n in 0..6 {
        publish(cluster.node(1), "orders", "", &format!("m{n}")).await;
    }
    let taken = take(cluster.node(2), "orders", 6).await;
    // Node 3 asks for all of them: the ones it does not own are forwarded to their owner.
    let results = dead_letter(
        cluster.node(3),
        "orders",
        json!({ "messages": taken.iter().map(item).collect::<Vec<_>>() }),
    )
    .await;
    assert!(results.iter().all(|r| r["status"] == 204), "{results:?}");
    let dead = take(cluster.node(1), "orders-dead-letter", 6).await;
    assert!(dead.iter().all(|m| m["deadLetterReason"] == "rejected"));
    cluster.shutdown().await;
}
