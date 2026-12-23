use super::super::stream::{Record, StreamMessage};
use super::*;
use crate::testing::{client, MockTransport};
use crate::transport::TransportError;
use crate::{Config, ConsumeOptions};

const DONE: &str = "{\"id\":\"t\",\"status\":\"committed\",\"results\":[\
    {\"topic\":\"invoices\",\"id\":\"m9\"},\
    {\"topic\":\"events\",\"deliveries\":[{\"topic\":\"log\",\"partition\":2,\"offset\":7}]}]}";

fn message(id: &str) -> Message {
    Message::parse(&format!(
        "{{\"id\":\"{id}\",\"body\":{{}},\"receiptToken\":\"rt_{id}\"}}"
    ))
    .unwrap()
}

fn record(partition: u32, offset: u64) -> StreamMessage {
    StreamMessage::parse(&format!(
        "{{\"id\":\"r\",\"body\":1,\"partition\":{partition},\"offset\":{offset},\"receiptToken\":\"g{offset}\"}}"
    ))
    .unwrap()
}

/// UC: UC-CNT-049
#[test]
fn a_transaction_is_one_call_with_everything_in_it() {
    let mock = MockTransport::new();
    mock.reply(200, &[], DONE);
    let client = client(Config::new("http://taba:8080"), &mock);
    let mut tx = client.transaction();
    assert!(tx.is_empty());
    tx.ack("orders", &message("m1"))
        .release("orders", &message("m2"))
        .dead_letter("orders", &message("m3"))
        .publish("invoices", &BatchMessage::text("a").group_id("g"))
        .publish_record("events", &Record::new("1").partition(2))
        .commit_offset("clicks", "billing", &record(0, 5))
        .commit_offset("clicks", "billing", &record(0, 3))
        .commit_offset("clicks", "billing", &record(1, 8));
    assert!(mock.seen().is_empty(), "nothing leaves before the commit");
    let result = tx.commit().unwrap();

    let seen = mock.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].request.method, "POST");
    assert_eq!(seen[0].request.target, "/transactions");
    let body: serde_json::Value = serde_json::from_str(&seen[0].body_text()).unwrap();
    let expected = serde_json::json!({
        "id": tx.id(),
        "settle": [
            { "topic": "orders", "id": "m1", "receiptToken": "rt_m1", "action": "ack" },
            { "topic": "orders", "id": "m2", "receiptToken": "rt_m2", "action": "release" },
            { "topic": "orders", "id": "m3", "receiptToken": "rt_m3", "action": "deadLetter" }
        ],
        "publish": [
            { "topic": "invoices", "body": "YQ==", "bodyEncoding": "base64",
              "contentType": "text/plain; charset=utf-8", "groupId": "g" },
            { "topic": "events", "body": "MQ==", "bodyEncoding": "base64", "partition": 2 }
        ],
        "offsets": [
            { "topic": "clicks", "partition": 0, "consumerGroup": "billing", "receiptToken": "g5", "offset": 6 },
            { "topic": "clicks", "partition": 1, "consumerGroup": "billing", "receiptToken": "g8", "offset": 9 }
        ]
    });
    assert_eq!(body, expected);

    assert_eq!(result.status, TransactionStatus::Committed);
    assert_eq!(result.results[0].id.as_deref(), Some("m9"));
    assert_eq!(result.results[1].deliveries[0].partition, Some(2));
    assert_eq!(result.results[1].deliveries[0].offset, Some(7));
}

/// UC: UC-CNT-049
#[test]
fn the_id_is_a_guid_v7_of_now_and_no_two_are_the_same() {
    let ids: std::collections::HashSet<String> = (0..1000).map(|_| new_id()).collect();
    assert_eq!(ids.len(), 1000);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    for id in ids {
        let parts: Vec<&str> = id.split('-').collect();
        let lengths: Vec<usize> = parts.iter().map(|p| p.len()).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
        assert!(parts[2].starts_with('7'), "{id}");
        assert!("89ab".contains(&parts[3][..1]), "{id}");
        let ms = u64::from_str_radix(&format!("{}{}", parts[0], parts[1]), 16).unwrap();
        assert!(now.as_millis() as u64 - ms < 60_000, "{id}");
    }
}

