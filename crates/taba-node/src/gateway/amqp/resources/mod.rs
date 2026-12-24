//! Queues, exchanges, bindings and publications of AMQP as calls to the client API (doc 39, "AMQP exchanges and
//! queues"). The durable state lives in Taba: a queue is a topic, an exchange a distributor with the `-exchange` suffix,
//! a binding one exact target of the distributor; what a topic has no field for goes in `amqp.*` tags.
//!
//! **Golden rule (as the SNS refusals):** what has no faithful translation is refused at the declaration, naming the
//! argument (`406 PRECONDITION_FAILED`). Failing at startup beats degrading in production.

use std::collections::BTreeMap;

use axum::http::Method;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use super::codec::{Field, Table};
use super::naming;
use super::{AmqpError, code};
use crate::gateway::backend::{Backend, Caller, Failure, Reply};

/// The highest `maxDeliveries` of a Taba queue, and the one a queue without `x-delivery-limit` gets (RMQ-10).
pub const DELIVERY_LIMIT_DEFAULT: u64 = 1000;
/// The shortest `ttl` of a topic and the shortest idle time of a volatile one, in seconds.
const MIN_SECONDS: u64 = 60;
/// The longest `ttl`, 365 days.
const MAX_TTL_SECONDS: u64 = 365 * 24 * 3600;

/// The exchanges every broker has, created as distributors the first time they are used.
pub const STANDARD_EXCHANGES: [(&str, &str); 5] = [
    ("amq.direct", "direct"),
    ("amq.fanout", "fanout"),
    ("amq.topic", "topic"),
    ("amq.headers", "headers"),
    ("amq.match", "headers"),
];

/// What the gateway needs of the node's configuration to name things.
#[derive(Debug, Clone)]
pub struct Names {
    /// `topics.dead-letter.suffix`.
    pub dead_letter_suffix: String,
}

impl Names {
    pub fn queue(&self, name: &str) -> String {
        naming::queue_topic(name, &self.dead_letter_suffix)
    }

    pub fn exchange(&self, name: &str) -> String {
        naming::exchange_topic(name, &self.dead_letter_suffix)
    }

    pub fn dead_letter_of(&self, topic: &str) -> String {
        format!("{topic}{}", self.dead_letter_suffix)
    }
}

/// A queue as the gateway reads it.
#[derive(Debug, Clone, Default)]
pub struct QueueInfo {
    pub topic: String,
    /// The AMQP name the queue was declared with, when the tag holds it.
    pub original: Option<String>,
    pub tags: BTreeMap<String, String>,
    /// A stream queue (`x-queue-type: stream`, STR-10): a Taba stream, read by offset.
    pub stream: bool,
    /// The partitions of a stream (a stream queue has one); `0` for a queue.
    pub partitions: u64,
}

impl QueueInfo {
    /// The source whose dead-letter this queue also serves (the alias of a dead-letter exchange), as a topic.
    pub fn dead_letter_source(&self) -> Option<&str> {
        self.tags.get("amqp.dlqof").map(String::as_str)
    }
}

fn tags_of(topic: &Value) -> BTreeMap<String, String> {
    topic
        .get("tags")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

/// A queue declaration, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSpec {
    pub ttl_secs: Option<u64>,
    pub max_deliveries: u64,
    /// Volatile with this idle time (`x-expires`, `auto-delete`).
    pub idle_secs: Option<u64>,
    /// The dead-letter alias: the AMQP name of the queue the rejected messages go to.
    pub dead_letter_to: Option<String>,
    /// What tells a redeclaration with other flags or arguments.
    pub fingerprint: String,
    /// A stream queue: a Taba stream of one partition (STR-10).
    pub stream: Option<StreamQueue>,
}

/// What a stream queue's arguments become (`x-max-age` → `ttl`, `x-max-length-bytes` → `maxBytes`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamQueue {
    pub ttl_secs: Option<u64>,
    pub max_bytes: Option<u64>,
}

/// The arguments of a stream queue Taba reads; the others are refused, naming them.
const STREAM_ARGS: [&str; 3] = ["x-queue-type", "x-max-age", "x-max-length-bytes"];
/// The arguments of a stream queue that only matter to RabbitMQ's own storage and placement: accepted and ignored.
const STREAM_IGNORED: [&str; 4] = [
    "x-stream-max-segment-size-bytes",
    "x-initial-cluster-size",
    "x-queue-leader-locator",
    "x-stream-filter-size-bytes",
];

