//! `POST /transactions` and `GET /transactions/{id}` on a node (doc 55): what one call settles and publishes happens all
//! or nothing, and the same `id` again has no other effect.

mod common;

use std::time::Duration;

use common::cluster::{eventually_collect, replication_of};
use common::events::events;
use common::{TestNode, TestNodeBuilder, error_code};
use reqwest::{Method, Response};
use serde_json::{Value, json};
use taba_node::core::clock::Clock;
use taba_node::core::id;
use taba_node::engine::messages::held::held_token;
use taba_node::engine::txn::queues::{HeldMessage, Queues};

async fn send(node: &TestNode, method: Method, path: &str, token: &str, body: &Value) -> Response {
    node.client
        .request(method, node.client_url(path))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .unwrap()
}

async fn create(node: &TestNode, body: Value) {
    let response = send(node, Method::POST, "/topics", "", &body).await;
    assert_eq!(response.status(), 201, "{body}");
}

async fn queue(node: &TestNode, name: &str) {
    create(node, json!({ "name": name, "type": "queue" })).await;
}

async fn publish(node: &TestNode, topic: &str, body: &Value) {
    let path = format!("/topics/{topic}/messages");
    let response = send(node, Method::POST, &path, "", body).await;
    assert!(response.status().is_success(), "{topic}");
}

async fn transact(node: &TestNode, body: &Value) -> Response {
    send(node, Method::POST, "/transactions", "", body).await
}

/// A transaction that must commit and be applied.
async fn committed(node: &TestNode, body: &Value) -> Value {
    let response = transact(node, body).await;
    let status = response.status();
    let answer: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "committed");
    answer
}

async fn consume(node: &TestNode, topic: &str) -> Vec<Value> {
    let response = node
        .client_get(&format!(
            "/topics/{topic}/messages?maxMessages=10&visibilityTimeout=30"
        ))
        .await;
    assert_eq!(response.status(), 200, "{topic}");
    let body: Value = response.json().await.unwrap();
    body["messages"].as_array().unwrap().clone()
}

async fn received(node: &TestNode, topic: &str) -> Value {
    eventually_collect("a delivery", 1, || consume(node, topic))
        .await
        .remove(0)
}

fn settle(topic: &str, message: &Value) -> Value {
    json!({ "topic": topic, "id": message["id"], "receiptToken": message["receiptToken"] })
}

fn new_id(node: &TestNode) -> String {
    id::new_at(node.clock.now_millis())
}

