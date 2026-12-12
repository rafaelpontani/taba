//! `taba gateway check-amqp <file>`: reads the definitions a RabbitMQ exports (`rabbitmqctl export_definitions`, or the
//! management UI) and says, before a migration, what the AMQP gateway will refuse and what will behave differently
//! (doc 39, "Before migrating: check-amqp"). It applies the same rules the gateway applies to a declaration
//! ([`super::resources::queue_spec`], [`super::resources::exchange_kind`], [`super::resources::binding_target`]), so
//! what it accepts is what the gateway accepts.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::codec::{Field, Table};
use super::naming;
use super::resources::{binding_target, exchange_kind, queue_spec};

/// How serious a finding is: an `Error` is a declaration the gateway refuses (the application fails at start); a
/// `Warning` works, but not as on RabbitMQ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

/// One thing the check found, about one queue, exchange, binding or policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    /// What it is about: `queue orders`, `exchange events`, `binding events -> orders`, `policy ttl`.
    pub subject: String,
    pub message: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{level}: {}: {}", self.subject, self.message)
    }
}

/// The whole report: every finding, and how many resources were read.
#[derive(Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub queues: usize,
    pub exchanges: usize,
    pub bindings: usize,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count()
    }

    fn add(&mut self, severity: Severity, subject: String, message: impl Into<String>) {
        self.findings.push(Finding {
            severity,
            subject,
            message: message.into(),
        });
    }
}

