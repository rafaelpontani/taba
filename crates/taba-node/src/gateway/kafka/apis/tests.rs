use super::*;
use crate::gateway::kafka::codec::{Reader, Writer};
use crate::gateway::kafka::error;

/// UC: UC-GTW-042
#[test]
fn api_versions_lists_every_api_and_answers_an_unknown_version_in_v0() {
    for version in 0..=3 {
        let body = meta::api_versions(version);
        let mut r = Reader::new(&body);
        assert_eq!(r.i16().unwrap(), error::NONE);
        let flexible = version >= 3;
        let apis = r
            .array(flexible, |r| {
                let entry = (r.i16()?, r.i16()?, r.i16()?);
                r.tags_if(flexible)?;
                Ok(entry)
            })
            .unwrap();
        assert_eq!(apis, SUPPORTED.to_vec());
        if version >= 1 {
            assert_eq!(r.i32().unwrap(), 0);
        }
        r.tags_if(flexible).unwrap();
        assert_eq!(r.remaining(), 0, "v{version}");
    }
    let body = meta::api_versions(9);
    let mut r = Reader::new(&body);
    assert_eq!(r.i16().unwrap(), error::UNSUPPORTED_VERSION);
    assert_eq!(r.array_len(false).unwrap(), Some(SUPPORTED.len()));
}

/// UC: UC-GTW-042
#[test]
fn the_supported_versions_are_before_the_flexible_encoding() {
    assert!(supports(key::PRODUCE, 8));
    assert!(!supports(key::PRODUCE, 9));
    assert!(!supports(key::PRODUCE, 2));
    assert!(supports(key::FETCH, 11));
    assert!(!supports(key::FETCH, 12));
    assert!(!supports(99, 0));
    assert!(flexible(key::API_VERSIONS, 3));
    assert!(!flexible(key::METADATA, 8));
    assert_eq!(segment("orders.v1 x"), "orders.v1%20x");
}

/// UC: UC-GTW-047
#[test]
fn sasl_plain_takes_the_token_as_the_password() {
    assert_eq!(
        meta::plain_password(b"\0user\0secret"),
        Some("secret".into())
    );
    assert_eq!(
        meta::plain_password(b"authz\0user\0secret"),
        Some("secret".into())
    );
    assert_eq!(meta::plain_password(b"user\0secret"), None);
    assert_eq!(meta::plain_password(b"\0a\0b\0c"), None);

    let mut w = Writer::new();
    w.string("PLAIN", false);
    let (body, ok) = meta::sasl_handshake(&w.buf).unwrap();
    assert!(ok);
    assert_eq!(Reader::new(&body).i16().unwrap(), error::NONE);
    let mut w = Writer::new();
    w.string("SCRAM-SHA-256", false);
    let (body, ok) = meta::sasl_handshake(&w.buf).unwrap();
    assert!(!ok);
    assert_eq!(
        Reader::new(&body).i16().unwrap(),
        error::UNSUPPORTED_SASL_MECHANISM
    );

    let mut w = Writer::new();
    w.bytes(b"\0app\0good", false);
    let verify = |token: &str| (token == "good").then_some(Principal::Root);
    let (body, found) = meta::sasl_authenticate(1, &w.buf, verify).unwrap();
    assert_eq!(found.map(|(_, t)| t), Some("good".to_owned()));
    let mut r = Reader::new(&body);
    assert_eq!(r.i16().unwrap(), error::NONE);
    assert_eq!(r.nullable_string(false).unwrap(), None);
    let mut w = Writer::new();
    w.bytes(b"\0app\0bad", false);
    let (body, found) = meta::sasl_authenticate(1, &w.buf, verify).unwrap();
    assert!(found.is_none());
    assert_eq!(
        Reader::new(&body).i16().unwrap(),
        error::SASL_AUTHENTICATION_FAILED
    );
}