/// UC: UC-TRX-004
/// UC: UC-TRX-026
#[tokio::test]
async fn a_transaction_consumes_from_a_queue_and_publishes_to_every_kind_of_topic_once() {
    let node = TestNode::single().await;
    for body in [
        json!({ "name": "orders", "type": "queue" }),
        json!({ "name": "invoices", "type": "queue" }),
        json!({ "name": "steps", "type": "queue", "fifo": true }),
        json!({ "name": "audit-a", "type": "queue" }),
        json!({ "name": "log", "type": "stream", "partitions": 3 }),
        json!({ "name": "audit", "type": "distributor", "prefixes": ["audit-"] }),
    ] {
        create(&node, body).await;
    }
    publish(&node, "orders", &json!({ "order": 1 })).await;
    let order = received(&node, "orders").await;
    let id = new_id(&node);
    let request = json!({
        "id": id,
        "settle": [settle("orders", &order)],
        "publish": [
            { "topic": "invoices", "body": { "invoice": 1 } },
            { "topic": "steps", "groupId": "g", "body": "first", "contentType": "text/plain" },
            { "topic": "steps", "groupId": "g", "body": "first", "contentType": "text/plain" },
            { "topic": "audit", "body": { "seen": true } },
            { "topic": "log", "groupId": "k", "body": { "n": 1 }, "headers": { "h": "v" } },
            { "topic": "log", "groupId": "k", "body": { "n": 2 } },
        ],
    });
    let answer = committed(&node, &request).await;
    assert_eq!(answer["id"], id.as_str());
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 6);
    assert_eq!(results[1]["duplicate"], false);
    assert_eq!(results[2]["duplicate"], false, "two items are two messages");
    assert_eq!(results[3]["deliveries"][0]["topic"], "audit-a");
    assert_eq!(results[4]["partition"], results[5]["partition"]);
    assert_eq!(
        (&results[4]["offset"], &results[5]["offset"]),
        (&json!(0), &json!(1))
    );

    // The same call again, and the question: the same answer, and nothing twice.
    assert_eq!(committed(&node, &request).await, answer);
    let asked = node.client_get(&format!("/transactions/{id}")).await;
    let mut asked: Value = asked.json().await.unwrap();
    // And what is in it, without the contents.
    let mut taken = |field: &str| asked.as_object_mut().unwrap().remove(field);
    assert_eq!(
        taken("settle"),
        Some(json!([{ "topic": "orders", "id": order["id"], "action": "ack" }]))
    );
    assert_eq!(taken("offsets"), Some(json!([])));
    assert_eq!(asked, answer);

    let invoices = consume(&node, "invoices").await;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0]["id"], results[0]["id"]);
    assert_eq!(invoices[0]["body"], json!({ "invoice": 1 }));
    assert_eq!(consume(&node, "audit-a").await.len(), 1);
    // The messages of a group come one at a time, in the order of the transaction.
    for result in &results[1..=2] {
        let step = received(&node, "steps").await;
        assert_eq!(step["id"], result["id"]);
        committed(&node, &json!({ "settle": [settle("steps", &step)] })).await;
    }
    assert!(consume(&node, "steps").await.is_empty());
    node.clock.advance(Duration::from_secs(60));
    assert!(consume(&node, "orders").await.is_empty(), "it was consumed");
    node.shutdown().await;
}

/// UC: UC-TRX-005
#[tokio::test]
async fn an_item_that_is_refused_refuses_the_whole_transaction() {
    let node = TestNode::builder()
        .env("TABA_TRANSACTIONS_MAX_OPERATIONS", "3")
        .env("TABA_TRANSACTIONS_MAX_BYTES", "1KB")
        .start()
        .await;
    for name in ["orders", "invoices", "copy-1", "copy-2", "copy-3", "copy-4"] {
        queue(&node, name).await;
    }
    create(
        &node,
        json!({ "name": "all", "type": "distributor", "prefixes": ["copy-"] }),
    )
    .await;
    create(
        &node,
        json!({ "name": "steps", "type": "queue", "fifo": true }),
    )
    .await;
    publish(&node, "orders", &json!(1)).await;
    let order = received(&node, "orders").await;
    let good = json!({ "topic": "invoices", "body": 1 });
    let with =
        |item: Value| json!({ "settle": [settle("orders", &order)], "publish": [good, item] });
    for (request, status, code) in [
        (
            with(json!({ "topic": "nobody", "body": 1 })),
            404,
            "topic.not-found",
        ),
        (
            with(json!({ "topic": "invoices" })),
            400,
            "validation.required",
        ),
        (
            with(json!({ "topic": "invoices", "body": 1, "partition": 0 })),
            400,
            "validation.not-applicable",
        ),
        (
            with(json!({ "topic": "steps", "body": 1 })),
            400,
            "validation.group-id-required",
        ),
        (
            with(json!({ "topic": "invoices", "body": 1, "nope": 0 })),
            400,
            "validation.unknown-field",
        ),
        (
            with(json!({ "topic": "invoices", "body": "x".repeat(2000) })),
            413,
            "message.too-large",
        ),
        // Three operations, of which one is four messages.
        (
            with(json!({ "topic": "all", "body": 1 })),
            400,
            "validation.out-of-range",
        ),
        (
            json!({ "publish": [good, good, good, good] }),
            400,
            "validation.out-of-range",
        ),
        (json!({}), 400, "validation.out-of-range"),
        (
            json!({ "id": "x", "publish": [good] }),
            400,
            "validation.failed",
        ),
        (
            json!({ "id": id::new_at(node.clock.now_millis() + 120_000), "publish": [good] }),
            400,
            "validation.out-of-range",
        ),
        (
            json!({ "id": id::new_at(node.clock.now_millis() - 2 * 3_600_000), "publish": [good] }),
            400,
            "transaction.expired",
        ),
        (
            json!({ "settle": [settle("orders", &order), settle("orders", &order)] }),
            400,
            "validation.failed",
        ),
    ] {
        assert_eq!(
            error_code(transact(&node, &request).await, status).await,
            code,
            "{request}"
        );
    }
    assert!(consume(&node, "invoices").await.is_empty());
    // The message is still this consumer's.
    committed(&node, &json!({ "settle": [settle("orders", &order)] })).await;
    node.shutdown().await;
}

