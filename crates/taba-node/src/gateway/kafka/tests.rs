use super::groups::{TopicRef, assignment, generation, subscription_topics};
use super::*;
use crate::engine::log::groups::share;
use codec::{Reader, Writer};

/// UC: UC-GTW-043
#[test]
fn taba_errors_become_kafka_codes() {
    let cases = [
        (
            404,
            "topic.not-found",
            "",
            error::UNKNOWN_TOPIC_OR_PARTITION,
        ),
        (
            409,
            "topic.wrong-type",
            "",
            error::UNKNOWN_TOPIC_OR_PARTITION,
        ),
        (
            416,
            "stream.offset-out-of-range",
            "",
            error::OFFSET_OUT_OF_RANGE,
        ),
        (
            409,
            "stream.out-of-order-sequence",
            "",
            error::OUT_OF_ORDER_SEQUENCE_NUMBER,
        ),
        (
            503,
            "stream.primary-unavailable",
            "",
            error::NOT_LEADER_OR_FOLLOWER,
        ),
        (
            503,
            "cluster.quorum-unavailable",
            "",
            error::NOT_ENOUGH_REPLICAS,
        ),
        (413, "message.too-large", "", error::MESSAGE_TOO_LARGE),
        (
            403,
            "auth.out-of-scope",
            "",
            error::TOPIC_AUTHORIZATION_FAILED,
        ),
        (
            429,
            "rate-limit.exceeded",
            "",
            error::THROTTLING_QUOTA_EXCEEDED,
        ),
        (
            400,
            "validation.not-applicable",
            "Invalid record batch: compressed batches are not supported (codec 1).",
            error::UNSUPPORTED_COMPRESSION_TYPE,
        ),
        (
            400,
            "validation.invalid-body",
            "bad CRC",
            error::CORRUPT_MESSAGE,
        ),
        (409, "topic.already-exists", "", error::TOPIC_ALREADY_EXISTS),
        (
            400,
            "validation.invalid-name",
            "",
            error::INVALID_TOPIC_EXCEPTION,
        ),
        (503, "cluster.node-draining", "", error::REQUEST_TIMED_OUT),
        (500, "internal", "", error::UNKNOWN_SERVER_ERROR),
    ];
    for (status, code, message, expected) in cases {
        assert_eq!(code_of(status, code, message), expected, "{code}");
    }
}

/// UC: UC-GTW-042
#[test]
fn an_advertised_address_is_host_and_port() {
    assert_eq!(
        split_address("lb.example:9092"),
        Some(("lb.example".into(), 9092))
    );
    assert_eq!(split_address("[::1]:19092"), Some(("::1".into(), 19092)));
    assert_eq!(split_address("lb.example"), None);
    assert_eq!(split_address(":9092"), None);
    assert_eq!(split_address("host:0"), None);
}

fn topic(name: &str, partitions: u32) -> TopicRef {
    TopicRef {
        name: name.into(),
        topic: name.replace('.', "_"),
        id: format!("id-{name}"),
        partitions,
    }
}

/// UC: UC-GTW-045
#[test]
fn the_generation_follows_the_members_and_the_partitions() {
    let a = vec![(topic("orders", 3), vec!["m1".to_owned()])];
    let b = vec![(topic("orders", 3), vec!["m1".to_owned(), "m2".to_owned()])];
    let c = vec![(topic("orders", 6), vec!["m1".to_owned()])];
    assert_ne!(generation(&a), generation(&b));
    assert_ne!(generation(&a), generation(&c));
    assert_eq!(generation(&a), generation(&a.clone()));
    // The order of the topics does not matter: every member computes the same.
    let two = vec![
        (topic("a", 1), vec!["m1".to_owned()]),
        (topic("b", 2), vec!["m1".to_owned()]),
    ];
    let reversed: Vec<_> = two.iter().rev().cloned().collect();
    assert_eq!(generation(&two), generation(&reversed));
    assert!(generation(&[]) > 0);
}

/// UC: UC-GTW-045
#[test]
fn a_subscription_gives_its_topics_and_the_assignment_is_the_taba_share() {
    // ConsumerProtocolSubscription v1: version, topics, user data, owned partitions.
    let mut w = Writer::new();
    w.i16(1)
        .array(&["orders", "billing"], false, |w, t| {
            w.string(t, false);
        })
        .nullable_bytes(None, false)
        .array_len(0, false);
    assert_eq!(
        subscription_topics(&w.buf).unwrap(),
        vec!["orders", "billing"]
    );
    assert!(subscription_topics(&[0, 1]).is_err());

    let members = vec!["a".to_owned(), "b".to_owned()];
    let mine = share(4, &members, "b");
    assert_eq!(mine, vec![1, 3]);
    let bytes = assignment(&[("orders".to_owned(), mine)]);
    let mut r = Reader::new(&bytes);
    assert_eq!(r.i16().unwrap(), 0);
    let topics = r
        .array(false, |r| {
            Ok((r.string(false)?, r.array(false, Reader::i32)?))
        })
        .unwrap();
    assert_eq!(topics, vec![("orders".to_owned(), vec![1, 3])]);
    assert_eq!(r.nullable_bytes(false).unwrap(), None);
    assert_eq!(r.remaining(), 0);
}

/// UC: UC-GTW-045
#[test]
fn the_members_known_here_are_kept_per_group() {
    let members = groups::Members::default();
    let member = groups::Member {
        topics: vec![topic("orders", 2)],
        generation: 7,
        protocol: "range".into(),
    };
    members.put("g", "m1", member.clone());
    members.put("g", "m2", member.clone());
    members.put(
        "other",
        "m1",
        groups::Member {
            topics: vec![topic("billing", 1)],
            ..member.clone()
        },
    );
    assert_eq!(members.get("g", "m1"), Some(member));
    assert_eq!(members.topics_of("g"), vec![topic("orders", 2)]);
    assert!(members.remove("g", "m1").is_some());
    assert_eq!(members.get("g", "m1"), None);
}