/// UC: UC-GTW-048
#[test]
fn a_kafka_topic_becomes_a_stream_with_the_configurations_taba_has() {
    let configs = vec![
        ("retention.ms".to_owned(), Some("90500".to_owned())),
        ("retention.bytes".to_owned(), Some("1048576".to_owned())),
        ("max.message.bytes".to_owned(), Some("2048".to_owned())),
        ("cleanup.policy".to_owned(), Some("delete".to_owned())),
        ("segment.ms".to_owned(), None),
    ];
    let body = admin::stream_body("orders", 6, &configs).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "name": "orders", "type": "stream", "partitions": 6,
            "ttl": 91, "maxBytes": 1048576, "maxMessageBytes": 2048
        })
    );
    // -1 partitions is the server default; -1 retention is "none".
    let body = admin::stream_body(
        "orders",
        -1,
        &[("retention.ms".to_owned(), Some("-1".to_owned()))],
    )
    .unwrap();
    assert_eq!(
        body,
        serde_json::json!({ "name": "orders", "type": "stream" })
    );
    assert_eq!(
        admin::stream_body("orders", 0, &[]).unwrap_err().0,
        error::INVALID_PARTITIONS
    );
    // A compacted topic has no retention by age or size; the tiered settings are kept on the others.
    let config = |k: &str, v: &str| (k.to_owned(), Some(v.to_owned()));
    let compacted = admin::stream_body(
        "state",
        1,
        &[
            config("retention.ms", "1000"),
            config("cleanup.policy", "compact"),
        ],
    )
    .unwrap();
    assert_eq!(
        compacted,
        serde_json::json!({ "name": "state", "type": "stream", "partitions": 1, "cleanupPolicy": "compact" })
    );
    let tiered = admin::stream_body(
        "old",
        1,
        &[
            config("cleanup.policy", "delete, compact"),
            config("local.retention.ms", "60000"),
            config("local.retention.bytes", "-2"),
        ],
    )
    .unwrap();
    assert_eq!(tiered["cleanupPolicy"], "compact,delete");
    assert_eq!(tiered["localTtl"], 60);
    assert!(tiered.get("localMaxBytes").is_none());
    assert_eq!(
        admin::stream_body("x", 1, &[config("cleanup.policy", "keep")])
            .unwrap_err()
            .0,
        error::INVALID_CONFIG
    );
    assert_eq!(
        admin::stream_body(
            "orders",
            1,
            &[("retention.ms".to_owned(), Some("x".to_owned()))]
        )
        .unwrap_err()
        .0,
        error::INVALID_CONFIG
    );
}

/// UC: UC-GTW-044
#[test]
fn list_offsets_by_time_finds_the_first_record_at_or_after_it() {
    use crate::engine::log::{JsonRecord, encode_json_records};
    let record = |n: u8| JsonRecord {
        body: vec![b'0' + n],
        content_type: None,
        group_id: None,
        headers: Vec::new(),
        tombstone: false,
    };
    // Two batches: offsets 0-1 at t=1000, offsets 2 at t=5000 (the primary writes the base offsets).
    let mut first = encode_json_records(&[record(1), record(2)], 1000);
    let mut second = encode_json_records(&[record(3)], 5000);
    second[0..8].copy_from_slice(&2i64.to_be_bytes());
    first.append(&mut second);
    assert_eq!(fetch::first_offset_at(&first, 0), 0);
    assert_eq!(fetch::first_offset_at(&first, 1000), 0);
    assert_eq!(fetch::first_offset_at(&first, 1001), 2);
    assert_eq!(fetch::first_offset_at(&first, 5001), -1);
}

/// A record batch whose `baseTimestamp` plus a record's delta does not fit in an `i64` (found by the
/// `gateway_kafka` fuzz target): the scan must not panic.
///
/// UC: UC-GTW-044
#[test]
fn a_timestamp_that_overflows_in_a_batch_does_not_panic_the_scan() {
    #[rustfmt::skip]
    let crash: &[u8] = &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x47, 0x47, 0x00, 0x00, 0x3c,
        0x02, 0x06, 0x00, 0x08, 0x00, 0x03, 0x00, 0x04, 0x00, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00,
        0xff, 0xff, 0x6e, 0x47, 0xb9, 0xb8, 0xb8, 0xb8, 0x47, 0x00, 0x03, 0x00, 0x47, 0x47, 0x47, 0x37,
        0x25, 0x37, 0x00, 0x00, 0xff, 0x7f, 0x7f, 0xdf, 0xff, 0xff, 0xff, 0xff, 0xff, 0x24, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x3d, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x47, 0x47, 0x00, 0x00, 0x3c, 0x02, 0x06, 0x00, 0x08,
        0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x7f, 0x11, 0x11, 0x11, 0x00, 0x00, 0xff, 0xff, 0x6e, 0x47,
        0xb9, 0xb8, 0xb8, 0xb8, 0x47, 0x00, 0x03, 0x00, 0x47, 0x47, 0x47, 0x37, 0x25, 0x37, 0x00, 0x00,
        0xff, 0x7f, 0x7f, 0xdf, 0xff, 0xff, 0xff, 0xff, 0xff, 0x24, 0xff, 0x0b, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xf7, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        0xbc, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x47,
        0x47, 0x00, 0x00, 0x3c, 0x02, 0x06, 0x00, 0x08, 0x00, 0x03, 0x00, 0x04, 0x00, 0xfe, 0xff, 0xff,
        0xff, 0x00, 0x00, 0x00, 0xff, 0x03, 0x00, 0x47, 0x47, 0x47, 0x35, 0x25, 0x37, 0x00, 0x00, 0xff,
        0x7f, 0x7f, 0xdf, 0xff, 0xff, 0xff, 0xff, 0xff, 0x24, 0xff, 0x0b, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x3d, 0xff, 0xff, 0xff, 0xff, 0x00, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x04, 0x00, 0x01, 0x06, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ];
    let _ = fetch::first_offset_at(crash, 0);
}