/// UC: UC-TRX-006
/// UC: UC-TRX-026
#[tokio::test]
async fn a_message_that_is_no_longer_the_consumers_aborts_and_the_others_go_back() {
    let node = TestNode::single().await;
    for name in ["orders", "invoices"] {
        queue(&node, name).await;
    }
    publish(&node, "orders", &json!(1)).await;
    let lost = received(&node, "orders").await;
    node.clock.advance(Duration::from_secs(31));
    // Delivered to somebody else.
    let again = received(&node, "orders").await;
    publish(&node, "orders", &json!(2)).await;
    let mine = received(&node, "orders").await;
    let id = new_id(&node);
    let request = json!({
        "id": id,
        "settle": [settle("orders", &mine), settle("orders", &lost)],
        "publish": [{ "topic": "invoices", "body": 1 }],
    });
    for _ in 0..2 {
        let response = transact(&node, &request).await;
        assert_eq!(response.status(), 409);
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], "transaction.aborted");
        assert_eq!(body["details"][0]["field"], "settle[1]");
        assert_eq!(body["details"][0]["code"], "message.stale-receipt");
    }
    let asked = node.client_get(&format!("/transactions/{id}")).await;
    let asked: Value = asked.json().await.unwrap();
    assert_eq!(asked["status"], "aborted");
    // What it would have done, for whoever looks for the item that did not pass.
    assert_eq!(asked["settle"][1]["id"], lost["id"]);
    assert_eq!(asked["publish"], json!([{ "topic": "invoices" }]));
    assert_eq!(asked["results"], json!([]));
    assert!(consume(&node, "invoices").await.is_empty());
    // Both receipts are still good, on their own.
    committed(
        &node,
        &json!({ "settle": [settle("orders", &mine), settle("orders", &again)] }),
    )
    .await;
    // The `id` belongs to the other content.
    let other = json!({ "id": id, "publish": [{ "topic": "invoices", "body": 2 }] });
    let code = error_code(transact(&node, &other).await, 409).await;
    assert_eq!(code, "transaction.id-conflict");
    let nobody = node
        .client_get(&format!("/transactions/{}", new_id(&node)))
        .await;
    assert_eq!(error_code(nobody, 404).await, "transaction.not-found");
    node.shutdown().await;
}

/// UC: UC-TRX-007
#[tokio::test]
async fn a_message_can_be_given_back_or_sent_to_the_dead_letter() {
    let node = TestNode::single().await;
    create(&node, json!({ "name": "orders", "type": "queue" })).await;
    publish(&node, "orders", &json!("back")).await;
    let back = received(&node, "orders").await;
    publish(&node, "orders", &json!("bad")).await;
    let bad = received(&node, "orders").await;
    let mut settles = [settle("orders", &back), settle("orders", &bad)];
    settles[0]["action"] = json!("release");
    settles[1]["action"] = json!("deadLetter");
    committed(&node, &json!({ "settle": settles })).await;
    let again = received(&node, "orders").await;
    assert_eq!(again["id"], back["id"]);
    assert_ne!(again["receiptToken"], back["receiptToken"]);
    let dead = received(&node, "orders-dead-letter").await;
    assert_eq!(dead["body"], "bad");
    node.shutdown().await;
}

