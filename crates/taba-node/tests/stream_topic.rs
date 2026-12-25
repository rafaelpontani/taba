//! A `stream` topic over the client API of a real node (doc 53): created like any topic, published and read through
//! the same message routes (one record, a batch of items, RecordBatch v2 bytes), read by partition and offset or by a
//! consumer group whose ack moves its committed offset, and reached by a distributor.

mod common;

use common::{TestNode, error_code};
use reqwest::Response;
use serde_json::{Value, json};
use taba_node::storage::log::batch::{self, NewRecord, Producer};

const BATCH: &str = "application/vnd.taba.batch";

async fn create(node: &TestNode, body: Value) -> Response {
    node.client
        .post(node.client_url("/topics"))
        .json(&body)
        .send()
        .await
        .unwrap()
}

async fn stream(node: &TestNode, name: &str, partitions: u32) {
    let response = create(
        node,
        json!({ "name": name, "type": "stream", "partitions": partitions }),
    )
    .await;
    assert_eq!(response.status(), 201);
}

async fn publish(node: &TestNode, topic: &str, query: &str, body: &str) -> Response {
    node.client
        .post(node.client_url(&format!("/topics/{topic}/messages{query}")))
        .header("content-type", "application/json")
        .body(body.to_owned())
        .send()
        .await
        .unwrap()
}

async fn published(node: &TestNode, topic: &str, query: &str, body: &str) -> Value {
    let response = publish(node, topic, query, body).await;
    assert_eq!(response.status(), 201);
    response.json().await.unwrap()
}

async fn read(node: &TestNode, topic: &str, query: &str) -> Value {
    let response = node
        .client_get(&format!("/topics/{topic}/messages{query}"))
        .await;
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

fn bodies(page: &Value) -> Vec<Value> {
    page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["body"].clone())
        .collect()
}

/// UC: UC-LOG-016
#[tokio::test]
async fn a_stream_is_created_with_its_partitions_which_only_grow() {
    let node = TestNode::single().await;
    stream(&node, "events", 3).await;

    let topic: Value = node
        .client_get("/topics/events")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(topic["type"], "stream");
    assert_eq!(topic["partitions"], 3);

    // Fewer partitions would move the keys: refused.
    let response = node
        .client
        .patch(node.client_url("/topics/events"))
        .json(&json!({ "partitions": 2 }))
        .send()
        .await
        .unwrap();
    error_code(response, 400).await;
    let response = node
        .client
        .patch(node.client_url("/topics/events"))
        .json(&json!({ "partitions": 4 }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);

    // Partitions are a stream's only: a queue with them is refused, and a queue is unchanged.
    let response = create(
        &node,
        json!({ "name": "orders", "type": "queue", "partitions": 2 }),
    )
    .await;
    assert_eq!(response.status(), 400);

    let partitions: Value = node
        .client_get("/topics/events/partitions")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(partitions["partitions"].as_array().unwrap().len(), 4);
}

/// UC: UC-LOG-017
#[tokio::test]
async fn a_record_is_published_and_read_back_by_partition_and_offset() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;

    let first = published(&node, "events", "", r#"{"n":1}"#).await;
    assert_eq!(first["partition"], 0);
    assert_eq!(first["offset"], 0);
    let second = published(
        &node,
        "events",
        "?headers=%7B%22trace%22%3A%22abc%22%7D",
        r#"{"n":2}"#,
    )
    .await;
    assert_eq!(second["offset"], 1);

    let page = read(&node, "events", "?offset=0").await;
    assert_eq!(bodies(&page), vec![json!({"n":1}), json!({"n":2})]);
    assert_eq!(page["nextOffset"], 2);
    let messages = page["messages"].as_array().unwrap();
    assert_eq!(messages[0]["id"], first["id"]);
    assert_eq!(messages[1]["headers"]["trace"], "abc");
    // A plain read deletes nothing: the same records again.
    assert_eq!(
        bodies(&read(&node, "events", "?offset=1").await),
        vec![json!({"n":2})]
    );
    // `from=latest` starts after the last one.
    assert!(bodies(&read(&node, "events", "?from=latest").await).is_empty());

    // Queue parameters that make no sense on a stream are refused.
    let response = publish(&node, "events", "?delaySeconds=5", "{}").await;
    error_code(response, 400).await;
}

/// UC: UC-LOG-018
#[tokio::test]
async fn the_same_group_id_always_lands_on_the_same_partition() {
    let node = TestNode::single().await;
    stream(&node, "events", 8).await;

    let first = published(&node, "events", "?groupId=customer-42", "1").await;
    for _ in 0..5 {
        let next = published(&node, "events", "?groupId=customer-42", "2").await;
        assert_eq!(next["partition"], first["partition"]);
    }
    // A stream with more than one partition is read with `partition`.
    let response = node.client_get("/topics/events/messages?offset=0").await;
    error_code(response, 400).await;
    let partition = first["partition"].as_u64().unwrap();
    let page = read(&node, "events", &format!("?partition={partition}&offset=0")).await;
    assert_eq!(page["messages"].as_array().unwrap().len(), 6);
    assert_eq!(page["messages"][0]["groupId"], "customer-42");
}

/// UC: UC-LOG-019
#[tokio::test]
async fn acks_none_answers_202_and_an_unknown_acks_is_refused() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;

    let response = publish(&node, "events", "?acks=none", "1").await;
    assert_eq!(response.status(), 202);
    let response = publish(&node, "events", "?acks=leader", "2").await;
    assert_eq!(response.status(), 201);
    let response = publish(&node, "events", "?acks=all", "3").await;
    error_code(response, 400).await;

    assert_eq!(
        bodies(&read(&node, "events", "?offset=0").await),
        vec![json!(1), json!(2)]
    );
}

