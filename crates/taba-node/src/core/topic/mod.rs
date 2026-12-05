//! A topic's definition (doc 02, section 3.3): what is replicated to every node and
//! stored in the `topics` table of `_node.db`. The same JSON is the basis of the API response.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::routing::Target;
use super::time;

/// Queue settings. `None` in `max_message_bytes`, `ttl` and `max_deliveries`
/// means "the cluster default applies" (`null` in the JSON).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSpec {
    pub volatile: bool,
    /// Only on a volatile queue.
    pub idle_timeout: Option<u64>,
    pub fifo: bool,
    pub max_message_bytes: Option<u64>,
    pub ttl: Option<u64>,
    pub max_deliveries: Option<u64>,
}

/// Stream settings (doc 53). `None` in `max_message_bytes`, `ttl` and `max_bytes` means "the default applies"
/// (`null` in the JSON); `max_bytes` without a value is no limit by size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSpec {
    /// 1 to 1000; only goes up.
    pub partitions: u32,
    pub max_message_bytes: Option<u64>,
    /// Retention by time, in seconds.
    pub ttl: Option<u64>,
    /// Retention by size, per partition, in bytes.
    pub max_bytes: Option<u64>,
    /// What happens to old records (D327). Chosen when the stream is created.
    pub cleanup: CleanupPolicy,
    /// Tiered storage (D300): the disk keeps only the records newer than this, in seconds; older ones are read from
    /// the bucket.
    pub local_ttl: Option<u64>,
    /// Tiered storage: the disk keeps only about this many bytes per partition.
    pub local_max_bytes: Option<u64>,
}

/// What a stream does with old records (D327), as Kafka's `cleanup.policy`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CleanupPolicy {
    /// `ttl` and `maxBytes` remove the oldest segments.
    #[default]
    Delete,
    /// Compaction keeps the newest record of each key; nothing is removed by age or size.
    Compact,
    /// Both.
    CompactDelete,
}