/// UC: UC-TRX-008
#[tokio::test]
async fn a_held_message_is_nobodys_until_its_transaction_is_known() {
    let node = TestNode::single().await;
    for name in ["orders", "invoices"] {
        queue(&node, name).await;
    }
    publish(&node, "orders", &json!(1)).await;
    let order = received(&node, "orders").await;
    // What a coordinator that was lost right after the hold leaves behind.
    let id = new_id(&node);
    let receipt = order["receiptToken"].as_str().unwrap();
    let held = HeldMessage {
        topic: "orders".into(),
        id: order["id"].as_str().unwrap().into(),
        token: held_token(&id, receipt),
    };
    let messages = replication_of(&node).messages.clone();
    let results = Queues::hold(messages.as_ref(), vec![held]).await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");

    // The consumer cannot ack it on its own any more.
    let ack = format!(
        "/topics/orders/messages/{}?receiptToken={receipt}",
        order["id"].as_str().unwrap()
    );
    let response = send(&node, Method::DELETE, &ack, "", &json!(null)).await;
    assert_eq!(error_code(response, 409).await, "message.stale-receipt");

    let log = events();
    let mark = log.cursor();
    node.clock.advance(Duration::from_secs(31));
    // The first delivery finds the message held and asks; the answer is that nobody decided the transaction.
    let again = received(&node, "orders").await;
    assert_eq!(again["id"], order["id"]);
    log.wait_after(mark, "taba.transaction.aborted", &[("transaction", &id)])
        .await;

    // The coordinator that was only slow finds it aborted.
    let late = json!({
        "id": id,
        "settle": [settle("orders", &order)],
        "publish": [{ "topic": "invoices", "body": 1 }],
    });
    let code = error_code(transact(&node, &late).await, 409).await;
    assert_eq!(code, "transaction.aborted");
    assert!(consume(&node, "invoices").await.is_empty());
    node.shutdown().await;
}

/// UC: UC-TRX-009
#[tokio::test]
async fn a_transaction_is_forgotten_after_its_retention() {
    let node = TestNode::single().await;
    queue(&node, "invoices").await;
    let id = new_id(&node);
    let request = json!({ "id": id, "publish": [{ "topic": "invoices", "body": 1 }] });
    committed(&node, &request).await;
    node.clock.advance(Duration::from_secs(3_600 + 61));
    common::cluster::eventually_async("the transaction is forgotten", || async {
        node.client_get(&format!("/transactions/{id}"))
            .await
            .status()
            == 404
    })
    .await;
    // It cannot commit a second time.
    let code = error_code(transact(&node, &request).await, 400).await;
    assert_eq!(code, "transaction.expired");
    assert_eq!(consume(&node, "invoices").await.len(), 1);
    node.shutdown().await;
}

const ROOT: &str = "raiz-raiz-raiz-raiz-raiz-raiz-raiz-0001";

fn with_auth() -> TestNodeBuilder {
    TestNode::builder()
        .env("TABA_AUTH_ENABLED", "true")
        .env("TABA_AUTH_ROOT_TOKEN", ROOT)
}

