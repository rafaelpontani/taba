//! The exact targets of a distributor and how a publication is matched against them (doc 16, "Routing by key").
//!
//! Besides its `prefixes`, a distributor has a list of **targets**: a queue (or another distributor) and the rule that
//! decides whether a publication reaches it. The rule reads the `routingKey` and the `routingHeaders` the publication
//! carried; a publication without them reaches only the targets of `match: all`.
//!
//! * `all`: every publication (the fan-out).
//! * `exact`: the routing key is the pattern.
//! * `topic`: the canonical syntax of the server: words separated by `.`, `*` matches one word and `#` matches zero or
//!   more. Each protocol translates its own syntax into this one (`gateway::routing`).
//! * `headers`: the routing headers against the target's headers, all of them (`headersMatch: all`) or at least one
//!   (`any`); the routing key is ignored.
//!
//! Nothing here knows a gateway: the same rules serve the AMQP exchanges, the MQTT filters and the native API.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// How a target decides whether a publication reaches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    All,
    Exact,
    Topic,
    /// `true`: every header of the target must be in the publication with the same value; `false`: at least one.
    Headers {
        all: bool,
    },
}

impl Match {
    pub fn as_str(&self) -> &'static str {
        match self {
            Match::All => "all",
            Match::Exact => "exact",
            Match::Topic => "topic",
            Match::Headers { .. } => "headers",
        }
    }
}

/// Where a target sends what it matches.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Destination {
    Queue(String),
    /// Another distributor, which routes the publication again with its own targets.
    Distributor(String),
}

impl Destination {
    pub fn name(&self) -> &str {
        match self {
            Destination::Queue(name) | Destination::Distributor(name) => name,
        }
    }
}

/// One exact target of a distributor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub destination: Destination,
    pub matching: Match,
    /// The routing key (`exact`) or the canonical pattern (`topic`); empty for `all` and `headers`.
    pub pattern: String,
    /// Only for `headers`.
    pub headers: BTreeMap<String, String>,
}

/// The most targets a distributor may have, and the deepest chain of distributors a publication may cross.
pub const MAX_TARGETS: usize = 10_000;
pub const MAX_DEPTH: usize = 8;
/// The longest routing key and pattern (the 255 bytes of an AMQP short string).
pub const MAX_KEY_BYTES: usize = 255;

/// What a publication carries for the targets to read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Routing {
    pub key: Option<String>,
    pub headers: BTreeMap<String, String>,
}

impl Target {
    /// Does a publication with this routing reach the target?
    pub fn matches(&self, routing: &Routing) -> bool {
        let key = routing.key.as_deref().unwrap_or("");
        match &self.matching {
            Match::All => true,
            Match::Exact => key == self.pattern,
            Match::Topic => topic_matches(&self.pattern, key),
            Match::Headers { all } => {
                if self.headers.is_empty() {
                    return true;
                }
                let equal =
                    |(name, value): (&String, &String)| routing.headers.get(name) == Some(value);
                if *all {
                    self.headers.iter().all(equal)
                } else {
                    self.headers.iter().any(equal)
                }
            }
        }
    }

    /// The target in the JSON of the definition and of the API.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        match &self.destination {
            Destination::Queue(name) => m.insert("queue".into(), json!(name)),
            Destination::Distributor(name) => m.insert("distributor".into(), json!(name)),
        };
        m.insert("match".into(), json!(self.matching.as_str()));
        if matches!(self.matching, Match::Exact | Match::Topic) {
            m.insert("pattern".into(), json!(self.pattern));
        }
        if let Match::Headers { all } = self.matching {
            m.insert("headers".into(), json!(self.headers));
            m.insert(
                "headersMatch".into(),
                json!(if all { "all" } else { "any" }),
            );
        }
        Value::Object(m)
    }

    /// The inverse of [`Self::to_json`], with the checks of the API. The error says which field is wrong.
    pub fn from_json(value: &Value) -> Result<Self, (String, String)> {
        let bad = |field: &str, message: &str| (field.to_owned(), message.to_owned());
        let obj = value
            .as_object()
            .ok_or_else(|| bad("targets", "A target is a JSON object."))?;
        for key in obj.keys() {
            if !matches!(
                key.as_str(),
                "queue" | "distributor" | "match" | "pattern" | "headers" | "headersMatch"
            ) {
                return Err(bad(key, "Unknown field of a target."));
            }
        }
        let text = |key: &str| obj.get(key).and_then(Value::as_str).map(str::to_owned);
        let destination = match (text("queue"), text("distributor")) {
            (Some(queue), None) => Destination::Queue(queue),
            (None, Some(distributor)) => Destination::Distributor(distributor),
            _ => {
                return Err(bad(
                    "queue",
                    "A target has either `queue` or `distributor`.",
                ));
            }
        };
        let pattern = text("pattern").unwrap_or_default();
        if pattern.len() > MAX_KEY_BYTES {
            return Err(bad("pattern", "The pattern has more than 255 bytes."));
        }
        let headers = match obj.get("headers") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(Value::Object(map)) => map
                .iter()
                .map(|(k, v)| {
                    v.as_str()
                        .map(|v| (k.clone(), v.to_owned()))
                        .ok_or_else(|| bad("headers", "A header value is text."))
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("headers", "`headers` is an object.")),
        };
        let matching = match text("match").as_deref() {
            None | Some("all") => Match::All,
            Some("exact") => Match::Exact,
            Some("topic") => Match::Topic,
            Some("headers") => Match::Headers {
                all: match text("headersMatch").as_deref() {
                    None | Some("all") => true,
                    Some("any") => false,
                    Some(_) => return Err(bad("headersMatch", "Use `all` or `any`.")),
                },
            },
            Some(_) => {
                return Err(bad("match", "Use `all`, `exact`, `topic` or `headers`."));
            }
        };
        let pattern = if matches!(matching, Match::Exact | Match::Topic) {
            pattern
        } else {
            String::new()
        };
        if matching == Match::Topic && !valid_topic_pattern(&pattern) {
            return Err(bad(
                "pattern",
                "A topic pattern is words separated by `.`; `*` and `#` are whole words.",
            ));
        }
        let headers = if matches!(matching, Match::Headers { .. }) {
            headers
        } else {
            BTreeMap::new()
        };
        Ok(Target {
            destination,
            matching,
            pattern,
            headers,
        })
    }
}

/// `*` and `#` only as whole words.
pub fn valid_topic_pattern(pattern: &str) -> bool {
    pattern
        .split('.')
        .all(|word| word == "*" || word == "#" || !(word.contains('*') || word.contains('#')))
}

/// The canonical topic match: words separated by `.`, `*` is exactly one word, `#` is zero or more words.
pub fn topic_matches(pattern: &str, key: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('.').collect();
    let key: Vec<&str> = key.split('.').collect();
    // The classic dynamic programming over (pattern word, key word), with `#` able to swallow any run of words.
    let (p, k) = (pattern.len(), key.len());
    let mut reach = vec![vec![false; k + 1]; p + 1];
    reach[0][0] = true;
    for i in 1..=p {
        let word = pattern[i - 1];
        if word == "#" {
            reach[i][0] = reach[i - 1][0];
        }
        for j in 1..=k {
            reach[i][j] = match word {
                "#" => reach[i - 1][j] || reach[i][j - 1],
                "*" => reach[i - 1][j - 1],
                exact => reach[i - 1][j - 1] && key[j - 1] == exact,
            };
        }
    }
    reach[p][k]
}

#[cfg(test)]
mod tests;
