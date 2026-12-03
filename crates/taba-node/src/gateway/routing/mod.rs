//! The routing patterns of each protocol in the canonical syntax of the server (doc 39, "Routing"): words separated by
//! `.`, `*` one word, `#` zero or more (`core::routing`). AMQP already writes topics this way; MQTT separates levels
//! with `/` and has `+` for one level, so its filters are translated here, both ways.

/// An AMQP topic binding key, checked: `*` and `#` only as whole words.
pub fn from_amqp(pattern: &str) -> Option<String> {
    crate::core::routing::valid_topic_pattern(pattern).then(|| pattern.to_owned())
}

/// An MQTT topic filter (`a/+/c/#`) in the canonical syntax (`a.*.c.#`). `None` when the filter is not valid: a `+` or
/// `#` that is not a whole level, a `#` that is not the last level, or a level with `.`, `*` (they mean something in the
/// canonical syntax and would change the match).
pub fn from_mqtt(filter: &str) -> Option<String> {
    let levels: Vec<&str> = filter.split('/').collect();
    let last = levels.len() - 1;
    let mut out = Vec::with_capacity(levels.len());
    for (i, level) in levels.iter().enumerate() {
        match *level {
            "+" => out.push("*"),
            "#" if i == last => out.push("#"),
            l if l.contains(['+', '#', '.', '*']) => return None,
            l => out.push(l),
        }
    }
    Some(out.join("."))
}

/// An MQTT topic name (`a/b/c`, no wildcards) as the routing key of a publication (`a.b.c`).
pub fn mqtt_topic_key(topic: &str) -> Option<String> {
    (!topic.contains(['+', '#', '.', '*'])).then(|| topic.replace('/', "."))
}

/// The canonical pattern back in MQTT (for what the gateway shows of a subscription).
pub fn to_mqtt(pattern: &str) -> String {
    pattern
        .split('.')
        .map(|w| if w == "*" { "+" } else { w })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests;
