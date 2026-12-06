//! `CreateTopics` v0 to v4, `DeleteTopics` v0 to v3 and `CreatePartitions` v0 and v1: the topic routes of the client
//! API. A Kafka topic is created as a stream; `num_partitions` `-1` is the server's `stream.partitions.default`, the
//! replication factor and the replica assignments are the ring's (ignored), and the configurations Taba has a key for
//! become the stream's fields: `cleanup.policy` is `cleanupPolicy`, `retention.ms` is `ttl` (in seconds, rounded up),
//! `retention.bytes` is `maxBytes`, `max.message.bytes` is `maxMessageBytes`, and `local.retention.ms` and
//! `local.retention.bytes` (tiered storage) are `localTtl` and `localMaxBytes`. A compacted topic has no retention by
//! age or size. Any other configuration is ignored.

use axum::http::Method;
use serde_json::{Map, Value, json};

use super::Ctx;
use crate::core::topic::CleanupPolicy;
use crate::gateway::amqp::naming;
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{NAME_TAG, code_of_failure, error};

struct NewTopic {
    name: String,
    partitions: i32,
    configs: Vec<(String, Option<String>)>,
}

/// The body of `POST /topics` with the Taba name of a Kafka topic, and the original in the tag `kafka.name` when
/// the two differ.
pub fn named(ctx: &Ctx<'_>, name: &str, mut body: Value) -> Value {
    let topic = ctx.kafka.topic_of(name);
    if topic != name {
        body["tags"] = json!({ NAME_TAG: naming::name_tag(name) });
    }
    body["name"] = json!(topic);
    body
}

/// The body of `POST /topics` for a Kafka topic, or the error of a configuration Taba cannot take.
pub fn stream_body(
    name: &str,
    partitions: i32,
    configs: &[(String, Option<String>)],
) -> std::result::Result<Value, (i16, String)> {
    let mut body = Map::new();
    body.insert("name".into(), json!(name));
    body.insert("type".into(), json!("stream"));
    if partitions > 0 {
        body.insert("partitions".into(), json!(partitions));
    } else if partitions == 0 || partitions < -1 {
        return Err((
            error::INVALID_PARTITIONS,
            "The number of partitions must be at least 1.".into(),
        ));
    }
    let mut policy = CleanupPolicy::Delete;
    for (key, value) in configs {
        if key == "cleanup.policy"
            && let Some(value) = value
        {
            let value: String = value.chars().filter(|c| !c.is_whitespace()).collect();
            policy = CleanupPolicy::parse(&value).ok_or_else(|| {
                (
                    error::INVALID_CONFIG,
                    "`cleanup.policy` is `delete`, `compact` or both.".to_owned(),
                )
            })?;
        }
    }
    if policy != CleanupPolicy::Delete {
        body.insert("cleanupPolicy".into(), json!(policy.as_str()));
    }
    for (key, value) in configs {
        let Some(value) = value else { continue };
        if !policy.deletes() && key.contains("retention.") {
            continue;
        }
        let number = |field: &str| {
            value
                .parse::<i64>()
                .map_err(|_| (error::INVALID_CONFIG, format!("`{key}` is not a number.")))
                .map(|n| (field.to_owned(), n))
        };
        let (field, n) = match key.as_str() {
            "retention.ms" | "local.retention.ms" => {
                let (f, ms) = number(if key == "retention.ms" {
                    "ttl"
                } else {
                    "localTtl"
                })?;
                // `-1` is no limit and `-2` is "as the retention": neither is a field.
                if ms < 0 {
                    continue;
                }
                (f, ms.saturating_add(999) / 1000)
            }
            "retention.bytes" | "local.retention.bytes" => {
                let (f, n) = number(if key == "retention.bytes" {
                    "maxBytes"
                } else {
                    "localMaxBytes"
                })?;
                if n < 0 {
                    continue;
                }
                (f, n)
            }
            "max.message.bytes" => number("maxMessageBytes")?,
            _ => continue,
        };
        body.insert(field, json!(n));
    }
    Ok(Value::Object(body))
}

