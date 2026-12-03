use super::*;
use crate::gateway::amqp::codec::Field;

fn plain(content_type: Option<&str>) -> Properties {
    Properties {
        content_type: content_type.map(str::to_owned),
        ..Properties::default()
    }
}

/// UC: UC-GTW-036
#[test]
fn a_plain_message_of_the_default_exchange_is_stored_as_it_is() {
    let s = to_taba(&plain(Some("text/plain")), b"hello".to_vec(), "", "q");
    assert_eq!(
        s,
        Stored {
            body: b"hello".to_vec(),
            content_type: "text/plain".into()
        }
    );
    assert_eq!(from_taba(&s).properties, plain(Some("text/plain")));

    // No content_type: the body as it is, and none comes back.
    let s = to_taba(&plain(None), "café".as_bytes().to_vec(), "", "q");
    assert_eq!(s.content_type, "text/plain; amqp=none");
    let back = from_taba(&s);
    assert_eq!(
        (back.properties.content_type, back.body),
        (None, "café".as_bytes().to_vec())
    );
    let s = to_taba(&plain(None), vec![0, 0xff], "", "q");
    assert_eq!(s.content_type, "application/octet-stream; amqp=none");
    assert_eq!(from_taba(&s).body, vec![0, 0xff]);

    // A content_type Taba would refuse for this body goes in the envelope instead.
    let s = to_taba(
        &plain(Some("application/json")),
        b"not json".to_vec(),
        "",
        "q",
    );
    assert!(String::from_utf8_lossy(&s.body).contains(MARK));
    let back = from_taba(&s);
    assert_eq!(
        (back.properties, back.body),
        (plain(Some("application/json")), b"not json".to_vec())
    );
}

/// UC: UC-GTW-036
#[test]
fn properties_headers_exchange_and_key_come_back_exactly() {
    let properties = Properties {
        content_type: Some("application/json".into()),
        content_encoding: Some("utf-8".into()),
        headers: Some(Table::from([
            ("s".into(), Field::string("café")),
            ("i".into(), Field::I32(42)),
            ("l".into(), Field::I64(9_000_000_000)),
            ("f".into(), Field::F64(1.5)),
            ("raw".into(), Field::LongString(vec![0xff])),
            ("bin".into(), Field::Bytes(vec![0, 1, 2])),
            ("t".into(), Field::Timestamp(1_700_000_001)),
            (
                "arr".into(),
                Field::Array(vec![Field::I32(1), Field::string("x")]),
            ),
            (
                "tab".into(),
                Field::Table(Table::from([("k".into(), Field::string("v"))])),
            ),
            ("dec".into(), Field::Decimal { scale: 2, value: 5 }),
            ("v".into(), Field::Void),
        ])),
        delivery_mode: Some(2),
        priority: Some(3),
        correlation_id: Some("c".into()),
        reply_to: Some("r".into()),
        expiration: Some("60000".into()),
        message_id: Some("m".into()),
        timestamp: Some(1_700_000_000),
        kind: Some("t".into()),
        user_id: Some("u".into()),
        app_id: Some("a".into()),
        cluster_id: None,
    };
    let body = vec![0u8, 159, 146, 150];
    let s = to_taba(&properties, body.clone(), "orders", "orders.eu");
    assert_eq!(s.content_type, "application/json");
    let back = from_taba(&s);
    assert_eq!(back.properties, properties);
    assert_eq!(back.body, body);
    assert_eq!(back.exchange.as_deref(), Some("orders"));
    assert_eq!(back.routing_key.as_deref(), Some("orders.eu"));
}

/// UC: UC-MSG-029
#[test]
fn the_x_death_and_the_expiration_follow_rabbitmq() {
    let Field::Array(entries) = x_death("max-deliveries", "src", 10, "src") else {
        panic!()
    };
    let Field::Table(entry) = &entries[0] else {
        panic!()
    };
    assert_eq!(entry["reason"].as_str(), Some("delivery_limit"));
    assert_eq!(entry["queue"].as_str(), Some("src"));
    assert_eq!(entry["count"].as_i64(), Some(1));
    let p = Properties {
        expiration: Some("1000".into()),
        ..Properties::default()
    };
    assert!(!expired(&p, 5_000, 5_999));
    assert!(expired(&p, 5_000, 6_000));
    assert!(!expired(&Properties::default(), 0, u64::MAX));
}
