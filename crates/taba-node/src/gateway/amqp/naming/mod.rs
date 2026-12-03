//! AMQP names as Taba topics (doc 39, "AMQP names"; RMQ-13). A RabbitMQ queue name (up to 255 bytes, with dots,
//! slashes, colons) is often not a topic name (`A-Za-z0-9_-`, up to 100 characters, `-dead-letter` reserved):
//!
//! * the same name when it already is a valid topic name;
//! * else, with each `.` as `_` (`orders.created` → `orders_created`), when that is valid;
//! * else, a derived name: the name with every other character as `_`, cut, and 16 hexadecimal digits of its SHA-256.
//!
//! The original goes in the tag `amqp.name` (when it fits a tag value, else `h:` and the hash), so two AMQP names that
//! become the same topic are told apart and refused (`406`), never joined.
//!
//! An exchange is a distributor named after it with `-exchange` at the end, so it never meets the queue of the same
//! name (MassTransit declares both).

use sha2::{Digest, Sha256};

use crate::core::validation;

/// The suffix of the distributor of an exchange.
pub const EXCHANGE_SUFFIX: &str = "-exchange";
/// The longest topic name.
const TOPIC_MAX: usize = 100;

fn hash_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn valid(name: &str, suffix: &str) -> bool {
    validation::topic_name(name, suffix).is_ok()
}

/// The topic of an AMQP queue name. `suffix` is the node's dead-letter suffix.
pub fn queue_topic(name: &str, suffix: &str) -> String {
    if valid(name, suffix) {
        return name.to_owned();
    }
    let dotted = name.replace('.', "_");
    if valid(&dotted, suffix) {
        return dotted;
    }
    derived(name, TOPIC_MAX)
}

/// The distributor of an exchange name.
pub fn exchange_topic(name: &str, suffix: &str) -> String {
    let base = name.replace('.', "_");
    let candidate = format!("{base}{EXCHANGE_SUFFIX}");
    if valid(&candidate, suffix) {
        return candidate;
    }
    format!(
        "{}{EXCHANGE_SUFFIX}",
        derived(name, TOPIC_MAX - EXCHANGE_SUFFIX.len())
    )
}

fn derived(name: &str, max: usize) -> String {
    let hash = &hash_hex(name)[..16];
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(max - 17)
        .collect();
    let clean = clean.trim_end_matches('-');
    format!("{clean}_{hash}")
}

/// The value of the `amqp.name` tag for an original name: the name itself when it fits a tag value (`A-Za-z0-9_-.:`,
/// up to 128), else `h:` and its hash.
pub fn name_tag(name: &str) -> String {
    let fits = name.len() <= 128
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'));
    if fits {
        name.to_owned()
    } else {
        format!("h:{}", &hash_hex(name)[..40])
    }
}

/// The original name back from the tag, when the tag holds it (not a hash).
pub fn name_from_tag(tag: &str) -> Option<&str> {
    (!tag.starts_with("h:")).then_some(tag)
}

/// A short fingerprint of a canonical text (the arguments of a declaration), for the tag that tells a redeclaration with
/// other arguments.
pub fn fingerprint(text: &str) -> String {
    hash_hex(text)[..32].to_owned()
}

/// A name for a queue the server names (`amq.gen-` and 22 characters, as RabbitMQ).
pub fn server_named() -> String {
    let id = uuid::Uuid::now_v7().simple().to_string();
    format!("amq.gen-{}", &id[id.len() - 22..])
}

#[cfg(test)]
mod tests;