pub async fn create_topics(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let partitions = r.i32()?;
        let _replication = r.i16()?;
        let _assignments = r.array(false, |r| {
            let _partition = r.i32()?;
            r.array(false, Reader::i32)
        })?;
        let configs = r.array(false, |r| Ok((r.string(false)?, r.nullable_string(false)?)))?;
        Ok(NewTopic {
            name,
            partitions,
            configs,
        })
    })?;
    let _timeout = r.i32()?;
    let validate_only = if v >= 1 { r.bool()? } else { false };
    let calls = topics.iter().map(|topic| async move {
        let body = match stream_body(&topic.name, topic.partitions, &topic.configs) {
            Ok(body) => named(ctx, &topic.name, body),
            Err((code, message)) => return (code, Some(message)),
        };
        if validate_only {
            return (error::NONE, None);
        }
        match ctx
            .kafka
            .backend
            .ok_json(ctx.caller, Method::POST, "/topics", Some(&body))
            .await
        {
            Ok(_) => (error::NONE, None),
            Err(f) => (code_of_failure(&f), Some(f.message)),
        }
    });
    let results = futures_util::future::join_all(calls).await;
    let mut w = Writer::new();
    if v >= 2 {
        w.i32(0);
    }
    w.array_len(topics.len(), false);
    for (topic, (code, message)) in topics.iter().zip(&results) {
        w.string(&topic.name, false).i16(*code);
        if v >= 1 {
            w.nullable_string(message.as_deref(), false);
        }
    }
    Ok(w.buf)
}

pub async fn delete_topics(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let names = r.array(false, |r| r.string(false))?;
    let _timeout = r.i32()?;
    let calls = names.iter().map(|name| async move {
        let path = ctx.kafka.topic_path(name);
        // Only a stream: a queue or a distributor with the same name is not a Kafka topic.
        match ctx
            .kafka
            .backend
            .ok_json(ctx.caller, Method::GET, &path, None)
            .await
        {
            Ok(topic) if topic["type"] != "stream" => return error::UNKNOWN_TOPIC_OR_PARTITION,
            Err(f) => return code_of_failure(&f),
            Ok(_) => {}
        }
        match ctx
            .kafka
            .backend
            .json(ctx.caller, Method::DELETE, &path, None)
            .await
        {
            Ok(reply) if reply.is_success() => error::NONE,
            Ok(reply) => code_of_failure(&reply.failure()),
            Err(f) => code_of_failure(&f),
        }
    });
    let results = futures_util::future::join_all(calls).await;
    let mut w = Writer::new();
    if v >= 1 {
        w.i32(0);
    }
    w.array_len(names.len(), false);
    for (name, code) in names.iter().zip(results) {
        w.string(name, false).i16(code);
    }
    Ok(w.buf)
}

pub async fn create_partitions(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let topics = r.array(false, |r| {
        let name = r.string(false)?;
        let count = r.i32()?;
        let _assignments = r.array(false, |r| r.array(false, Reader::i32))?;
        Ok((name, count))
    })?;
    let _timeout = r.i32()?;
    let validate_only = r.bool()?;
    let calls = topics.iter().map(|(name, count)| async move {
        if *count < 1 {
            return (
                error::INVALID_PARTITIONS,
                Some("At least one partition.".to_owned()),
            );
        }
        let path = ctx.kafka.topic_path(name);
        let current = match ctx
            .kafka
            .backend
            .ok_json(ctx.caller, Method::GET, &path, None)
            .await
        {
            Ok(topic) if topic["type"] == "stream" => topic["partitions"].as_i64().unwrap_or(1),
            Ok(_) => return (error::UNKNOWN_TOPIC_OR_PARTITION, None),
            Err(f) => return (code_of_failure(&f), Some(f.message)),
        };
        if i64::from(*count) <= current {
            return (
                error::INVALID_PARTITIONS,
                Some(format!(
                    "The topic already has {current} partitions; they only grow."
                )),
            );
        }
        if validate_only {
            return (error::NONE, None);
        }
        let body = json!({ "partitions": count });
        match ctx
            .kafka
            .backend
            .ok_json(ctx.caller, Method::PATCH, &path, Some(&body))
            .await
        {
            Ok(_) => (error::NONE, None),
            Err(f) => (code_of_failure(&f), Some(f.message)),
        }
    });
    let results = futures_util::future::join_all(calls).await;
    let mut w = Writer::new();
    w.i32(0);
    w.array_len(topics.len(), false);
    for ((name, _), (code, message)) in topics.iter().zip(&results) {
        w.string(name, false)
            .i16(*code)
            .nullable_string(message.as_deref(), false);
    }
    Ok(w.buf)
}
