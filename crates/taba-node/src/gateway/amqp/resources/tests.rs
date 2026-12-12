use serde_json::json;

use super::*;

fn args(items: &[(&str, Field)]) -> Table {
    items
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn refused(result: Result<QueueSpec, AmqpError>) -> (u16, bool) {
    let e = result.unwrap_err();
    (e.code, e.connection)
}

/// UC: UC-GTW-037
#[test]
fn the_queue_arguments_translate_or_are_refused_naming_the_argument() {
    let spec = queue_spec(true, false, &Table::new()).unwrap();
    assert_eq!(
        (spec.max_deliveries, spec.ttl_secs, spec.idle_secs),
        (1000, None, None)
    );
    let spec = queue_spec(
        true,
        false,
        &args(&[
            ("x-queue-type", Field::string("quorum")),
            ("x-delivery-limit", Field::I64(2)),
            ("x-message-ttl", Field::I32(600_000)),
            ("x-expires", Field::I32(10_000)),
        ]),
    )
    .unwrap();
    assert_eq!(spec.max_deliveries, 3, "a limit of 2 is 3 deliveries");
    assert_eq!(spec.ttl_secs, Some(600));
    assert_eq!(
        spec.idle_secs,
        Some(60),
        "rounded up to the minimum idle time"
    );
    let dl = queue_spec(
        true,
        false,
        &args(&[
            ("x-dead-letter-exchange", Field::string("")),
            ("x-dead-letter-routing-key", Field::string("dlq")),
        ]),
    )
    .unwrap();
    assert_eq!(dl.dead_letter_to.as_deref(), Some("dlq"));
    for bad in [
        args(&[("x-max-priority", Field::I32(10))]),
        args(&[("x-max-length", Field::I32(1))]),
        args(&[("x-single-active-consumer", Field::Bool(true))]),
        args(&[("x-message-ttl", Field::I32(1000))]),
        args(&[("x-dead-letter-exchange", Field::string("other"))]),
        args(&[("x-dead-letter-exchange", Field::string(""))]),
    ] {
        assert_eq!(
            refused(queue_spec(true, false, &bad)),
            (code::PRECONDITION_FAILED, false),
            "{bad:?}"
        );
    }
    // Other flags or arguments: another fingerprint.
    assert_ne!(
        queue_spec(true, false, &Table::new()).unwrap().fingerprint,
        queue_spec(false, false, &Table::new()).unwrap().fingerprint
    );
}

/// UC: UC-GTW-049
#[test]
fn a_stream_queue_takes_the_retention_arguments_and_refuses_the_others() {
    let stream = |more: &[(&str, Field)]| {
        let mut all = args(&[("x-queue-type", Field::string("stream"))]);
        all.extend(args(more));
        all
    };
    let spec = queue_spec(
        true,
        false,
        &stream(&[
            ("x-max-age", Field::string("7D")),
            ("x-max-length-bytes", Field::I64(1_000_000)),
            ("x-stream-max-segment-size-bytes", Field::I64(1024)),
        ]),
    )
    .unwrap();
    assert_eq!(
        spec.stream,
        Some(StreamQueue {
            ttl_secs: Some(7 * 24 * 3600),
            max_bytes: Some(1_000_000),
        })
    );
    assert_eq!(
        queue_spec(true, false, &stream(&[])).unwrap().stream,
        Some(StreamQueue::default())
    );
    for (durable, auto_delete, bad) in [
        (false, false, stream(&[])),
        (true, true, stream(&[])),
        (true, false, stream(&[("x-max-priority", Field::I32(1))])),
        (true, false, stream(&[("x-max-age", Field::string("30s"))])),
        (true, false, stream(&[("x-max-age", Field::string("2Y"))])),
        (true, false, stream(&[("x-max-age", Field::string("soon"))])),
        (
            true,
            false,
            stream(&[("x-max-length-bytes", Field::I64(0))]),
        ),
    ] {
        assert_eq!(
            refused(queue_spec(durable, auto_delete, &bad)),
            (code::PRECONDITION_FAILED, false),
            "{bad:?}"
        );
    }
    assert_eq!(max_age_secs("1h"), Some(3600));
    assert_eq!(max_age_secs("2M"), Some(60 * 24 * 3600));
    assert_eq!(max_age_secs("D"), None);
    assert_eq!(max_age_secs(""), None);
    assert_eq!(max_age_secs("5é"), None);
}

/// UC: UC-GTW-037
#[test]
fn exchange_types_and_bindings_become_targets() {
    assert_eq!(exchange_kind("topic", &Table::new()).unwrap(), "topic");
    assert_eq!(
        exchange_kind("x-consistent-hash", &Table::new())
            .unwrap_err()
            .code,
        code::PRECONDITION_FAILED
    );
    let unknown = exchange_kind("nonsense", &Table::new()).unwrap_err();
    assert_eq!(
        (unknown.code, unknown.connection),
        (code::COMMAND_INVALID, true)
    );
    assert!(
        exchange_kind(
            "fanout",
            &args(&[("alternate-exchange", Field::string("x"))])
        )
        .is_err()
    );

    let q = ("queue", "q");
    assert_eq!(
        binding_target("fanout", q, "ignored", &Table::new()).unwrap(),
        json!({"queue": "q", "match": "all"})
    );
    assert_eq!(
        binding_target("direct", q, "red", &Table::new()).unwrap(),
        json!({"queue": "q", "match": "exact", "pattern": "red"})
    );
    assert_eq!(
        binding_target("topic", ("distributor", "d"), "a.#", &Table::new()).unwrap(),
        json!({"distributor": "d", "match": "topic", "pattern": "a.#"})
    );
    assert_eq!(
        binding_target(
            "headers",
            q,
            "",
            &args(&[
                ("x-match", Field::string("any")),
                ("format", Field::string("pdf")),
                ("n", Field::I32(2))
            ])
        )
        .unwrap(),
        json!({"queue": "q", "match": "headers", "headers": {"format": "pdf", "n": "2"}, "headersMatch": "any"})
    );
}

/// UC: UC-GTW-052
#[test]
fn a_delayed_exchange_routes_as_its_delayed_type_and_needs_one() {
    let delayed = |t: &str| args(&[("x-delayed-type", Field::string(t))]);
    assert_eq!(
        exchange_kind(DELAYED, &delayed("direct")).unwrap(),
        "direct"
    );
    assert_eq!(exchange_kind(DELAYED, &delayed("topic")).unwrap(), "topic");
    for bad in [
        Table::new(),
        delayed("x-delayed-message"),
        delayed("nonsense"),
    ] {
        let e = exchange_kind(DELAYED, &bad).unwrap_err();
        assert_eq!((e.code, e.connection), (code::PRECONDITION_FAILED, false));
        assert!(e.text.contains("x-delayed-type"), "{}", e.text);
    }
    let mut with_alternate = delayed("fanout");
    with_alternate.insert("alternate-exchange".into(), Field::string("ae"));
    assert!(exchange_kind(DELAYED, &with_alternate).is_err());
}

/// UC: UC-GTW-052
#[test]
fn x_delay_becomes_whole_seconds_rounded_up_and_anything_else_is_no_delay() {
    let headers = |f: Field| args(&[("x-delay", f)]);
    assert_eq!(delay_secs(Some(&headers(Field::I32(5000)))), 5);
    assert_eq!(delay_secs(Some(&headers(Field::I64(1)))), 1);
    assert_eq!(delay_secs(Some(&headers(Field::I32(1500)))), 2);
    assert_eq!(delay_secs(Some(&headers(Field::I32(0)))), 0);
    assert_eq!(delay_secs(Some(&headers(Field::I32(-3000)))), 0);
    assert_eq!(delay_secs(Some(&headers(Field::string("5000")))), 0);
    assert_eq!(delay_secs(Some(&Table::new())), 0);
    assert_eq!(delay_secs(None), 0);
}

/// UC: UC-GTW-052
#[test]
fn a_delayed_publication_carries_its_delay_seconds_in_the_batch_item() {
    let item = |delay_secs| Outgoing {
        routing_key: "red".into(),
        delay_secs,
        headers: None,
        stored: crate::gateway::amqp::message::Stored {
            body: b"hi".to_vec(),
            content_type: "text/plain; amqp=none".into(),
        },
    };
    let mut out = Vec::new();
    batch_item(&mut out, true, &item(5));
    let value: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(value["delaySeconds"], json!(5));
    assert_eq!(value["routingKey"], json!("red"));
    let mut out = Vec::new();
    batch_item(&mut out, true, &item(0));
    let value: Value = serde_json::from_slice(&out).unwrap();
    assert!(value.get("delaySeconds").is_none());
}