async fn token(node: &TestNode, permissions: &[&str], prefixes: &[&str]) -> String {
    let body = json!({ "name": "t", "permissions": permissions, "topicPrefixes": prefixes });
    let response = send(node, Method::POST, "/tokens", ROOT, &body).await;
    assert_eq!(response.status(), 201);
    response.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// UC: UC-TRX-010
#[tokio::test]
async fn the_permissions_are_the_ones_of_each_topic_and_only_the_sender_sees_the_outcome() {
    let node = with_auth().start().await;
    for name in ["a-in", "a-out", "b-out"] {
        let body = json!({ "name": name, "type": "queue" });
        let response = send(&node, Method::POST, "/topics", ROOT, &body).await;
        assert_eq!(response.status(), 201);
    }
    let publisher = token(&node, &["publish"], &["a-"]).await;
    let other = token(&node, &["publish", "consume"], &["b-"]).await;
    let ack = json!({ "topic": "a-in", "id": id::new_at(1), "receiptToken": "x" });
    let on = |topic: &str| json!({ "publish": [{ "topic": topic, "body": 1 }] });
    let refused = [
        (json!({ "settle": [ack] }), "auth.forbidden"),
        (on("b-out"), "auth.out-of-scope"),
    ];
    for (body, code) in refused {
        let response = send(&node, Method::POST, "/transactions", &publisher, &body).await;
        assert_eq!(error_code(response, 403).await, code);
    }
    let response = send(
        &node,
        Method::POST,
        "/transactions",
        &publisher,
        &on("a-out"),
    )
    .await;
    assert_eq!(response.status(), 200);
    let id = response.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/transactions/{id}");
    for (who, status) in [(publisher.as_str(), 200), (&other, 404), (ROOT, 200)] {
        let response = send(&node, Method::GET, &path, who, &json!(null)).await;
        assert_eq!(response.status(), status);
    }
    node.shutdown().await;
}

/// What a member of the group got from a stream.
async fn group_read(node: &TestNode, member: &str) -> Vec<Value> {
    let path = format!(
        "/topics/log/messages?consumerGroup=app&consumerId={member}&autoOffsetReset=earliest&maxMessages=10"
    );
    let response = node.client_get(&path).await;
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    body["messages"].as_array().unwrap().clone()
}

fn move_to(record: &Value, offset: u64) -> Value {
    json!({ "topic": "log", "partition": record["partition"], "consumerGroup": "app",
        "receiptToken": record["receiptToken"], "offset": offset })
}

async fn offset_of(node: &TestNode) -> Value {
    let response = node.client_get("/topics/log/partitions").await;
    let body: Value = response.json().await.unwrap();
    body["partitions"][0]["groups"]["app"]["committed"].clone()
}

/// UC: UC-TRX-022
/// UC: UC-TRX-026
#[tokio::test]
async fn a_transaction_moves_the_offsets_of_a_group_with_what_it_publishes() {
    let node = TestNode::single().await;
    create(
        &node,
        json!({ "name": "log", "type": "stream", "partitions": 1 }),
    )
    .await;
    queue(&node, "out").await;
    for n in 0..3 {
        publish(&node, "log", &json!({ "n": n })).await;
    }
    let records = group_read(&node, "a").await;
    assert_eq!(records.len(), 3);
    let request = json!({
        "id": new_id(&node),
        "offsets": [move_to(&records[1], 2)],
        "publish": [{ "topic": "out", "body": { "sum": 1 } }],
    });
    committed(&node, &request).await;
    committed(&node, &request).await;
    assert_eq!(offset_of(&node).await, 2);
    assert_eq!(consume(&node, "out").await.len(), 1);
    let path = format!("/transactions/{}", request["id"].as_str().unwrap());
    let asked: Value = node.client_get(&path).await.json().await.unwrap();
    assert_eq!(
        asked["offsets"],
        json!([{ "topic": "log", "partition": 0, "consumerGroup": "app", "offset": 2 }])
    );

    // The member left: its lease is no longer the group's, and nothing of the transaction happens.
    let left = node
        .client
        .delete(node.client_url("/topics/log/leases/a?consumerGroup=app"))
        .send()
        .await
        .unwrap();
    assert!(left.status().is_success(), "{}", left.status());
    let again = group_read(&node, "b").await;
    assert_eq!(again.len(), 1, "from the committed offset on");
    let late = json!({
        "offsets": [move_to(&records[2], 3)],
        "publish": [{ "topic": "out", "body": { "sum": 2 } }],
    });
    let refused = transact(&node, &late).await;
    assert_eq!(refused.status(), 409);
    let body: Value = refused.json().await.unwrap();
    assert_eq!(body["code"], "transaction.aborted");
    assert_eq!(body["details"][0]["field"], "offsets[0]");
    assert_eq!(body["details"][0]["code"], "message.stale-receipt");
    assert_eq!(offset_of(&node).await, 2);
    assert!(consume(&node, "out").await.is_empty());

    // What does not apply is refused before anything.
    for (offsets, status, code) in [
        (
            json!([move_to(&again[0], 3), move_to(&again[0], 3)]),
            400,
            "validation.failed",
        ),
        (
            json!([{ "topic": "out", "partition": 0, "consumerGroup": "app",
            "receiptToken": again[0]["receiptToken"], "offset": 1 }]),
            409,
            "topic.wrong-type",
        ),
        (
            json!([{ "topic": "log", "partition": 0, "consumerGroup": "other",
            "receiptToken": again[0]["receiptToken"], "offset": 1 }]),
            400,
            "validation.failed",
        ),
        (
            json!([{ "topic": "log", "partition": 9, "consumerGroup": "app",
            "receiptToken": again[0]["receiptToken"], "offset": 1 }]),
            400,
            "validation.out-of-range",
        ),
    ] {
        let response = transact(&node, &json!({ "offsets": offsets })).await;
        assert_eq!(error_code(response, status).await, code, "{offsets}");
    }
    node.shutdown().await;
}

/// What `GET /transactions` lists.
async fn listed(node: &TestNode, query: &str) -> Vec<Value> {
    let response = node.client_get(&format!("/transactions{query}")).await;
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    body["items"].as_array().unwrap().clone()
}

/// UC: UC-TRX-025
#[tokio::test]
async fn the_last_transactions_are_listed_the_newest_first_with_how_each_one_ended() {
    let node = TestNode::single().await;
    assert!(listed(&node, "").await.is_empty(), "nobody used one");
    for name in ["orders", "invoices"] {
        queue(&node, name).await;
    }
    publish(&node, "orders", &json!(1)).await;
    let order = received(&node, "orders").await;
    let done = new_id(&node);
    committed(
        &node,
        &json!({
            "id": done,
            "settle": [settle("orders", &order)],
            "publish": [{ "topic": "invoices", "body": 1 }, { "topic": "invoices", "body": 2 }],
        }),
    )
    .await;
    node.clock.advance(Duration::from_secs(1));
    let refused = new_id(&node);
    let request = json!({ "id": refused, "settle": [settle("orders", &order)] });
    assert_eq!(transact(&node, &request).await.status(), 409);

    let found = listed(&node, "").await;
    let ids: Vec<&Value> = found.iter().map(|t| &t["id"]).collect();
    assert_eq!(ids, [refused.as_str(), done.as_str()]);
    assert_eq!(found[0]["status"], "aborted");
    assert_eq!(found[0]["topics"], json!(["orders"]), "what it asked for");
    assert_eq!(
        (&found[0]["settled"], &found[0]["published"]),
        (&json!(1), &json!(0))
    );
    assert!(found[0]["reason"].as_str().unwrap().starts_with("message."));
    let mut last = found[1].clone();
    assert!(last.as_object_mut().unwrap().remove("startedAt").is_some());
    assert_eq!(
        last,
        json!({
            "id": done, "origin": "native", "status": "committed",
            "topics": ["invoices", "orders"], "settled": 1, "published": 2,
        })
    );
    assert_eq!(listed(&node, "?limit=1").await, found[..1]);
    for limit in ["0", "201"] {
        let response = node
            .client_get(&format!("/transactions?limit={limit}"))
            .await;
        assert_eq!(error_code(response, 400).await, "validation.out-of-range");
    }
    node.shutdown().await;
}

/// UC: UC-TRX-025
#[tokio::test]
async fn only_an_admin_lists_the_transactions_of_everybody() {
    let node = with_auth().start().await;
    let client = token(&node, &["publish", "consume"], &[]).await;
    let refused = send(&node, Method::GET, "/transactions", &client, &json!(null)).await;
    assert_eq!(error_code(refused, 403).await, "auth.forbidden");
    let response = send(&node, Method::GET, "/transactions", ROOT, &json!(null)).await;
    assert_eq!(response.status(), 200);
    node.shutdown().await;
}
