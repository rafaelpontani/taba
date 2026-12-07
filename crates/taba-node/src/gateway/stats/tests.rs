//! The gateway counters and the configuration of each protocol (doc 39): one set of counters per
//! protocol, found by name or by [`Protocol`], and which protocol is on and on which port.

use std::sync::atomic::Ordering;

use super::{GatewayStats, Protocol};
use crate::config::{Config, MapEnv};

/// UC: UC-GTW-051
#[test]
fn each_protocol_has_its_own_counters() {
    let stats = GatewayStats::default();
    stats.counters(Protocol::Amqp).connection_opened();
    stats.counters(Protocol::Amqp).connection_opened();
    stats.counters(Protocol::Amqp).connection_closed();
    stats.counters(Protocol::Kafka).request();

    assert_eq!(
        stats
            .counters(Protocol::Amqp)
            .connections
            .load(Ordering::Relaxed),
        1
    );
    assert_eq!(
        stats
            .counters(Protocol::Amqp)
            .opened
            .load(Ordering::Relaxed),
        2
    );
    assert_eq!(
        stats
            .counters(Protocol::Amqp)
            .closed
            .load(Ordering::Relaxed),
        1
    );
    assert_eq!(
        stats
            .counters(Protocol::Kafka)
            .requests
            .load(Ordering::Relaxed),
        1
    );
    // A protocol that was not touched stays at zero.
    assert_eq!(
        stats
            .counters(Protocol::Kafka)
            .connections
            .load(Ordering::Relaxed),
        0
    );
    assert_eq!(
        stats.counters(Protocol::Sqs).opened.load(Ordering::Relaxed),
        0
    );
}

/// UC: UC-GTW-051
#[test]
fn a_protocol_is_found_by_name() {
    let stats = GatewayStats::default();
    stats.counters(Protocol::Sns).error();
    assert_eq!(
        stats
            .counters_by_name("sns")
            .expect("sns is a protocol")
            .errors
            .load(Ordering::Relaxed),
        1
    );
    assert!(stats.counters_by_name("nope").is_none());

    assert_eq!(Protocol::by_name("amqp"), Some(Protocol::Amqp));
    assert_eq!(Protocol::by_name("sns"), Some(Protocol::Sns));
    assert_eq!(Protocol::by_name("mqtt"), None);
    // Every protocol has a distinct name and its own counters.
    let names: Vec<&str> = Protocol::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(names, ["sqs", "sns", "amqp", "kafka"]);
}

/// UC: UC-OPS-056
#[test]
fn the_configuration_says_which_gateways_are_on_and_on_which_port() {
    let config = Config::parse(
        None,
        &MapEnv::new([
            ("TABA_CLUSTER_ENTRY_ADDRESS", "taba-lb.internal:8081"),
            ("TABA_GATEWAY_SQS_ENABLED", "true"),
            ("TABA_GATEWAY_AMQP_ENABLED", "true"),
        ]),
    )
    .expect("a valid configuration");
    let gateway = &config.gateway;

    assert!(Protocol::Sqs.enabled(gateway));
    assert!(!Protocol::Sns.enabled(gateway));
    assert!(Protocol::Amqp.enabled(gateway));
    assert!(!Protocol::Kafka.enabled(gateway));

    // SQS and SNS share the port of the AWS protocols; AMQP and Kafka have one each.
    assert_eq!(Protocol::Sqs.port(gateway), 9324);
    assert_eq!(Protocol::Sns.port(gateway), 9324);
    assert_eq!(Protocol::Amqp.port(gateway), 5672);
    assert_eq!(Protocol::Kafka.port(gateway), 9092);
}