/// `x-max-age` of RabbitMQ (`7D`, `12h`...: `Y`, `M`, `D`, `h`, `m`, `s`) in seconds.
pub fn max_age_secs(text: &str) -> Option<u64> {
    let unit = text.chars().last()?;
    let number: u64 = text[..text.len() - unit.len_utf8()].parse().ok()?;
    let per = match unit {
        'Y' => 365 * 24 * 3600,
        'M' => 30 * 24 * 3600,
        'D' => 24 * 3600,
        'h' => 3600,
        'm' => 60,
        's' => 1,
        _ => return None,
    };
    number.checked_mul(per)
}

/// A `queue.declare` with `x-queue-type: stream`: durable, not auto-delete, and only the arguments a stream has.
fn stream_spec(durable: bool, auto_delete: bool, args: &Table) -> Result<QueueSpec, AmqpError> {
    if !durable {
        return Err(refuse("durable", "a stream queue is durable"));
    }
    if auto_delete {
        return Err(refuse("auto_delete", "a stream queue is not auto-delete"));
    }
    if let Some(other) = args
        .keys()
        .find(|k| !STREAM_ARGS.contains(&k.as_str()) && !STREAM_IGNORED.contains(&k.as_str()))
    {
        return Err(refuse(other, "not supported on a stream queue"));
    }
    let ttl_secs = match str_arg(args, "x-max-age")? {
        None => None,
        Some(text) => {
            let secs = max_age_secs(text)
                .ok_or_else(|| refuse("x-max-age", "a number and one of Y, M, D, h, m, s"))?;
            if !(MIN_SECONDS..=MAX_TTL_SECONDS).contains(&secs) {
                return Err(refuse(
                    "x-max-age",
                    "Taba keeps a stream from 60 s to 365 days",
                ));
            }
            Some(secs)
        }
    };
    let max_bytes = match int_arg(args, "x-max-length-bytes")? {
        None => None,
        Some(n) if n > 0 => Some(n.unsigned_abs()),
        Some(_) => return Err(refuse("x-max-length-bytes", "must be positive")),
    };
    Ok(QueueSpec {
        ttl_secs: None,
        max_deliveries: 0,
        idle_secs: None,
        dead_letter_to: None,
        fingerprint: naming::fingerprint(&format!(
            "durable={durable};autoDelete={auto_delete};{}",
            canonical(args)
        )),
        stream: Some(StreamQueue {
            ttl_secs,
            max_bytes,
        }),
    })
}

fn refuse(argument: &str, why: &str) -> AmqpError {
    AmqpError::channel(
        code::PRECONDITION_FAILED,
        &format!("PRECONDITION_FAILED - {argument}: {why} (doc 39)"),
    )
}

fn int_arg(args: &Table, key: &str) -> Result<Option<i64>, AmqpError> {
    match args.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| refuse(key, "an integer is expected")),
    }
}

fn str_arg<'a>(args: &'a Table, key: &str) -> Result<Option<&'a str>, AmqpError> {
    match args.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_str()
            .map(Some)
            .ok_or_else(|| refuse(key, "a string is expected")),
    }
}

