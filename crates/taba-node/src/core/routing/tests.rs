use serde_json::json;

use super::*;

fn target(matching: Match, pattern: &str) -> Target {
    Target {
        destination: Destination::Queue("q".into()),
        matching,
        pattern: pattern.into(),
        headers: BTreeMap::new(),
    }
}

fn key(text: &str) -> Routing {
    Routing {
        key: Some(text.into()),
        headers: BTreeMap::new(),
    }
}

/// UC: UC-DST-020
#[test]
fn star_is_one_word_and_hash_is_zero_or_more() {
    let cases = [
        ("orders.*.created", "orders.eu.created", true),
        ("orders.*.created", "orders.created", false),
        ("orders.*.created", "orders.eu.us.created", false),
        ("orders.#", "orders", true),
        ("orders.#", "orders.eu.paid.late", true),
        ("orders.#", "users.created", false),
        ("#", "", true),
        ("#", "a.b.c", true),
        ("*.eu.#", "orders.eu.created", true),
        ("*.eu.#", "orders.eu", true),
        ("*.eu.#", "eu.created", false),
        ("a.#.z", "a.z", true),
        ("a.#.z", "a.b.c.z", true),
        ("a.#.z", "a.b.c", false),
        ("#.#", "x", true),
        ("exact", "exact", true),
        ("exact", "exactly", false),
    ];
    for (pattern, routing_key, expected) in cases {
        assert_eq!(
            topic_matches(pattern, routing_key),
            expected,
            "{pattern} against {routing_key}"
        );
    }
}

/// UC: UC-DST-020
#[test]
fn each_rule_reads_what_it_needs_from_the_publication() {
    assert!(target(Match::All, "").matches(&Routing::default()));
    assert!(target(Match::Exact, "red").matches(&key("red")));
    assert!(!target(Match::Exact, "red").matches(&key("blue")));
    assert!(!target(Match::Exact, "red").matches(&Routing::default()));
    assert!(target(Match::Topic, "a.*").matches(&key("a.b")));

    let mut all = target(Match::Headers { all: true }, "");
    all.headers = BTreeMap::from([
        ("format".into(), "pdf".into()),
        ("type".into(), "report".into()),
    ]);
    let mut any = all.clone();
    any.matching = Match::Headers { all: false };
    let both = Routing {
        key: Some("ignored".into()),
        headers: BTreeMap::from([
            ("format".into(), "pdf".into()),
            ("type".into(), "report".into()),
        ]),
    };
    let one = Routing {
        key: None,
        headers: BTreeMap::from([("format".into(), "pdf".into())]),
    };
    let other = Routing {
        key: None,
        headers: BTreeMap::from([("format".into(), "zip".into())]),
    };
    assert!(all.matches(&both) && !all.matches(&one) && !all.matches(&other));
    assert!(any.matches(&both) && any.matches(&one) && !any.matches(&other));
}

/// UC: UC-DST-019
#[test]
fn a_target_round_trips_through_its_json_and_bad_fields_are_named() {
    let mut headers = target(Match::Headers { all: false }, "");
    headers.headers = BTreeMap::from([("k".into(), "v".into())]);
    let chained = Target {
        destination: Destination::Distributor("next".into()),
        matching: Match::Topic,
        pattern: "a.#".into(),
        headers: BTreeMap::new(),
    };
    for t in [
        target(Match::All, ""),
        target(Match::Exact, "k"),
        headers,
        chained,
    ] {
        assert_eq!(Target::from_json(&t.to_json()).unwrap(), t);
    }
    // A pattern that does not apply to the rule is dropped, so the same binding is always the same target.
    assert_eq!(
        Target::from_json(&json!({"queue": "q", "match": "all", "pattern": "x"})).unwrap(),
        target(Match::All, "")
    );
    let field = |value| Target::from_json(&value).unwrap_err().0;
    assert_eq!(field(json!({"match": "all"})), "queue");
    assert_eq!(field(json!({"queue": "q", "distributor": "d"})), "queue");
    assert_eq!(field(json!({"queue": "q", "match": "fuzzy"})), "match");
    assert_eq!(
        field(json!({"queue": "q", "match": "topic", "pattern": "a*.b"})),
        "pattern"
    );
    assert_eq!(
        field(json!({"queue": "q", "match": "headers", "headersMatch": "some"})),
        "headersMatch"
    );
    assert_eq!(field(json!({"queue": "q", "extra": 1})), "extra");
}
