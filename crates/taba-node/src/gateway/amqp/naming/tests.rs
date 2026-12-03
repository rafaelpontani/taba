use super::*;

const SUFFIX: &str = "-dead-letter";

/// UC: UC-GTW-035
#[test]
fn a_valid_name_stays_dots_become_underscores_and_the_rest_is_derived() {
    assert_eq!(queue_topic("orders", SUFFIX), "orders");
    assert_eq!(queue_topic("orders.created", SUFFIX), "orders_created");
    let odd = queue_topic("app/orders:eu", SUFFIX);
    assert!(odd.starts_with("app_orders_eu_"), "{odd}");
    assert_eq!(odd, queue_topic("app/orders:eu", SUFFIX), "always the same");
    let long = "x".repeat(255);
    assert!(queue_topic(&long, SUFFIX).len() <= 100);
    // The reserved suffix is never produced as it is.
    assert_ne!(queue_topic("q-dead-letter", SUFFIX), "q-dead-letter");
    assert_eq!(exchange_topic("orders", SUFFIX), "orders-exchange");
    assert_eq!(exchange_topic("amq.topic", SUFFIX), "amq_topic-exchange");
}

/// UC: UC-GTW-035
#[test]
fn the_original_name_fits_a_tag_or_becomes_its_hash() {
    assert_eq!(name_tag("orders.created"), "orders.created");
    let hashed = name_tag("app/orders");
    assert!(hashed.starts_with("h:"));
    assert_eq!(name_from_tag(&hashed), None);
    assert_eq!(name_from_tag("a.b"), Some("a.b"));
    let named = server_named();
    assert!(
        named.starts_with("amq.gen-") && named.len() == 30,
        "{named}"
    );
}