/// UC: UC-LOG-020
#[tokio::test]
async fn a_batch_of_items_is_published_with_one_result_per_item() {
    let node = TestNode::single().await;
    stream(&node, "events", 2).await;

    let response = node
        .client
        .post(node.client_url("/topics/events/messages/batch"))
        .json(&json!({ "messages": [
            { "body": {"n": 1}, "partition": 0 },
            { "body": {"n": 2}, "partition": 1 },
            { "body": {"n": 3}, "partition": 0, "headers": { "k": "v" } },
            { "body": {"n": 4}, "partition": 9 },
        ]}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let results: Value = response.json().await.unwrap();
    let results = results["results"].as_array().unwrap();
    assert_eq!(results.len(), 4);
    assert_eq!(results[0]["status"], 201);
    assert_eq!(results[0]["offset"], 0);
    assert_eq!(results[2]["offset"], 1);
    assert_eq!(results[1]["partition"], 1);
    assert_eq!(results[3]["status"], 400);

    let page = read(&node, "events", "?partition=0&offset=0").await;
    assert_eq!(bodies(&page), vec![json!({"n":1}), json!({"n":3})]);
}

fn record_batch(values: &[&str], producer: Option<Producer>) -> Vec<u8> {
    let records: Vec<NewRecord<'_>> = values
        .iter()
        .map(|v| NewRecord {
            timestamp: 1_700_000_000_000,
            key: None,
            value: Some(v.as_bytes()),
            headers: Vec::new(),
        })
        .collect();
    batch::encode(&records, producer)
}

/// UC: UC-LOG-021
#[tokio::test]
async fn record_batch_bytes_are_published_and_read_as_they_are() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;

    let response = node
        .client
        .post(node.client_url("/topics/events/messages"))
        .header("content-type", BATCH)
        .body(record_batch(&["a", "b", "c"], None))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["offsets"], json!([{ "base": 0, "last": 2 }]));

    let response = node
        .client
        .get(node.client_url("/topics/events/messages?offset=0"))
        .header("accept", BATCH)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], BATCH);
    assert_eq!(response.headers()["taba-next-offset"], "3");
    let bytes = response.bytes().await.unwrap();
    let (_, stored) = batch::Batches::new(&bytes).next().unwrap().unwrap();
    let values: Vec<Vec<u8>> = batch::Records::of_batch(stored)
        .map(|r| r.unwrap().value.unwrap().to_vec())
        .collect();
    assert_eq!(values, vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]);

    // The same records as JSON: an opaque body is base64.
    let page = read(&node, "events", "?offset=0").await;
    assert_eq!(page["messages"].as_array().unwrap().len(), 3);

    // Bytes that are not a batch are refused whole.
    let response = node
        .client
        .post(node.client_url("/topics/events/messages"))
        .header("content-type", BATCH)
        .body(vec![1, 2, 3])
        .send()
        .await
        .unwrap();
    error_code(response, 400).await;
}