/// UC: UC-CNT-049
#[test]
fn a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content() {
    let mock = MockTransport::new();
    mock.reply(
        503,
        &[("Retry-After", "1")],
        "{\"code\":\"cluster.quorum-lost\"}",
    );
    mock.fail(TransportError::Io("reset".into()));
    mock.fail(TransportError::Timeout { sent: true });
    mock.reply(
        202,
        &[],
        "{\"id\":\"t\",\"status\":\"committing\",\"results\":[]}",
    );
    let client = client(
        Config {
            max_attempts: 3,
            ..Config::new("http://taba:8080")
        },
        &mock,
    );
    let mut tx = client.transaction();
    tx.publish_json("invoices", "{}");
    let result = tx.commit().unwrap();
    assert_eq!(result.status, TransactionStatus::Committing, "not an error");
    let seen = mock.seen();
    assert_eq!(seen.len(), 4);
    assert!(seen.iter().all(|s| s.request.body == seen[0].request.body));

    // The attempts end, and a refusal is not sent again.
    for _ in 0..3 {
        mock.fail(TransportError::Io("reset".into()));
    }
    assert_eq!(tx.commit().unwrap_err().code, "client.network");
    assert_eq!(mock.pending(), 0);
    mock.reply(
        409,
        &[],
        "{\"code\":\"transaction.aborted\",\"message\":\"m\"}",
    );
    assert_eq!(tx.commit().unwrap_err().code, "transaction.aborted");
    assert_eq!(mock.seen().len(), 8);
}

/// UC: UC-CNT-050
#[test]
fn a_handler_that_uses_the_transaction_acknowledges_in_it() {
    let mock = MockTransport::new();
    let one = |id: &str| {
        format!("{{\"messages\":[{{\"id\":\"{id}\",\"body\":{{}},\"receiptToken\":\"rt_{id}\"}}]}}")
    };
    let client = client(Config::new("http://taba:8080"), &mock);
    let options = ConsumeOptions::default();
    let calls = |mock: &MockTransport| -> Vec<String> {
        let seen = mock.seen();
        seen.iter().map(|s| s.request.method.clone()).collect()
    };

    mock.reply(200, &[], &one("m1"));
    mock.reply(200, &[], DONE);
    client
        .consume_with("orders", &options, |d| {
            d.transaction().publish_json("invoices", "{}");
            Ok(())
        })
        .unwrap();
    assert_eq!(calls(&mock), ["GET", "POST"], "no ack of its own");
    let body: serde_json::Value = serde_json::from_str(&mock.seen()[1].body_text()).unwrap();
    assert_eq!(body["settle"][0]["receiptToken"], "rt_m1");
    assert_eq!(body["publish"][0]["topic"], "invoices");

    // The message stays, and what was published goes out.
    mock.reply(200, &[], &one("m2"));
    mock.reply(200, &[], DONE);
    client
        .consume_with("orders", &options, |d| {
            d.transaction().publish_json("invoices", "{}");
            d.delete = false;
            Ok(())
        })
        .unwrap();
    let body: serde_json::Value = serde_json::from_str(&mock.seen()[3].body_text()).unwrap();
    assert_eq!(body["settle"], serde_json::json!([]));

    // An error publishes nothing, and an aborted transaction is an error of the call.
    mock.reply(200, &[], &one("m3"));
    client
        .consume_with("orders", &options, |d| {
            d.transaction().publish_json("invoices", "{}");
            Err("no".into())
        })
        .unwrap_err();
    assert_eq!(mock.seen().len(), 5);
    mock.reply(200, &[], &one("m4"));
    mock.reply(
        409,
        &[],
        "{\"code\":\"transaction.aborted\",\"message\":\"m\"}",
    );
    let error = client
        .consume_with("orders", &options, |d| {
            d.transaction().publish_json("invoices", "{}");
            Ok(())
        })
        .unwrap_err();
    assert!(error.to_string().contains("transaction.aborted"));
}
