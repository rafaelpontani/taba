use super::*;

const SUFFIX: &str = "-dead-letter";

fn has(report: &Report, severity: Severity, subject: &str, text: &str) -> bool {
    report
        .findings
        .iter()
        .any(|f| f.severity == severity && f.subject == subject && f.message.contains(text))
}

/// UC: UC-GTW-039
#[test]
fn definitions_the_gateway_accepts_have_no_error() {
    let report = check(
        r#"{
          "queues": [
            {"name": "orders.created", "vhost": "/", "durable": true, "auto_delete": false,
             "arguments": {"x-queue-type": "quorum", "x-delivery-limit": 5,
                           "x-dead-letter-exchange": "", "x-dead-letter-routing-key": "orders.failed"}},
            {"name": "orders.failed", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {}}
          ],
          "exchanges": [{"name": "events", "vhost": "/", "type": "topic", "durable": true, "internal": false,
                         "arguments": {}}],
          "bindings": [
            {"source": "events", "vhost": "/", "destination": "orders.created", "destination_type": "queue",
             "routing_key": "order.*.created", "arguments": {}},
            {"source": "amq.fanout", "vhost": "/", "destination": "orders.failed", "destination_type": "queue",
             "routing_key": "", "arguments": {}}
          ]
        }"#,
        SUFFIX,
    )
    .unwrap();
    assert_eq!(report.errors(), 0, "{:#?}", report.findings);
    assert_eq!(
        (report.queues, report.exchanges, report.bindings),
        (2, 1, 2)
    );
    // What works differently is still said.
    assert!(has(
        &report,
        Severity::Warning,
        "queue orders.failed",
        "1000 deliveries"
    ));
    assert!(has(&report, Severity::Warning, "order", "out of order"));
}

/// UC: UC-GTW-039
#[test]
fn what_the_gateway_refuses_is_an_error_naming_the_resource() {
    let report = check(
        r#"{
          "queues": [
            {"name": "prio", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {"x-max-priority": 10}},
            {"name": "log", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {"x-queue-type": "stream", "x-max-priority": 1}},
            {"name": "a.b", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {}},
            {"name": "a_b", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {}},
            {"name": "orphan", "vhost": "/", "durable": true, "auto_delete": false,
             "arguments": {"x-dead-letter-exchange": "", "x-dead-letter-routing-key": "missing"}},
            {"name": "elsewhere", "vhost": "billing", "durable": true, "auto_delete": false, "arguments": {}}
          ],
          "exchanges": [{"name": "delayed", "vhost": "/", "type": "x-delayed-message", "durable": true,
                         "internal": false, "arguments": {}}],
          "bindings": [
            {"source": "ghost", "vhost": "/", "destination": "prio", "destination_type": "queue",
             "routing_key": "", "arguments": {}}
          ],
          "policies": [{"name": "ttl", "vhost": "/", "pattern": ".*", "definition": {"message-ttl": 60000}}]
        }"#,
        SUFFIX,
    )
    .unwrap();
    assert!(has(
        &report,
        Severity::Error,
        "queue prio",
        "x-max-priority"
    ));
    assert!(has(&report, Severity::Error, "queue log", "x-max-priority"));
    assert!(has(
        &report,
        Severity::Error,
        "queue a_b",
        "the same as queue a.b"
    ));
    assert!(has(
        &report,
        Severity::Error,
        "queue orphan",
        "missing is not in the definitions"
    ));
    assert!(has(
        &report,
        Severity::Error,
        "vhost billing",
        "only the virtual host"
    ));
    assert!(has(
        &report,
        Severity::Error,
        "exchange delayed",
        "x-delayed-message"
    ));
    assert!(has(
        &report,
        Severity::Error,
        "binding ghost -> prio",
        "not in the definitions"
    ));
    assert!(has(&report, Severity::Warning, "policy ttl", "message-ttl"));
    // Errors first.
    assert_eq!(report.findings[0].severity, Severity::Error);
}

/// UC: UC-GTW-039
#[test]
fn a_file_that_is_not_definitions_is_an_error_of_its_own() {
    assert!(check("not json", SUFFIX).is_err());
    assert!(check("[]", SUFFIX).is_err());
}

/// UC: UC-GTW-039, UC-GTW-052
#[test]
fn a_delayed_exchange_with_its_type_passes_and_its_bindings_route_as_that_type() {
    let report = check(
        r#"{
          "queues": [{"name": "retry", "vhost": "/", "durable": true, "auto_delete": false, "arguments": {}}],
          "exchanges": [
            {"name": "later", "vhost": "/", "type": "x-delayed-message", "durable": true, "internal": false,
             "arguments": {"x-delayed-type": "topic"}}
          ],
          "bindings": [
            {"source": "later", "vhost": "/", "destination": "retry", "destination_type": "queue",
             "routing_key": "orders.#", "arguments": {}},
            {"source": "later", "vhost": "/", "destination": "retry", "destination_type": "queue",
             "routing_key": "or#ders", "arguments": {}}
          ]
        }"#,
        SUFFIX,
    )
    .unwrap();
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.subject == "exchange later"),
        "{:?}",
        report.findings
    );
    // Checked as a topic binding: `#` only as a whole word.
    let bad: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .collect();
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert_eq!(bad[0].subject, "binding later -> retry");
}