async fn group_read(node: &TestNode, member: &str) -> Value {
    read(
        node,
        "events",
        &format!(
            "?consumerGroup=billing&consumerId={member}&autoOffsetReset=earliest&maxMessages=2"
        ),
    )
    .await
}

async fn ack(node: &TestNode, message: &Value) -> Response {
    let id = message["id"].as_str().unwrap();
    let token = message["receiptToken"].as_str().unwrap();
    node.client
        .delete(node.client_url(&format!(
            "/topics/events/messages/{id}?receiptToken={token}"
        )))
        .send()
        .await
        .unwrap()
}

/// UC: UC-LOG-022
#[tokio::test]
async fn a_consumer_group_reads_and_its_ack_moves_the_committed_offset() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;
    for n in 0..5 {
        published(&node, "events", "", &n.to_string()).await;
    }

    let page = group_read(&node, "a").await;
    assert_eq!(bodies(&page), vec![json!(0), json!(1)]);
    // The member keeps its cursor: the next read continues.
    let next = group_read(&node, "a").await;
    assert_eq!(bodies(&next), vec![json!(2), json!(3)]);
    // The ack of the second record confirms the first too (cumulative).
    let response = ack(&node, &next["messages"][0]).await;
    assert_eq!(response.status(), 204);

    let partitions: Value = node
        .client_get("/topics/events/partitions")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        partitions["partitions"][0]["groups"]["billing"]["committed"],
        3
    );
    assert_eq!(partitions["partitions"][0]["groups"]["billing"]["lag"], 2);

    // The member leaves: another one starts at the committed offset, and the old receipt is stale.
    let response = node
        .client
        .delete(node.client_url("/topics/events/leases/a?consumerGroup=billing"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 204);
    let other = group_read(&node, "b").await;
    assert_eq!(bodies(&other), vec![json!(3), json!(4)]);
    let response = ack(&node, &next["messages"][1]).await;
    error_code(response, 409).await;
}

/// UC: UC-LOG-023
#[tokio::test]
async fn a_group_is_moved_to_earliest_or_to_an_offset() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;
    for n in 0..4 {
        published(&node, "events", "", &n.to_string()).await;
    }
    let page = group_read(&node, "a").await;
    let response = ack(&node, &page["messages"][1]).await;
    assert_eq!(response.status(), 204);

    let reset = |body: Value| {
        node.client
            .put(node.client_url("/topics/events/offsets"))
            .json(&body)
            .send()
    };
    let response = reset(json!({ "consumerGroup": "billing", "offsets": { "0": 1 } }))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let moved: Value = response.json().await.unwrap();
    assert_eq!(moved["offsets"]["0"], 1);
    // The lease ended: the member reads from the new position.
    assert_eq!(
        bodies(&group_read(&node, "a").await),
        vec![json!(1), json!(2)]
    );

    let response = reset(json!({ "consumerGroup": "billing", "to": "earliest" }))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        bodies(&group_read(&node, "a").await),
        vec![json!(0), json!(1)]
    );
}