/// A stable text of a field table, for the fingerprint.
fn canonical(args: &Table) -> String {
    args.iter()
        .map(|(k, v)| format!("{k}={v:?}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Checks the flags and arguments of a `queue.declare` and translates them (section 5.5 of doc 39).
pub fn queue_spec(durable: bool, auto_delete: bool, args: &Table) -> Result<QueueSpec, AmqpError> {
    match str_arg(args, "x-queue-type")? {
        None | Some("classic" | "quorum") => {}
        Some("stream") => return stream_spec(durable, auto_delete, args),
        Some(_) => return Err(refuse("x-queue-type", "unknown queue type")),
    }
    for refused in [
        "x-max-priority",
        "x-max-length",
        "x-max-length-bytes",
        "x-overflow",
        "x-single-active-consumer",
        "x-dead-letter-strategy",
    ] {
        if args.contains_key(refused) {
            return Err(refuse(refused, "not supported by Taba"));
        }
    }
    let max_deliveries = match int_arg(args, "x-delivery-limit")? {
        None => DELIVERY_LIMIT_DEFAULT,
        Some(n) if n >= 0 => u64::try_from(n).unwrap_or(0).saturating_add(1),
        Some(_) => return Err(refuse("x-delivery-limit", "must not be negative")),
    };
    if max_deliveries > DELIVERY_LIMIT_DEFAULT {
        return Err(refuse("x-delivery-limit", "at most 999 in Taba"));
    }
    let ttl_secs = match int_arg(args, "x-message-ttl")? {
        None => None,
        Some(ms) => {
            let secs = u64::try_from(ms).unwrap_or(0).div_ceil(1000);
            if !(MIN_SECONDS..=MAX_TTL_SECONDS).contains(&secs) {
                return Err(refuse(
                    "x-message-ttl",
                    "Taba keeps messages from 60 s to 365 days",
                ));
            }
            Some(secs)
        }
    };
    let idle_secs = match int_arg(args, "x-expires")? {
        Some(ms) if ms > 0 => Some(
            u64::try_from(ms)
                .unwrap_or(0)
                .div_ceil(1000)
                .max(MIN_SECONDS),
        ),
        Some(_) => return Err(refuse("x-expires", "must be positive")),
        None if auto_delete => Some(MIN_SECONDS),
        None => None,
    };
    let dead_letter_to = match str_arg(args, "x-dead-letter-exchange")? {
        None => None,
        Some("") => match str_arg(args, "x-dead-letter-routing-key")? {
            Some(key) if !key.is_empty() => Some(key.to_owned()),
            _ => {
                return Err(refuse(
                    "x-dead-letter-exchange",
                    "the default exchange needs x-dead-letter-routing-key naming the dead-letter queue",
                ));
            }
        },
        Some(_) => {
            return Err(refuse(
                "x-dead-letter-exchange",
                "only the default exchange with x-dead-letter-routing-key (one dead-letter queue)",
            ));
        }
    };
    let fingerprint = naming::fingerprint(&format!(
        "durable={durable};autoDelete={auto_delete};{}",
        canonical(args)
    ));
    Ok(QueueSpec {
        ttl_secs,
        max_deliveries,
        idle_secs,
        dead_letter_to,
        fingerprint,
        stream: None,
    })
}

/// The exchange types a distributor routes as.
const ROUTING_KINDS: [&str; 4] = ["fanout", "direct", "topic", "headers"];

/// The type of the delayed-message plugin (D355): routed as its `x-delayed-type`, each publication held `x-delay` ms.
pub const DELAYED: &str = "x-delayed-message";

/// The kind of an exchange, checked, as the kind its bindings route by: the four of AMQP, and `x-delayed-message`
/// with the `x-delayed-type` it routes as; the other plugins' types are refused at the channel, anything else closes
/// the connection (`503 COMMAND_INVALID`, as RabbitMQ).
pub fn exchange_kind(kind: &str, args: &Table) -> Result<String, AmqpError> {
    let routing = match kind {
        k if ROUTING_KINDS.contains(&k) => k.to_owned(),
        DELAYED => match str_arg(args, "x-delayed-type")? {
            Some(t) if ROUTING_KINDS.contains(&t) => t.to_owned(),
            _ => {
                return Err(refuse(
                    "x-delayed-type",
                    "an x-delayed-message exchange needs x-delayed-type fanout, direct, topic or headers",
                ));
            }
        },
        "x-consistent-hash" | "x-modulus-hash" | "x-random" | "x-jms-topic" => {
            return Err(refuse(
                "type",
                &format!("the exchange type {kind} is not supported"),
            ));
        }
        _ => {
            return Err(AmqpError::connection(
                code::COMMAND_INVALID,
                &format!("COMMAND_INVALID - unknown exchange type '{kind}'"),
            ));
        }
    };
    if args.contains_key("alternate-exchange") {
        return Err(refuse("alternate-exchange", "not supported by Taba"));
    }
    Ok(routing)
}

/// The `delaySeconds` of a publication to a delayed exchange: its `x-delay` header in milliseconds, rounded up to
/// whole seconds; none, zero, negative or not an integer is no delay, as the plugin does.
pub fn delay_secs(headers: Option<&Table>) -> u64 {
    headers
        .and_then(|h| h.get("x-delay"))
        .and_then(Field::as_i64)
        .filter(|ms| *ms > 0)
        .map_or(0, |ms| ms.unsigned_abs().div_ceil(1000))
}

/// An exchange as the gateway reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeInfo {
    /// Its distributor.
    pub topic: String,
    /// The kind its bindings route by (`x-delayed-type` for a delayed one).
    pub kind: String,
    /// An `x-delayed-message` exchange: each publication waits its `x-delay`.
    pub delayed: bool,
}

/// The target of a binding, as the client API takes it.
pub fn binding_target(
    kind: &str,
    destination: (&str, &str),
    routing_key: &str,
    args: &Table,
) -> Result<Value, AmqpError> {
    let mut t = Map::new();
    t.insert(destination.0.into(), json!(destination.1));
    match kind {
        "fanout" => {
            t.insert("match".into(), json!("all"));
        }
        "direct" => {
            t.insert("match".into(), json!("exact"));
            t.insert("pattern".into(), json!(routing_key));
        }
        "topic" => {
            let pattern = crate::gateway::routing::from_amqp(routing_key)
                .ok_or_else(|| refuse("routing key", "`*` and `#` only as whole words"))?;
            t.insert("match".into(), json!("topic"));
            t.insert("pattern".into(), json!(pattern));
        }
        _ => {
            let all = match str_arg(args, "x-match")? {
                None | Some("all" | "all-with-x") => true,
                Some("any" | "any-with-x") => false,
                Some(_) => return Err(refuse("x-match", "use all or any")),
            };
            let headers: Map<String, Value> = args
                .iter()
                .filter(|(k, _)| !k.starts_with("x-"))
                .map(|(k, v)| (k.clone(), json!(header_text(v))))
                .collect();
            t.insert("match".into(), json!("headers"));
            t.insert("headers".into(), Value::Object(headers));
            t.insert(
                "headersMatch".into(),
                json!(if all { "all" } else { "any" }),
            );
        }
    }
    Ok(Value::Object(t))
}

/// A header value as the text a headers target compares.
pub fn header_text(field: &Field) -> String {
    match field {
        Field::Bool(b) => b.to_string(),
        Field::F32(v) => v.to_string(),
        Field::F64(v) => v.to_string(),
        other => other
            .as_str()
            .map(str::to_owned)
            .or_else(|| other.as_i64().map(|i| i.to_string()))
            .unwrap_or_default(),
    }
}

/// The calls of one connection.
pub struct Api<'a> {
    pub backend: &'a Backend,
    pub caller: &'a Caller,
    pub names: &'a Names,
}

impl Api<'_> {
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Reply, AmqpError> {
        self.backend
            .json(self.caller, method, path, body)
            .await
            .map_err(AmqpError::from)
    }

    async fn ok(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, AmqpError> {
        let reply = self.call(method, path, body).await?;
        if reply.is_success() {
            Ok(reply.json())
        } else {
            Err(reply.failure().into())
        }
    }

    /// The topic, or `None` when it does not exist.
    pub async fn topic(&self, topic: &str) -> Result<Option<Value>, AmqpError> {
        let reply = self
            .call(Method::GET, &format!("/topics/{topic}"), None)
            .await?;
        if reply.status == 404 {
            return Ok(None);
        }
        if !reply.is_success() {
            return Err(reply.failure().into());
        }
        Ok(Some(reply.json()))
    }

    /// The queue an AMQP name stands for; `404 NOT_FOUND` when there is none (or another AMQP name owns the topic).
    pub async fn queue(&self, name: &str) -> Result<QueueInfo, AmqpError> {
        let topic = self.names.queue(name);
        let not_found = || {
            AmqpError::channel(
                code::NOT_FOUND,
                &format!("NOT_FOUND - no queue '{name}' in vhost '/'"),
            )
        };
        let Some(value) = self.topic(&topic).await? else {
            return Err(not_found());
        };
        let stream = match value.get("type").and_then(Value::as_str) {
            Some("queue") => false,
            Some("stream") => true,
            _ => return Err(not_found()),
        };
        if value.get("deadLetter") == Some(&json!(true)) {
            return Err(not_found());
        }
        let tags = tags_of(&value);
        if tags
            .get("amqp.name")
            .is_some_and(|t| *t != naming::name_tag(name))
        {
            return Err(not_found());
        }
        Ok(QueueInfo {
            original: Some(name.to_owned()),
            topic,
            tags,
            stream,
            partitions: value.get("partitions").and_then(Value::as_u64).unwrap_or(0),
        })
    }

    /// How many messages are ready in the topics (the approximate count of `queue.declare-ok`).
    pub async fn ready(&self, topics: &[String]) -> u32 {
        let mut total = 0i64;
        for topic in topics {
            if let Ok(stats) = self
                .ok(Method::GET, &format!("/stats/topics/{topic}"), None)
                .await
            {
                let depth = stats.get("depth").and_then(Value::as_i64).unwrap_or(0);
                let invisible = stats
                    .get("invisibleMessages")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                total += (depth - invisible.min(depth)).max(0);
            }
        }
        u32::try_from(total).unwrap_or(u32::MAX)
    }

    /// `queue.declare` of a named or server-named queue (not passive). Returns the queue.
    pub async fn declare_queue(
        &self,
        name: &str,
        spec: &QueueSpec,
    ) -> Result<QueueInfo, AmqpError> {
        let topic = self.names.queue(name);
        let mut tags = BTreeMap::from([
            ("amqp.name".to_owned(), naming::name_tag(name)),
            ("amqp.args".to_owned(), spec.fingerprint.clone()),
        ]);
        let dead_letter_topic = match &spec.dead_letter_to {
            Some(target) => {
                let t = self.names.queue(target);
                if t == topic {
                    return Err(refuse(
                        "x-dead-letter-routing-key",
                        "a queue cannot be its own dead-letter queue",
                    ));
                }
                tags.insert("amqp.dlq".into(), t.clone());
                Some(t)
            }
            None => None,
        };
        let kind = if spec.stream.is_some() {
            "stream"
        } else {
            "queue"
        };
        let mut body = match &spec.stream {
            Some(stream) => {
                let mut body =
                    json!({ "name": topic, "type": "stream", "partitions": 1, "tags": tags });
                if let Some(ttl) = stream.ttl_secs {
                    body["ttl"] = json!(ttl);
                }
                if let Some(max) = stream.max_bytes {
                    body["maxBytes"] = json!(max);
                }
                body
            }
            None => {
                json!({ "name": topic, "type": "queue", "tags": tags, "maxDeliveries": spec.max_deliveries })
            }
        };
        if let Some(ttl) = spec.ttl_secs {
            body["ttl"] = json!(ttl);
        }
        if let Some(idle) = spec.idle_secs {
            body["volatile"] = json!(true);
            body["idleTimeout"] = json!(idle);
        }
        // The dead-letter queue must exist and serve no other source, before the source is created.
        if let Some(dlq) = &dead_letter_topic {
            self.claim_dead_letter(dlq, &topic).await?;
        }
        let reply = self.call(Method::POST, "/topics", Some(&body)).await?;
        if reply.is_success() {
            return Ok(QueueInfo {
                topic,
                original: Some(name.to_owned()),
                tags,
                stream: spec.stream.is_some(),
                partitions: u64::from(spec.stream.is_some()),
            });
        }
        if reply.error_code().as_deref() != Some("topic.already-exists") {
            return Err(reply.failure().into());
        }
        // It exists: the same declaration is fine, another one is refused.
        let existing = self.topic(&topic).await?.unwrap_or(Value::Null);
        if existing.get("type").and_then(Value::as_str) != Some(kind) {
            return Err(refuse("name", "a topic of another type has this name"));
        }
        let existing_tags = tags_of(&existing);
        if existing_tags
            .get("amqp.name")
            .is_some_and(|t| *t != naming::name_tag(name))
        {
            return Err(refuse(
                "name",
                &format!("another AMQP name already became the topic '{topic}'"),
            ));
        }
        if existing_tags
            .get("amqp.args")
            .is_some_and(|f| *f != spec.fingerprint)
        {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - inequivalent arg or flag for queue '{name}' in vhost '/'"
                ),
            ));
        }
        Ok(QueueInfo {
            topic,
            original: Some(name.to_owned()),
            tags: existing_tags,
            stream: spec.stream.is_some(),
            partitions: existing
                .get("partitions")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        })
    }

    /// Marks `dlq` as the dead-letter alias of `source` (one source per queue, PRB-096).
    async fn claim_dead_letter(&self, dlq: &str, source: &str) -> Result<(), AmqpError> {
        let Some(value) = self.topic(dlq).await? else {
            return Err(AmqpError::channel(
                code::NOT_FOUND,
                "NOT_FOUND - declare the dead-letter queue before the queue that names it (doc 39)",
            ));
        };
        let mut tags = tags_of(&value);
        match tags.get("amqp.dlqof") {
            Some(current) if current == source => return Ok(()),
            Some(_) => {
                return Err(refuse(
                    "x-dead-letter-routing-key",
                    "the dead-letter queue already serves another queue (one source per queue in Taba)",
                ));
            }
            None => {}
        }
        tags.insert("amqp.dlqof".into(), source.to_owned());
        self.ok(
            Method::PATCH,
            &format!("/topics/{dlq}"),
            Some(&json!({ "tags": tags })),
        )
        .await
        .map(|_| ())
    }

    /// `queue.delete`: the ready count it had, `0` when it did not exist.
    pub async fn delete_queue(&self, name: &str) -> Result<u32, AmqpError> {
        let info = match self.queue(name).await {
            Ok(info) => info,
            Err(e) if e.code == code::NOT_FOUND => return Ok(0),
            Err(e) => return Err(e),
        };
        let count = self.ready(std::slice::from_ref(&info.topic)).await;
        let reply = self
            .call(Method::DELETE, &format!("/topics/{}", info.topic), None)
            .await?;
        if !reply.is_success() && reply.status != 404 {
            return Err(reply.failure().into());
        }
        // The dead-letter queue it used is free again.
        if let Some(dlq) = info.tags.get("amqp.dlq")
            && let Ok(Some(value)) = self.topic(dlq).await
        {
            let mut tags = tags_of(&value);
            if tags.get("amqp.dlqof") == Some(&info.topic) {
                tags.remove("amqp.dlqof");
                let _ = self
                    .call(
                        Method::PATCH,
                        &format!("/topics/{dlq}"),
                        Some(&json!({ "tags": tags })),
                    )
                    .await;
            }
        }
        Ok(count)
    }

    /// `queue.purge`: how many were removed.
    pub async fn purge_queue(&self, name: &str) -> Result<u32, AmqpError> {
        let info = self.queue(name).await?;
        if info.stream {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - '{name}' is a stream: its records are removed by retention, not by queue.purge (doc 39)"
                ),
            ));
        }
        let out = self
            .ok(
                Method::DELETE,
                &format!("/topics/{}/messages", info.topic),
                None,
            )
            .await?;
        Ok(out
            .get("removed")
            .and_then(Value::as_u64)
            .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)))
    }

    /// The distributor of an exchange and its kind; the standard `amq.*` ones are created when first used.
    pub async fn exchange(&self, name: &str) -> Result<ExchangeInfo, AmqpError> {
        let topic = self.names.exchange(name);
        if let Some(value) = self.topic(&topic).await? {
            let tags = tags_of(&value);
            if let Some(kind) = tags.get("amqp.type") {
                let delayed = kind == DELAYED;
                let kind = if delayed {
                    tags.get("amqp.delayed-type").cloned().unwrap_or_default()
                } else {
                    kind.clone()
                };
                return Ok(ExchangeInfo {
                    topic,
                    kind,
                    delayed,
                });
            }
        }
        if let Some((_, kind)) = STANDARD_EXCHANGES.iter().find(|(n, _)| *n == name) {
            self.create_exchange(name, kind, None, "standard").await?;
            return Ok(ExchangeInfo {
                topic,
                kind: (*kind).to_owned(),
                delayed: false,
            });
        }
        Err(AmqpError::channel(
            code::NOT_FOUND,
            &format!("NOT_FOUND - no exchange '{name}' in vhost '/'"),
        ))
    }

    /// Creates the distributor of an exchange; `delayed_type` is the `x-delayed-type` of an `x-delayed-message` one.
    async fn create_exchange(
        &self,
        name: &str,
        kind: &str,
        delayed_type: Option<&str>,
        fingerprint: &str,
    ) -> Result<bool, AmqpError> {
        let topic = self.names.exchange(name);
        let mut body = json!({
            "name": topic,
            "type": "distributor",
            "tags": { "amqp.exchange": naming::name_tag(name), "amqp.type": kind, "amqp.args": fingerprint },
        });
        if let Some(routing) = delayed_type {
            body["tags"]["amqp.delayed-type"] = json!(routing);
        }
        let reply = self.call(Method::POST, "/topics", Some(&body)).await?;
        if reply.is_success() {
            return Ok(true);
        }
        if reply.error_code().as_deref() == Some("topic.already-exists") {
            return Ok(false);
        }
        Err(reply.failure().into())
    }

    /// `exchange.declare` (not passive).
    pub async fn declare_exchange(
        &self,
        name: &str,
        kind: &str,
        durable: bool,
        args: &Table,
    ) -> Result<(), AmqpError> {
        let routing = exchange_kind(kind, args)?;
        let standard = STANDARD_EXCHANGES.iter().find(|(n, _)| *n == name);
        if name.starts_with("amq.") && standard.is_none_or(|(_, k)| *k != kind) {
            return Err(AmqpError::channel(
                code::ACCESS_REFUSED,
                &format!(
                    "ACCESS_REFUSED - exchange name '{name}' contains reserved prefix 'amq.*'"
                ),
            ));
        }
        if name.is_empty() || standard.is_some() {
            return Ok(());
        }
        // RabbitMQ compares only the type and the flags of a redeclared exchange (and alternate-exchange, refused
        // above): its other arguments, x-delayed-type included, do not make it inequivalent, and the first ones stay.
        let fingerprint = naming::fingerprint(&format!("durable={durable};"));
        // An exchange declared before this rule has the arguments in its fingerprint.
        let with_args = naming::fingerprint(&format!("durable={durable};{}", canonical(args)));
        let delayed_type = (kind == DELAYED).then_some(routing.as_str());
        if self
            .create_exchange(name, kind, delayed_type, &fingerprint)
            .await?
        {
            return Ok(());
        }
        let existing = self
            .topic(&self.names.exchange(name))
            .await?
            .unwrap_or(Value::Null);
        let tags = tags_of(&existing);
        if tags.get("amqp.type").map(String::as_str) != Some(kind)
            || tags
                .get("amqp.args")
                .is_some_and(|f| *f != fingerprint && *f != with_args)
        {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - inequivalent arg 'type' for exchange '{name}' in vhost '/'"
                ),
            ));
        }
        Ok(())
    }

    pub async fn delete_exchange(&self, name: &str) -> Result<(), AmqpError> {
        if name.is_empty() || name.starts_with("amq.") {
            return Err(AmqpError::channel(
                code::ACCESS_REFUSED,
                &format!("ACCESS_REFUSED - operation not permitted on the exchange '{name}'"),
            ));
        }
        let reply = self
            .call(
                Method::DELETE,
                &format!("/topics/{}", self.names.exchange(name)),
                None,
            )
            .await?;
        if reply.is_success() || reply.status == 404 {
            Ok(())
        } else {
            Err(reply.failure().into())
        }
    }

    /// `queue.bind`/`queue.unbind` and `exchange.bind`/`exchange.unbind`: one target of the source's distributor.
    pub async fn bind(
        &self,
        add: bool,
        exchange: &str,
        destination: Destination<'_>,
        routing_key: &str,
        args: &Table,
    ) -> Result<(), AmqpError> {
        if exchange.is_empty() {
            return Err(AmqpError::channel(
                code::ACCESS_REFUSED,
                "ACCESS_REFUSED - operation not permitted on the default exchange",
            ));
        }
        let source = self.exchange(exchange).await?;
        let to = match destination {
            Destination::Queue(name) => ("queue", self.queue(name).await?.topic),
            Destination::Exchange(name) => ("distributor", self.exchange(name).await?.topic),
        };
        let target = binding_target(&source.kind, (to.0, &to.1), routing_key, args)?;
        let method = if add { Method::POST } else { Method::DELETE };
        let reply = self
            .call(
                method,
                &format!("/topics/{}/targets", source.topic),
                Some(&target),
            )
            .await?;
        if reply.is_success() || (!add && reply.status == 404) {
            Ok(())
        } else {
            Err(reply.failure().into())
        }
    }

    /// Publishes many messages to one target in one call of the client API (`POST …/messages/batch`), as the
    /// connection groups the publications that arrive together (D265). `topic` is the distributor of `exchange`, or
    /// the queue of the default exchange. One answer per message, in order, as `publish_to` would give it.
    pub async fn publish_batch(
        &self,
        exchange: &str,
        topic: &str,
        items: &[&Outgoing],
    ) -> Vec<Result<bool, AmqpError>> {
        let mut body = Vec::with_capacity(items.iter().map(|i| i.stored.body.len() + 64).sum());
        body.extend_from_slice(b"{\"messages\":[");
        for (n, item) in items.iter().enumerate() {
            if n > 0 {
                body.push(b',');
            }
            batch_item(&mut body, !exchange.is_empty(), item);
        }
        body.extend_from_slice(b"]}");
        let reply = self
            .backend
            .call(
                self.caller,
                Method::POST,
                &format!("/topics/{topic}/messages/batch"),
                Some("application/json"),
                body,
            )
            .await;
        let all =
            |result: &dyn Fn() -> Result<bool, AmqpError>| items.iter().map(|_| result()).collect();
        let reply = match reply {
            Ok(reply) => reply,
            Err(f) => return all(&|| Err(AmqpError::from(f.clone()))),
        };
        if reply.status == 404 {
            if exchange.is_empty() {
                return all(&|| Ok(false));
            }
            return all(&|| {
                Err(AmqpError::channel(
                    code::NOT_FOUND,
                    &format!("NOT_FOUND - no exchange '{exchange}' in vhost '/'"),
                ))
            });
        }
        if !reply.is_success() {
            return all(&|| Err(reply.failure().into()));
        }
        let results = reply.json();
        let results = results.get("results").and_then(Value::as_array);
        (0..items.len())
            .map(|n| {
                let result = results.and_then(|r| r.get(n)).unwrap_or(&Value::Null);
                let status = result.get("status").and_then(Value::as_u64).unwrap_or(500);
                if !(200..300).contains(&status) {
                    let error = result.get("error");
                    let text = |k: &str| {
                        error
                            .and_then(|e| e.get(k))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned()
                    };
                    return Err(AmqpError::from(Failure {
                        status: u16::try_from(status).unwrap_or(500),
                        code: text("code"),
                        message: text("message"),
                        retry_after: None,
                    }));
                }
                if exchange.is_empty() {
                    return Ok(true);
                }
                Ok(result.get("matched").and_then(Value::as_u64).unwrap_or(0) > 0)
            })
            .collect()
    }

    /// One message of the topic, delivered with `visibility_secs` (a `basic.get`), or `None`.
    pub async fn get_one(
        &self,
        topic: &str,
        visibility_secs: u64,
    ) -> Result<Option<Wire>, AmqpError> {
        let reply = self
            .call(
                Method::GET,
                &format!("/topics/{topic}/messages?maxMessages=1&waitTime=0&visibilityTimeout={visibility_secs}"),
                None,
            )
            .await?;
        if !reply.is_success() {
            return Err(reply.failure().into());
        }
        let page: Page = serde_json::from_slice(&reply.body).map_err(|_| {
            AmqpError::connection(code::INTERNAL_ERROR, "INTERNAL_ERROR - unreadable delivery")
        })?;
        Ok(page.messages.into_iter().next())
    }
}

