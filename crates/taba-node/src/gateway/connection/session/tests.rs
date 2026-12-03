use serde_json::json;

use super::*;

fn delivery(topic: &str, id: &str) -> InFlight {
    InFlight {
        topic: topic.into(),
        id: id.into(),
        receipt: format!("r-{id}"),
        since: Instant::now(),
        subscription: None,
    }
}

/// UC: UC-GTW-033
#[test]
fn deliveries_are_numbered_and_taken_one_up_to_or_all() {
    let mut d = Deliveries::default();
    let numbers: Vec<u64> = ["a", "b", "c", "d"]
        .iter()
        .map(|id| d.add(delivery("q", id)))
        .collect();
    assert_eq!(numbers, [1, 2, 3, 4]);
    assert_eq!(d.take(2).unwrap().id, "b");
    assert!(d.take(2).is_none(), "settled twice");
    let up_to: Vec<String> = d.take_up_to(3).into_iter().map(|f| f.id).collect();
    assert_eq!(up_to, ["a", "c"]);
    assert_eq!(d.len(), 1);
    assert_eq!(d.next_number(), 5);
    assert_eq!(d.add(delivery("q", "e")), 6);
    assert_eq!(d.take_all().len(), 2);
    assert!(d.is_empty());
}

/// UC: UC-GTW-033
#[test]
fn each_settlement_is_one_batch_call_of_the_client_api() {
    let (a, b) = (delivery("q", "1"), delivery("q", "2"));
    let items = [&a, &b];
    let (path, body) = request("q", &items, Settle::Ack);
    assert_eq!(path, "/topics/q/messages/ack");
    assert_eq!(
        body["messages"][1],
        json!({"id": "2", "receiptToken": "r-2"})
    );
    let (path, body) = request("q", &items, Settle::Release);
    assert_eq!(path, "/topics/q/messages/visibility");
    assert_eq!(body["messages"][0]["visibilityTimeout"], 0);
    let (_, body) = request("q", &items, Settle::Renew(30));
    assert_eq!(body["messages"][0]["visibilityTimeout"], 30);
    let (path, body) = request("q", &items, Settle::DeadLetter("rejected"));
    assert_eq!(path, "/topics/q/messages/dead-letter");
    assert_eq!(body["reason"], "rejected");
}
