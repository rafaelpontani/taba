use super::*;
use crate::core::routing::topic_matches;

/// UC: UC-DST-020
#[test]
fn an_amqp_key_is_the_canonical_pattern_when_its_wildcards_are_words() {
    assert_eq!(
        from_amqp("orders.*.created").as_deref(),
        Some("orders.*.created")
    );
    assert_eq!(from_amqp("#").as_deref(), Some("#"));
    assert_eq!(from_amqp("").as_deref(), Some(""));
    assert_eq!(from_amqp("a*.b"), None);
}

/// UC: UC-DST-020
#[test]
fn an_mqtt_filter_translates_and_matches_like_mqtt() {
    let cases = [
        ("sport/+/score", "sport/tennis/score", true),
        ("sport/+/score", "sport/tennis/x/score", false),
        ("sport/#", "sport", true),
        ("sport/#", "sport/tennis/player1", true),
        ("+/+", "a/b", true),
        ("+", "a/b", false),
        ("a//c", "a//c", true),
        ("/+", "/finance", true),
    ];
    for (filter, topic, expected) in cases {
        let pattern = from_mqtt(filter).unwrap();
        let key = mqtt_topic_key(topic).unwrap();
        assert_eq!(
            topic_matches(&pattern, &key),
            expected,
            "{filter} against {topic}"
        );
        assert_eq!(to_mqtt(&pattern), filter);
    }
    for bad in ["a/b#", "a/#/c", "a+/b", "a.b/c", "a*/b"] {
        assert_eq!(from_mqtt(bad), None, "{bad}");
    }
    assert_eq!(mqtt_topic_key("a/+"), None);
}