/// Where a binding sends what it matches.
#[derive(Debug, Clone, Copy)]
pub enum Destination<'a> {
    Queue(&'a str),
    Exchange(&'a str),
}

/// A message of `GET .../messages`, with the body exactly as it was stored.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wire {
    pub id: String,
    pub body: Box<serde_json::value::RawValue>,
    pub content_type: String,
    pub body_encoding: Option<String>,
    pub receipt_token: String,
    pub delivery_count: u32,
    pub published_at: String,
    pub dead_letter_reason: Option<String>,
    pub dead_lettered_at: Option<String>,
}

#[derive(serde::Deserialize)]
struct Page {
    messages: Vec<Wire>,
}

/// Percent-encoding of a query value.
/// A publication on its way to the client API: what the item of a batch carries.
pub struct Outgoing {
    pub routing_key: String,
    /// The `delaySeconds` of the publication (an `x-delayed-message` exchange, D355); `0` is none.
    pub delay_secs: u64,
    pub headers: Option<Table>,
    pub stored: super::message::Stored,
}

/// Writes one item of `POST …/messages/batch`: the body in the form the route reads (the JSON of the envelope as it
/// is, a text as a string, anything else in base64), and, on a distributor, the routing key and headers.
fn batch_item(out: &mut Vec<u8>, routed: bool, item: &Outgoing) {
    let content_type = item.stored.content_type.as_str();
    out.extend_from_slice(b"{\"body\":");
    if content_type.starts_with("application/json") {
        out.extend_from_slice(&item.stored.body);
    } else if let (true, Ok(text)) = (
        content_type.starts_with("text/"),
        std::str::from_utf8(&item.stored.body),
    ) {
        out.extend_from_slice(Value::from(text).to_string().as_bytes());
    } else {
        out.extend_from_slice(
            Value::from(STANDARD.encode(&item.stored.body))
                .to_string()
                .as_bytes(),
        );
        out.extend_from_slice(b",\"bodyEncoding\":\"base64\"");
    }
    out.extend_from_slice(b",\"contentType\":");
    out.extend_from_slice(Value::from(content_type).to_string().as_bytes());
    if item.delay_secs > 0 {
        out.extend_from_slice(format!(",\"delaySeconds\":{}", item.delay_secs).as_bytes());
    }
    if routed {
        out.extend_from_slice(b",\"routingKey\":");
        out.extend_from_slice(
            Value::from(item.routing_key.as_str())
                .to_string()
                .as_bytes(),
        );
        if let Some(h) = &item.headers {
            out.extend_from_slice(b",\"routingHeaders\":");
            out.extend_from_slice(routing_headers(h).to_string().as_bytes());
        }
    }
    out.push(b'}');
}