/// Checks the text of an exported definitions file. Fails only when the text is not the JSON of such a file.
pub fn check(text: &str, dead_letter_suffix: &str) -> Result<Report, String> {
    let root: Value =
        serde_json::from_str(text).map_err(|e| format!("not a JSON definitions file: {e}"))?;
    if !root.is_object() {
        return Err("not a definitions file: the JSON is not an object".into());
    }
    let list = |key: &str| -> Vec<Value> {
        root.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut report = Report::default();
    let queues = list("queues");
    let exchanges = list("exchanges");
    let bindings = list("bindings");
    report.queues = queues.len();
    report.exchanges = exchanges.len();
    report.bindings = bindings.len();

    let mut vhosts: Vec<String> = queues
        .iter()
        .chain(&exchanges)
        .chain(&bindings)
        .filter_map(|v| v.get("vhost").and_then(Value::as_str))
        .filter(|v| *v != "/")
        .map(str::to_owned)
        .collect();
    vhosts.sort();
    vhosts.dedup();
    for vhost in vhosts {
        report.add(
            Severity::Error,
            format!("vhost {vhost}"),
            "only the virtual host `/` exists in Taba (connection.open answers 530); move these resources to `/`",
        );
    }

    let queue_names: Vec<&str> = queues
        .iter()
        .filter_map(|q| q.get("name").and_then(Value::as_str))
        .collect();
    let mut topics: HashMap<String, &str> = HashMap::new();
    for q in &queues {
        let name = q.get("name").and_then(Value::as_str).unwrap_or_default();
        let subject = format!("queue {name}");
        let topic = naming::queue_topic(name, dead_letter_suffix);
        if let Some(other) = topics.insert(topic.clone(), name) {
            report.add(
                Severity::Error,
                subject.clone(),
                format!("stored as the topic `{topic}`, the same as queue {other}: the second declaration is refused (406)"),
            );
        }
        let args = table(q.get("arguments"));
        let durable = q.get("durable").and_then(Value::as_bool).unwrap_or(true);
        let auto_delete = q
            .get("auto_delete")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match queue_spec(durable, auto_delete, &args) {
            Err(e) => report.add(Severity::Error, subject.clone(), e.text),
            Ok(spec) => {
                if let Some(dlq) = &spec.dead_letter_to
                    && !queue_names.contains(&dlq.as_str())
                {
                    report.add(
                        Severity::Error,
                        subject.clone(),
                        format!("its dead-letter queue {dlq} is not in the definitions: Taba needs it declared first"),
                    );
                }
                if !args.contains_key("x-delivery-limit") {
                    report.add(
                        Severity::Warning,
                        subject.clone(),
                        "no x-delivery-limit: Taba moves a message to the dead-letter after 1000 deliveries (RabbitMQ 4 quorum queues: 20)",
                    );
                }
                if args.contains_key("x-message-ttl") {
                    report.add(
                        Severity::Warning,
                        subject.clone(),
                        "x-message-ttl: an expired message is deleted, never dead-lettered",
                    );
                }
            }
        }
    }

    let mut kinds: BTreeMap<String, String> = BTreeMap::new();
    for e in &exchanges {
        let name = e.get("name").and_then(Value::as_str).unwrap_or_default();
        let kind = e.get("type").and_then(Value::as_str).unwrap_or_default();
        let subject = format!("exchange {name}");
        if name.starts_with("amq.") {
            kinds.insert(name.to_owned(), kind.to_owned());
            continue;
        }
        // The bindings of a delayed exchange route as its x-delayed-type (D355).
        match exchange_kind(kind, &table(e.get("arguments"))) {
            Ok(routing) => {
                kinds.insert(name.to_owned(), routing);
            }
            Err(e) => {
                kinds.insert(name.to_owned(), kind.to_owned());
                report.add(Severity::Error, subject.clone(), e.text);
            }
        }
        if e.get("internal").and_then(Value::as_bool) == Some(true) {
            report.add(
                Severity::Warning,
                subject,
                "internal: Taba lets a client publish to it",
            );
        }
    }

    for b in &bindings {
        let source = b.get("source").and_then(Value::as_str).unwrap_or_default();
        let destination = b
            .get("destination")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let to_exchange = b.get("destination_type").and_then(Value::as_str) == Some("exchange");
        let subject = format!("binding {source} -> {destination}");
        if source.is_empty() {
            continue;
        }
        let kind = kinds
            .get(source)
            .cloned()
            .or_else(|| builtin_kind(source).map(str::to_owned));
        let Some(kind) = kind else {
            report.add(
                Severity::Error,
                subject,
                format!("the exchange {source} is not in the definitions"),
            );
            continue;
        };
        let key = b
            .get("routing_key")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let field = if to_exchange { "distributor" } else { "queue" };
        if let Err(e) = binding_target(&kind, (field, destination), key, &table(b.get("arguments")))
        {
            report.add(Severity::Error, subject, e.text);
        }
    }

    for p in list("policies") {
        let name = p.get("name").and_then(Value::as_str).unwrap_or_default();
        let keys: Vec<String> = p
            .get("definition")
            .and_then(Value::as_object)
            .map(|d| d.keys().cloned().collect())
            .unwrap_or_default();
        report.add(
            Severity::Warning,
            format!("policy {name}"),
            format!(
                "policies are not applied by the gateway ({}); declare them as queue arguments",
                keys.join(", ")
            ),
        );
    }

    report.add(
        Severity::Warning,
        "order".into(),
        "a Taba queue does not keep the order of a RabbitMQ queue (doc 39, \"Order\"): an application that relies on it, often one consumer with prefetch 1, processes out of order without any error",
    );
    report.findings.sort_by_key(|a| a.severity);
    Ok(report)
}

/// The exchanges every RabbitMQ has, and their kinds.
fn builtin_kind(name: &str) -> Option<&'static str> {
    match name {
        "amq.direct" => Some("direct"),
        "amq.fanout" => Some("fanout"),
        "amq.topic" => Some("topic"),
        "amq.headers" | "amq.match" => Some("headers"),
        _ => None,
    }
}

/// The arguments of the export (JSON) as the field table a client would send.
fn table(value: Option<&Value>) -> Table {
    value
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), field(v))).collect())
        .unwrap_or_default()
}

fn field(value: &Value) -> Field {
    match value {
        Value::Bool(b) => Field::Bool(*b),
        Value::Number(n) => n
            .as_i64()
            .map(Field::I64)
            .unwrap_or_else(|| Field::F64(n.as_f64().unwrap_or_default())),
        Value::String(s) => Field::LongString(s.clone().into_bytes()),
        Value::Array(items) => Field::Array(items.iter().map(field).collect()),
        Value::Object(_) => Field::Table(table(Some(value))),
        Value::Null => Field::Void,
    }
}

#[cfg(test)]
mod tests;
