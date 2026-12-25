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

fn info(groups: &[(&str, u64)], members: &[(&str, &[&str])]) -> crate::engine::log::PartitionInfo {
    crate::engine::log::PartitionInfo {
        start_offset: 0,
        end_offset: 10,
        log_end: Some(10),
        stable_offset: None,
        groups: groups.iter().map(|(g, o)| ((*g).to_owned(), *o)).collect(),
        members: members
            .iter()
            .map(|(g, m)| ((*g).to_owned(), m.iter().map(|s| (*s).to_owned()).collect()))
            .collect(),
    }
}

fn topic_ref(name: &str, partitions: u32) -> crate::gateway::kafka::groups::TopicRef {
    crate::gateway::kafka::groups::TopicRef {
        name: name.to_owned(),
        topic: name.to_owned(),
        id: format!("id-{name}"),
        partitions,
    }
}

/// UC: UC-GTW-054
#[test]
fn the_groups_are_the_committed_and_the_live_ones_and_a_member_gets_its_share() {
    let views = vec![
        (
            topic_ref("orders", 3),
            vec![
                (
                    0,
                    info(
                        &[("billing", 4)],
                        &[("billing", &["a", "b"]), ("audit", &["c"])],
                    ),
                ),
                (1, info(&[("billing", 2), ("old", 7)], &[])),
                (2, info(&[], &[])),
            ],
        ),
        (
            topic_ref("refunds", 2),
            vec![(0, info(&[], &[("billing", &["a"])])), (1, info(&[], &[]))],
        ),
    ];
    assert_eq!(
        describe::group_names(&views),
        vec!["audit", "billing", "old"]
    );

    let billing = describe::group_view(&views, "billing");
    assert_eq!(billing.state, "Stable");
    assert_eq!(
        billing.members,
        vec![
            (
                "a".to_owned(),
                vec![
                    ("orders".to_owned(), vec![0, 2]),
                    ("refunds".to_owned(), vec![0, 1])
                ]
            ),
            ("b".to_owned(), vec![("orders".to_owned(), vec![1])]),
        ]
    );
    // Only committed offsets: the group exists with no member; no partition knows it: dead.
    assert_eq!(describe::group_view(&views, "old").state, "Empty");
    let unknown = describe::group_view(&views, "nobody");
    assert_eq!((unknown.state, unknown.members.len()), ("Dead", 0));
}

/// UC: UC-GTW-054
#[test]
fn the_client_id_of_a_generated_member_id_is_what_comes_before_its_uuid() {
    assert_eq!(
        describe::client_of("rdkafka-0b0f8e43-63bb-4a3c-9a6d-1d1b4f2c1b7e"),
        "rdkafka"
    );
    assert_eq!(
        describe::client_of("my-app-0b0f8e43-63bb-4a3c-9a6d-1d1b4f2c1b7e"),
        "my-app"
    );
    assert_eq!(describe::client_of("worker-1"), "worker-1");
    assert_eq!(describe::client_of(""), "");
    let sub = describe::subscription(&["orders".to_owned()]);
    let mut r = Reader::new(&sub);
    assert_eq!(r.i16().unwrap(), 0);
    assert_eq!(r.array(false, |r| r.string(false)).unwrap(), vec!["orders"]);
}

/// UC: UC-GTW-055
#[test]
fn a_streams_fields_are_its_topic_configs_with_the_defaults_where_unset() {
    let set = serde_json::json!({
        "type": "stream", "cleanupPolicy": "compact", "ttl": 60, "maxBytes": null,
        "maxMessageBytes": 2048, "localTtl": null, "localMaxBytes": 4096
    });
    let entries = configs::topic_configs(&set, 86_400, 1_048_576);
    let pairs: Vec<(&str, &str, bool)> = entries
        .iter()
        .map(|e| (e.name, e.value.as_str(), e.source == 5))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("cleanup.policy", "compact", false),
            ("retention.ms", "60000", false),
            ("retention.bytes", "-1", true),
            ("max.message.bytes", "2048", false),
            ("local.retention.ms", "-2", true),
            ("local.retention.bytes", "4096", false),
        ]
    );
    let unset = configs::topic_configs(&serde_json::json!({ "type": "stream" }), 86_400, 1_048_576);
    assert_eq!(unset[0].value, "delete");
    assert_eq!(unset[1].value, "86400000");
    assert_eq!(unset[3].value, "1048576");
    assert!(unset.iter().all(|e| e.source == 5));
}

/// UC: UC-GTW-055
#[test]
fn a_config_change_is_a_patch_of_the_stream_and_the_cleanup_policy_does_not_change() {
    let set = |pairs: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.map(str::to_owned)))
            .collect()
    };
    let body = configs::patch_body(
        "delete",
        &set(&[
            ("retention.ms", Some("1500")),
            ("segment.bytes", Some("1024")),
        ]),
        &["retention.bytes".to_owned()],
    )
    .unwrap();
    assert_eq!(body, serde_json::json!({ "ttl": 2, "maxBytes": null }));
    // `-1` is no limit in Kafka: the field returns to its default.
    let body = configs::patch_body("delete", &set(&[("retention.ms", Some("-1"))]), &[]).unwrap();
    assert_eq!(body, serde_json::json!({ "ttl": null }));
    // The same policy is no change; another is refused.
    assert!(
        configs::patch_body(
            "compact,delete",
            &set(&[("cleanup.policy", Some("delete, compact"))]),
            &[]
        )
        .is_ok()
    );
    let (code, message) =
        configs::patch_body("delete", &set(&[("cleanup.policy", Some("compact"))]), &[])
            .unwrap_err();
    assert_eq!(code, error::INVALID_CONFIG);
    assert!(message.contains("cleanup.policy"), "{message}");
    assert_eq!(
        configs::patch_body("compact", &[], &["cleanup.policy".to_owned()])
            .unwrap_err()
            .0,
        error::INVALID_CONFIG
    );
    assert_eq!(
        configs::patch_body("delete", &set(&[("retention.ms", Some("soon"))]), &[])
            .unwrap_err()
            .0,
        error::INVALID_CONFIG
    );
}