/// One item of the `publish` of `POST /transactions`: a batch item with its topic.
pub fn transaction_item(topic: &str, routed: bool, item: &Outgoing) -> Vec<u8> {
    let mut out = Vec::with_capacity(item.stored.body.len() + 128);
    batch_item(&mut out, routed, item);
    let topic = format!("{{\"topic\":{},", Value::from(topic));
    out.splice(..1, topic.into_bytes());
    out
}

/// The text headers a distributor's exact targets read (`routingHeaders`).
fn routing_headers(h: &Table) -> Value {
    Value::Object(
        h.iter()
            .map(|(k, v)| (k.clone(), json!(header_text(v))))
            .collect(),
    )
}

impl From<Failure> for AmqpError {
    /// A failure of the client API as the AMQP reply code: a missing or forbidden thing closes the channel, an error of
    /// the node closes the connection.
    fn from(f: Failure) -> Self {
        let text = format!("{} - {}", f.code, f.message);
        match f.status {
            401 | 403 => {
                AmqpError::channel(code::ACCESS_REFUSED, &format!("ACCESS_REFUSED - {text}"))
            }
            404 => AmqpError::channel(code::NOT_FOUND, &format!("NOT_FOUND - {text}")),
            400 | 409 | 413 | 415 => AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!("PRECONDITION_FAILED - {text}"),
            ),
            429 | 503 => {
                AmqpError::channel(code::RESOURCE_ERROR, &format!("RESOURCE_ERROR - {text}"))
            }
            _ => AmqpError::connection(code::INTERNAL_ERROR, &format!("INTERNAL_ERROR - {text}")),
        }
    }
}

#[cfg(test)]
mod tests;