/// UC: UC-LOG-024
#[tokio::test]
async fn a_distributor_puts_a_copy_in_a_stream_target() {
    let node = TestNode::single().await;
    stream(&node, "audit", 1).await;
    let response = create(&node, json!({ "name": "orders", "type": "queue" })).await;
    assert_eq!(response.status(), 201);
    let response = create(&node, json!({ "name": "fanout", "type": "distributor" })).await;
    assert_eq!(response.status(), 201);
    for queue in ["orders", "audit"] {
        let response = node
            .client
            .post(node.client_url("/topics/fanout/targets"))
            .json(&json!({ "queue": queue }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
    }

    let response = publish(&node, "fanout", "", r#"{"order":7}"#).await;
    assert_eq!(response.status(), 200);
    let outcome: Value = response.json().await.unwrap();
    assert_eq!(outcome["matched"], 2);
    let topics: Vec<&str> = outcome["deliveries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["topic"].as_str().unwrap())
        .collect();
    assert!(topics.contains(&"orders") && topics.contains(&"audit"));

    assert_eq!(
        bodies(&read(&node, "audit", "?offset=0").await),
        vec![json!({"order":7})]
    );
    let queue = read(&node, "orders", "").await;
    assert_eq!(bodies(&queue), vec![json!({"order":7})]);
}

async fn target(node: &TestNode, distributor: &str, destination: &str) {
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{distributor}/targets")))
        .json(&json!({ "queue": destination }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
}

async fn publish_in_batch(node: &TestNode, topic: &str, bodies: &[i64]) -> Vec<Value> {
    let messages: Vec<Value> = bodies.iter().map(|b| json!({ "body": b })).collect();
    let response = node
        .client
        .post(node.client_url(&format!("/topics/{topic}/messages/batch")))
        .json(&json!({ "messages": messages }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let outcome: Value = response.json().await.unwrap();
    outcome["results"].as_array().unwrap().clone()
}

/// UC: UC-LOG-024
#[tokio::test]
async fn a_batch_on_a_distributor_puts_its_copies_in_a_stream_target_in_order() {
    let node = TestNode::single().await;
    stream(&node, "audit", 1).await;
    for definition in [
        json!({ "name": "orders", "type": "queue" }),
        json!({ "name": "fanout", "type": "distributor" }),
        json!({ "name": "only-stream", "type": "distributor" }),
    ] {
        assert_eq!(create(&node, definition).await.status(), 201);
    }
    target(&node, "fanout", "orders").await;
    target(&node, "fanout", "audit").await;
    target(&node, "only-stream", "audit").await;

    for result in publish_in_batch(&node, "fanout", &[1, 2, 3]).await {
        assert_eq!(result["status"], 200, "{result}");
        assert_eq!(result["matched"], 2, "{result}");
    }
    for result in publish_in_batch(&node, "only-stream", &[4, 5]).await {
        assert_eq!(result["matched"], 1, "{result}");
    }

    assert_eq!(
        bodies(&read(&node, "audit", "?offset=0").await),
        vec![json!(1), json!(2), json!(3), json!(4), json!(5)]
    );
    let queue = read(&node, "orders", "?maxMessages=10").await;
    assert_eq!(bodies(&queue).len(), 3);
}

/// A distributor with a prefix that reaches one queue and an explicit target to another: a batch reaches both, as the
/// single publication does.
/// UC: UC-LOG-024
#[tokio::test]
async fn a_batch_on_a_distributor_reaches_the_targets_besides_its_only_prefix_queue() {
    let node = TestNode::single().await;
    for definition in [
        json!({ "name": "ev-first", "type": "queue" }),
        json!({ "name": "second", "type": "queue" }),
        json!({ "name": "both", "type": "distributor", "prefixes": ["ev-"] }),
    ] {
        assert_eq!(create(&node, definition).await.status(), 201);
    }
    target(&node, "both", "second").await;

    for result in publish_in_batch(&node, "both", &[1, 2]).await {
        assert_eq!(result["matched"], 2, "{result}");
    }
    for queue in ["ev-first", "second"] {
        assert_eq!(
            bodies(&read(&node, queue, "?maxMessages=10").await).len(),
            2,
            "{queue}"
        );
    }
}

/// UC: UC-LOG-025
#[tokio::test]
async fn an_idempotent_producer_s_repeated_batch_is_a_duplicate() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;

    let response = node
        .client
        .post(node.client_url("/topics/events/producers"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let producer: Value = response.json().await.unwrap();
    let id = producer["producerId"].as_i64().unwrap();
    let send = || {
        node.client
            .post(node.client_url("/topics/events/messages"))
            .header("content-type", BATCH)
            .body(record_batch(
                &["x", "y"],
                Some(Producer {
                    id,
                    epoch: 0,
                    base_sequence: 0,
                }),
            ))
            .send()
    };
    let first = send().await.unwrap();
    assert_eq!(first.status(), 201);
    let again = send().await.unwrap();
    assert_eq!(again.status(), 200);
    let again: Value = again.json().await.unwrap();
    assert_eq!(again["duplicate"], true);
    assert_eq!(again["offsets"], json!([{ "base": 0, "last": 1 }]));

    assert_eq!(
        read(&node, "events", "?offset=0").await["messages"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

/// UC: UC-LOG-026
#[tokio::test]
async fn an_offset_outside_the_log_is_416_with_its_limits() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;
    published(&node, "events", "", "1").await;

    let response = node.client_get("/topics/events/messages?offset=10").await;
    assert_eq!(response.status(), 416);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["code"], "stream.offset-out-of-range");

    // A queue is not a stream: its routes answer as before.
    let response = node.client_get("/topics/events/partitions").await;
    assert_eq!(response.status(), 200);
    let response = create(&node, json!({ "name": "orders", "type": "queue" })).await;
    assert_eq!(response.status(), 201);
    let response = node.client_get("/topics/orders/partitions").await;
    error_code(response, 409).await;
}

/// UC: UC-LOG-036
#[tokio::test]
async fn the_metrics_show_the_partition_ends_and_each_group_s_lag() {
    let node = TestNode::single().await;
    stream(&node, "events", 1).await;
    for n in 0..4 {
        published(&node, "events", "", &n.to_string()).await;
    }
    let page = group_read(&node, "a").await;
    assert_eq!(ack(&node, &page["messages"][0]).await.status(), 204);

    let text = node.metrics().await;
    let labels = "messaging_destination_name=\"events\",messaging_destination_partition_id=\"0\"";
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("taba_stream"))
        .collect();
    assert_eq!(
        common::series(&text, &format!("taba_stream_partition_end{{{labels}}}")),
        Some(4.0),
        "{lines:?}"
    );
    assert_eq!(
        common::series(
            &text,
            &format!("taba_stream_partition_committed{{{labels}}}")
        ),
        Some(4.0)
    );
    assert_eq!(
        common::series(
            &text,
            &format!("taba_stream_group_lag{{messaging_consumer_group_name=\"billing\",{labels}}}")
        ),
        Some(3.0),
        "{lines:?}"
    );
}

/// UC: UC-LOG-037
#[tokio::test]
async fn delete_if_empty_keeps_a_stream_that_retains_records() {
    let node = TestNode::single().await;
    stream(&node, "events", 2).await;
    stream(&node, "empty", 2).await;
    published(&node, "events", "?partition=1", "{\"n\":1}").await;
    let delete = |name: &'static str| {
        let node = &node;
        async move {
            node.client
                .delete(node.client_url(&format!("/topics/{name}?ifEmpty=true")))
                .send()
                .await
                .unwrap()
        }
    };
    assert_eq!(
        error_code(delete("events").await, 409).await,
        "topic.not-empty"
    );
    let kept = read(&node, "events", "?partition=1&offset=0").await;
    assert_eq!(bodies(&kept), vec![json!({"n":1})]);
    assert_eq!(delete("empty").await.status(), 204);
    assert_eq!(node.client_get("/topics/empty").await.status(), 404);
}

/// UC: UC-LOG-037
#[tokio::test]
async fn put_with_recreate_if_empty_keeps_a_stream_that_retains_records() {
    let node = TestNode::single().await;
    stream(&node, "events", 2).await;
    stream(&node, "empty", 2).await;
    published(&node, "events", "?partition=1", "{\"n\":1}").await;
    // Another cleanup policy only comes with a new stream.
    let put = |name: &'static str| {
        let node = &node;
        async move {
            node.client
                .put(node.client_url(&format!("/topics/{name}?recreate=if-empty")))
                .json(&json!({ "type": "stream", "partitions": 2, "cleanupPolicy": "compact" }))
                .send()
                .await
                .unwrap()
        }
    };
    assert_eq!(
        error_code(put("events").await, 409).await,
        "topic.not-empty"
    );
    let kept = read(&node, "events", "?partition=1&offset=0").await;
    assert_eq!(bodies(&kept), vec![json!({"n":1})]);
    let response = put("empty").await;
    assert_eq!(response.status(), 201);
    assert_eq!(response.headers()["taba-topic-recreated"], "true");
}

/// The records of partition 0 from the start, as (offset, key, body).
async fn all_of(node: &TestNode, topic: &str) -> Vec<(u64, String, Value)> {
    let mut offset = 0;
    let mut out = Vec::new();
    loop {
        let page = read(
            node,
            topic,
            &format!("?partition=0&offset={offset}&maxMessages=100"),
        )
        .await;
        let messages = page["messages"].as_array().unwrap();
        if messages.is_empty() {
            return out;
        }
        for message in messages {
            out.push((
                message["offset"].as_u64().unwrap(),
                message["groupId"].as_str().unwrap().to_owned(),
                message["body"].clone(),
            ));
        }
        offset = page["nextOffset"].as_u64().unwrap();
    }
}

/// UC: UC-LOG-046
#[tokio::test]
async fn a_compacted_stream_keeps_the_last_record_of_each_key() {
    let node = TestNode::builder()
        .env("TABA_STREAM_SEGMENT_MAX_BYTES", "4096")
        .env("TABA_STREAM_COMPACTION_INTERVAL", "100ms")
        .start()
        .await;
    let response = create(
        &node,
        json!({ "name": "profiles", "type": "stream", "cleanupPolicy": "compact" }),
    )
    .await;
    assert_eq!(response.status(), 201);

    // Without a key there is nothing to compact by.
    let response = publish(&node, "profiles", "", "1").await;
    assert_eq!(error_code(response, 400).await, "validation.required");

    for version in 0..30 {
        let key = ["ana", "bia", "caio"][version % 3];
        let body = json!({ "version": version, "text": "x".repeat(400) }).to_string();
        published(&node, "profiles", &format!("?groupId={key}"), &body).await;
    }
    // A tombstone removes a key; it has no body.
    let response = publish(&node, "profiles", "?groupId=bia&tombstone=true", "").await;
    assert_eq!(response.status(), 201);
    // Enough after it for its segment to close.
    for version in 30..45 {
        let body = json!({ "version": version, "text": "x".repeat(400) }).to_string();
        published(&node, "profiles", "?groupId=duda", &body).await;
    }

    common::cluster::eventually_async("the old versions to be compacted away", || async {
        all_of(&node, "profiles").await.len() < 20
    })
    .await;
    let records = all_of(&node, "profiles").await;
    let last = |key: &str| {
        records
            .iter()
            .rfind(|(_, k, _)| k == key)
            .map(|(offset, _, body)| (*offset, body["version"].as_u64()))
    };
    // Offsets are kept: the newest of each key is where it was written.
    assert_eq!(last("ana"), Some((27, Some(27))));
    assert_eq!(last("caio"), Some((29, Some(29))));
    assert_eq!(
        last("bia"),
        Some((30, None)),
        "the tombstone stays for a while"
    );
    assert_eq!(last("duda"), Some((45, Some(44))));

    // A consumer group reads past what compaction removed.
    let page = read(
        &node,
        "profiles",
        "?consumerGroup=g&consumerId=a&autoOffsetReset=earliest&maxMessages=3",
    )
    .await;
    assert_eq!(page["messages"].as_array().unwrap().len(), 3, "{page}");
    node.shutdown().await;
}

/// UC: UC-LOG-047
#[tokio::test]
async fn the_cleanup_policy_and_the_tiered_fields_are_checked() {
    let node = TestNode::single().await;
    // Tiered storage needs the backup.
    let response = create(
        &node,
        json!({ "name": "events", "type": "stream", "localTtl": 60 }),
    )
    .await;
    assert_eq!(error_code(response, 422).await, "backup.not-configured");
    let response = create(
        &node,
        json!({ "name": "orders", "type": "queue", "cleanupPolicy": "compact" }),
    )
    .await;
    assert_eq!(response.status(), 400);

    stream(&node, "events", 1).await;
    let topic: Value = node
        .client_get("/topics/events")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(topic["cleanupPolicy"], "delete");
    // It does not change.
    let response = node
        .client
        .patch(node.client_url("/topics/events"))
        .json(&json!({ "cleanupPolicy": "compact" }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        error_code(response, 400).await,
        "validation.immutable-field"
    );
    // A tombstone is a compacted stream's.
    let response = publish(&node, "events", "?groupId=a&tombstone=true", "").await;
    assert_eq!(response.status(), 400);
    node.shutdown().await;
}