impl CleanupPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Delete => "delete",
            Self::Compact => "compact",
            Self::CompactDelete => "compact,delete",
        }
    }

    /// The policy of a text, in either order for the combined one.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "delete" => Some(Self::Delete),
            "compact" => Some(Self::Compact),
            "compact,delete" | "delete,compact" => Some(Self::CompactDelete),
            _ => None,
        }
    }

    /// Records of the stream need a key, and the log is compacted.
    pub const fn compacts(self) -> bool {
        matches!(self, Self::Compact | Self::CompactDelete)
    }

    /// Old segments go by `ttl` and `maxBytes`.
    pub const fn deletes(self) -> bool {
        matches!(self, Self::Delete | Self::CompactDelete)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spec {
    Queue(QueueSpec),
    /// A partitioned log read by offset (doc 53).
    Stream(StreamSpec),
    /// `targets`: the exact targets with their rule (doc 16, "Routing by key"); empty is a distributor of prefixes only.
    Distributor {
        prefixes: Vec<String>,
        targets: Vec<Target>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicDefinition {
    pub id: String,
    pub name: String,
    pub created_ms: u64,
    pub tags: BTreeMap<String, String>,
    pub spec: Spec,
}

impl TopicDefinition {
    pub fn queue(&self) -> Option<&QueueSpec> {
        match &self.spec {
            Spec::Queue(q) => Some(q),
            Spec::Distributor { .. } | Spec::Stream(_) => None,
        }
    }

    pub fn stream(&self) -> Option<&StreamSpec> {
        match &self.spec {
            Spec::Stream(s) => Some(s),
            Spec::Queue(_) | Spec::Distributor { .. } => None,
        }
    }

    /// A destination a distributor can reach: a queue or a stream.
    pub fn is_destination(&self) -> bool {
        matches!(self.spec, Spec::Queue(_) | Spec::Stream(_))
    }

    /// A distributor's exact targets; `None` on a queue.
    pub fn targets(&self) -> Option<&[Target]> {
        match &self.spec {
            Spec::Distributor { targets, .. } => Some(targets),
            Spec::Queue(_) | Spec::Stream(_) => None,
        }
    }

    /// A distributor's prefixes; `None` on a queue.
    pub fn prefixes(&self) -> Option<&[String]> {
        match &self.spec {
            Spec::Distributor { prefixes, .. } => Some(prefixes),
            Spec::Queue(_) | Spec::Stream(_) => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self.spec {
            Spec::Queue(_) => "queue",
            Spec::Distributor { .. } => "distributor",
            Spec::Stream(_) => "stream",
        }
    }

    /// The definition's JSON, the same one the `topics` table stores. Absent field = does not apply to the type;
    /// `null` = it applies and the default holds (doc 06d, section 8.3.1).
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        m.insert("name".into(), json!(self.name));
        m.insert("type".into(), json!(self.type_name()));
        m.insert("tags".into(), json!(self.tags));
        m.insert("createdAt".into(), json!(time::format_ms(self.created_ms)));
        match &self.spec {
            Spec::Distributor { prefixes, targets } => {
                m.insert("prefixes".into(), json!(prefixes));
                // Absent when empty: a distributor without targets keeps the JSON it always had (on disk, in the
                // backup and between nodes).
                if !targets.is_empty() {
                    m.insert(
                        "targets".into(),
                        Value::Array(targets.iter().map(Target::to_json).collect()),
                    );
                }
            }
            Spec::Queue(q) => {
                m.insert("volatile".into(), json!(q.volatile));
                if q.volatile {
                    m.insert("idleTimeout".into(), json!(q.idle_timeout));
                }
                m.insert("fifo".into(), json!(q.fifo));
                m.insert("maxMessageBytes".into(), json!(q.max_message_bytes));
                m.insert("ttl".into(), json!(q.ttl));
                m.insert("maxDeliveries".into(), json!(q.max_deliveries));
            }
            Spec::Stream(st) => {
                m.insert("partitions".into(), json!(st.partitions));
                m.insert("maxMessageBytes".into(), json!(st.max_message_bytes));
                m.insert("ttl".into(), json!(st.ttl));
                m.insert("maxBytes".into(), json!(st.max_bytes));
                m.insert("cleanupPolicy".into(), json!(st.cleanup.as_str()));
                m.insert("localTtl".into(), json!(st.local_ttl));
                m.insert("localMaxBytes".into(), json!(st.local_max_bytes));
            }
        }
        Value::Object(m)
    }

    /// The inverse of [`to_json`](Self::to_json). The error is a text for the log.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let obj = value.as_object().ok_or("the definition is not an object")?;
        let text = |k: &str| {
            obj.get(k)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or(format!("falta `{k}`"))
        };
        let opt_u64 = |k: &str| -> Result<Option<u64>, String> {
            match obj.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v
                    .as_u64()
                    .map(Some)
                    .ok_or(format!("`{k}` is not an integer")),
            }
        };
        let tags = match obj.get("tags") {
            None => BTreeMap::new(),
            Some(Value::Object(t)) => t
                .iter()
                .map(|(k, v)| {
                    v.as_str()
                        .map(|v| (k.clone(), v.to_owned()))
                        .ok_or(format!("tag `{k}` is not text"))
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("`tags` is not an object".into()),
        };
        let created_ms = time::parse_ms(&text("createdAt")?).ok_or("`createdAt` is invalid")?;
        let spec = match text("type")?.as_str() {
            "queue" => Spec::Queue(QueueSpec {
                volatile: obj
                    .get("volatile")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                idle_timeout: opt_u64("idleTimeout")?,
                fifo: obj.get("fifo").and_then(Value::as_bool).unwrap_or(false),
                max_message_bytes: opt_u64("maxMessageBytes")?,
                ttl: opt_u64("ttl")?,
                max_deliveries: opt_u64("maxDeliveries")?,
            }),
            "distributor" => Spec::Distributor {
                prefixes: obj
                    .get("prefixes")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| p.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
                targets: match obj.get("targets") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(list)) => list
                        .iter()
                        .map(|t| {
                            Target::from_json(t)
                                .map_err(|(field, message)| format!("target `{field}`: {message}"))
                        })
                        .collect::<Result<_, _>>()?,
                    Some(_) => return Err("`targets` is not a list".into()),
                },
            },
            "stream" => Spec::Stream(StreamSpec {
                partitions: opt_u64("partitions")?
                    .and_then(|p| u32::try_from(p).ok())
                    .filter(|p| *p >= 1)
                    .ok_or("`partitions` is missing or invalid")?,
                max_message_bytes: opt_u64("maxMessageBytes")?,
                ttl: opt_u64("ttl")?,
                max_bytes: opt_u64("maxBytes")?,
                cleanup: match obj.get("cleanupPolicy") {
                    None | Some(Value::Null) => CleanupPolicy::Delete,
                    Some(v) => v
                        .as_str()
                        .and_then(CleanupPolicy::parse)
                        .ok_or("`cleanupPolicy` is invalid")?,
                },
                local_ttl: opt_u64("localTtl")?,
                local_max_bytes: opt_u64("localMaxBytes")?,
            }),
            other => return Err(format!("unknown type `{other}`")),
        };
        Ok(Self {
            id: text("id")?,
            name: text("name")?,
            created_ms,
            tags,
            spec,
        })
    }
}

/// The `id` of the dead-letter queue, derived from the source queue's `id` (it has no
/// definition of its own, doc 13, section 12.10): the last hexadecimal digit advances by one.
/// It lets the dead-letter have a unique key in ordering and pagination.
pub fn dead_letter_id(source_id: &str) -> String {
    let mut chars: Vec<char> = source_id.chars().collect();
    if let Some(last) = chars.last_mut() {
        let next = last.to_digit(16).map_or(0, |d| (d + 1) % 16);
        *last = char::from_digit(next, 16).unwrap_or('0');
    }
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests;
