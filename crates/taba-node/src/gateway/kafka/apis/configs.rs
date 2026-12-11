//! `DescribeConfigs` v0 to v3, `AlterConfigs` v0 and v1 and `IncrementalAlterConfigs` v0: the configurations of a
//! topic are the stream's fields, translated as `CreateTopics` translates them ([`stream_body`]) (PRB-145, D366).
//!
//! * A topic has six configurations: `cleanup.policy` (`cleanupPolicy`), `retention.ms` (`ttl`), `retention.bytes`
//!   (`maxBytes`), `max.message.bytes` (`maxMessageBytes`), `local.retention.ms` (`localTtl`) and
//!   `local.retention.bytes` (`localMaxBytes`). A field without a value is described with its default
//!   (`retention.ttl.default`, `message.max-bytes`, no limit) and the source `DEFAULT_CONFIG`.
//! * Changing them is a `PATCH /topics/{topic}`: `AlterConfigs` replaces the set (a configuration it leaves out
//!   returns to its default, but `cleanup.policy`), `IncrementalAlterConfigs` sets (`SET`) or clears (`DELETE`)
//!   one at a time. The `cleanup.policy` is chosen when the stream is created: a different value is `INVALID_CONFIG`. Any other
//!   configuration is ignored, as on creation; `APPEND` and `SUBTRACT` are `INVALID_CONFIG`.
//! * The broker (resource type 4) has no configuration to describe or change; any other resource type is
//!   `INVALID_REQUEST`.

use axum::http::Method;
use serde_json::{Map, Value};

use super::Ctx;
use super::admin::stream_body;
use crate::core::topic::CleanupPolicy;
use crate::gateway::kafka::codec::{Reader, Result, Writer};
use crate::gateway::kafka::{code_of_failure, error};

/// The resource types of the configuration requests.
pub const TOPIC: i8 = 2;
pub const BROKER: i8 = 4;

/// The sources of a configuration value.
const DYNAMIC_TOPIC_CONFIG: i8 = 1;
const DEFAULT_CONFIG: i8 = 5;

/// The types of a configuration (`DescribeConfigs` v3).
const TYPE_LONG: i8 = 5;
const TYPE_LIST: i8 = 7;

/// The operations of `IncrementalAlterConfigs`.
const SET: i8 = 0;
const DELETE: i8 = 1;

/// Each configuration a topic has and the stream field it is: name, field, type.
pub const TOPIC_CONFIGS: &[(&str, &str, i8)] = &[
    ("cleanup.policy", "cleanupPolicy", TYPE_LIST),
    ("retention.ms", "ttl", TYPE_LONG),
    ("retention.bytes", "maxBytes", TYPE_LONG),
    ("max.message.bytes", "maxMessageBytes", TYPE_LONG),
    ("local.retention.ms", "localTtl", TYPE_LONG),
    ("local.retention.bytes", "localMaxBytes", TYPE_LONG),
];

/// A configuration as `DescribeConfigs` answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigEntry {
    pub name: &'static str,
    pub value: String,
    pub source: i8,
    pub kind: i8,
}

/// The configurations of a stream (its `GET /topics/{topic}`), with the defaults of fields without a value.
pub fn topic_configs(
    topic: &Value,
    ttl_default_secs: u64,
    max_message_default: u64,
) -> Vec<ConfigEntry> {
    TOPIC_CONFIGS
        .iter()
        .map(|(name, field, kind)| {
            let set = &topic[*field];
            let (value, source) = match *field {
                "cleanupPolicy" => {
                    let policy = set.as_str().unwrap_or("delete").to_owned();
                    let source = if policy == "delete" {
                        DEFAULT_CONFIG
                    } else {
                        DYNAMIC_TOPIC_CONFIG
                    };
                    (policy, source)
                }
                "ttl" | "localTtl" => match set.as_u64() {
                    Some(secs) => (secs.saturating_mul(1000).to_string(), DYNAMIC_TOPIC_CONFIG),
                    None if *field == "ttl" => (
                        ttl_default_secs.saturating_mul(1000).to_string(),
                        DEFAULT_CONFIG,
                    ),
                    // `-2`: the local retention is the retention.
                    None => ("-2".to_owned(), DEFAULT_CONFIG),
                },
                "maxMessageBytes" => match set.as_u64() {
                    Some(n) => (n.to_string(), DYNAMIC_TOPIC_CONFIG),
                    None => (max_message_default.to_string(), DEFAULT_CONFIG),
                },
                _ => match set.as_u64() {
                    Some(n) => (n.to_string(), DYNAMIC_TOPIC_CONFIG),
                    None if *field == "maxBytes" => ("-1".to_owned(), DEFAULT_CONFIG),
                    None => ("-2".to_owned(), DEFAULT_CONFIG),
                },
            };
            ConfigEntry {
                name,
                value,
                source,
                kind: *kind,
            }
        })
        .collect()
}

/// The `PATCH /topics/{topic}` of a change: each named configuration a topic has becomes its field (`null` clears
/// it). `current` is the stream's `cleanupPolicy`; `Err` is the error code and its message.
pub fn patch_body(
    current: &str,
    set: &[(String, Option<String>)],
    clear: &[String],
) -> std::result::Result<Value, (i16, String)> {
    // The stream's policy decides which retentions apply, when the change does not name one.
    let mut with_policy = set.to_vec();
    if !set.iter().any(|(k, _)| k == "cleanup.policy") {
        with_policy.push(("cleanup.policy".to_owned(), Some(current.to_owned())));
    }
    let translated = stream_body("", -1, &with_policy)?;
    // A policy set, or cleared (back to Kafka's default, `delete`), must be the one the stream has.
    let wanted = if set
        .iter()
        .any(|(k, v)| k == "cleanup.policy" && v.is_some())
    {
        Some(translated["cleanupPolicy"].as_str().unwrap_or("delete"))
    } else if clear.iter().any(|k| k == "cleanup.policy") {
        Some("delete")
    } else {
        None
    };
    if wanted.is_some_and(|w| CleanupPolicy::parse(w) != CleanupPolicy::parse(current)) {
        return Err((
            error::INVALID_CONFIG,
            format!("`cleanup.policy` is chosen when the stream is created (it is `{current}`)."),
        ));
    }
    let mut body = Map::new();
    for (name, field, _) in TOPIC_CONFIGS {
        if *field == "cleanupPolicy" {
            continue;
        }
        if let Some(value) = translated.get(*field) {
            body.insert((*field).to_owned(), value.clone());
        } else if clear.iter().any(|k| k == name)
            || set.iter().any(|(k, v)| k == name && v.is_none())
        {
            body.insert((*field).to_owned(), Value::Null);
        } else if set.iter().any(|(k, _)| k == name) {
            // A value the translation leaves out (`-1`, `-2`, or a retention of a compacted topic): the default.
            body.insert((*field).to_owned(), Value::Null);
        }
    }
    Ok(Value::Object(body))
}

/// A resource of a configuration request.
struct Resource {
    kind: i8,
    name: String,
}

pub async fn describe_configs(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let v = ctx.version();
    let mut r = Reader::new(body);
    let resources = r.array(false, |r| {
        let kind = r.i8()?;
        let name = r.string(false)?;
        let keys = match r.array_len(false)? {
            None => None,
            Some(n) => {
                let mut keys = Vec::with_capacity(n);
                for _ in 0..n {
                    keys.push(r.string(false)?);
                }
                Some(keys)
            }
        };
        Ok((Resource { kind, name }, keys))
    })?;
    if v >= 1 {
        let _synonyms = r.bool()?;
    }
    if v >= 3 {
        let _documentation = r.bool()?;
    }
    let rules = ctx.kafka.streams.rules();
    let (ttl_default, max_message_default) =
        (rules.ttl_default_secs, rules.max_message_bytes_default);
    let reads = resources.iter().map(|(resource, keys)| async move {
        let entries = match resource.kind {
            BROKER => Ok(Vec::new()),
            TOPIC => {
                let path = ctx.kafka.topic_path(&resource.name);
                match ctx
                    .kafka
                    .backend
                    .ok_json(ctx.caller, Method::GET, &path, None)
                    .await
                {
                    Ok(topic) if topic["type"] == "stream" => {
                        Ok(topic_configs(&topic, ttl_default, max_message_default))
                    }
                    Ok(_) => Err((error::UNKNOWN_TOPIC_OR_PARTITION, None)),
                    Err(f) => Err((code_of_failure(&f), Some(f.message))),
                }
            }
            _ => Err((
                error::INVALID_REQUEST,
                Some("Only topics and the broker have configurations.".to_owned()),
            )),
        };
        entries.map(|all| match keys {
            None => all,
            Some(keys) => all
                .into_iter()
                .filter(|e| keys.iter().any(|k| k == e.name))
                .collect(),
        })
    });
    let results = futures_util::future::join_all(reads).await;
    let mut w = Writer::new();
    w.i32(0);
    w.array_len(resources.len(), false);
    for ((resource, _), result) in resources.iter().zip(&results) {
        let (code, message, entries) = match result {
            Ok(entries) => (error::NONE, None, entries.as_slice()),
            Err((code, message)) => (*code, message.as_deref(), &[][..]),
        };
        w.i16(code)
            .nullable_string(message, false)
            .i8(resource.kind)
            .string(&resource.name, false);
        w.array(entries, false, |w, entry| {
            w.string(entry.name, false)
                .nullable_string(Some(&entry.value), false)
                .bool(false);
            if v == 0 {
                w.bool(entry.source == DEFAULT_CONFIG);
            } else {
                w.i8(entry.source);
            }
            w.bool(false);
            if v >= 1 {
                w.array_len(0, false);
            }
            if v >= 3 {
                w.i8(entry.kind).nullable_string(None, false);
            }
        });
    }
    Ok(w.buf)
}

/// Applies a change to one resource: the error code and its message.
async fn alter(
    ctx: &Ctx<'_>,
    resource: &Resource,
    set: &[(String, Option<String>)],
    clear: &[String],
    validate_only: bool,
) -> (i16, Option<String>) {
    match resource.kind {
        TOPIC => {}
        BROKER => {
            return (
                error::INVALID_REQUEST,
                Some("The broker has no configuration that can be changed.".to_owned()),
            );
        }
        _ => {
            return (
                error::INVALID_REQUEST,
                Some("Only topics have configurations that can be changed.".to_owned()),
            );
        }
    }
    let path = ctx.kafka.topic_path(&resource.name);
    let current = match ctx
        .kafka
        .backend
        .ok_json(ctx.caller, Method::GET, &path, None)
        .await
    {
        Ok(topic) if topic["type"] == "stream" => topic["cleanupPolicy"]
            .as_str()
            .unwrap_or("delete")
            .to_owned(),
        Ok(_) => return (error::UNKNOWN_TOPIC_OR_PARTITION, None),
        Err(f) => return (code_of_failure(&f), Some(f.message)),
    };
    let body = match patch_body(&current, set, clear) {
        Ok(body) => body,
        Err((code, message)) => return (code, Some(message)),
    };
    if validate_only || body.as_object().is_some_and(Map::is_empty) {
        return (error::NONE, None);
    }
    match ctx
        .kafka
        .backend
        .ok_json(ctx.caller, Method::PATCH, &path, Some(&body))
        .await
    {
        Ok(_) => (error::NONE, None),
        Err(f) => (code_of_failure(&f), Some(f.message)),
    }
}

fn write_alter_results(resources: &[Resource], results: &[(i16, Option<String>)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(0);
    w.array_len(resources.len(), false);
    for (resource, (code, message)) in resources.iter().zip(results) {
        w.i16(*code)
            .nullable_string(message.as_deref(), false)
            .i8(resource.kind)
            .string(&resource.name, false);
    }
    w.buf
}

pub async fn alter_configs(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let resources = r.array(false, |r| {
        let kind = r.i8()?;
        let name = r.string(false)?;
        let configs = r.array(false, |r| Ok((r.string(false)?, r.nullable_string(false)?)))?;
        Ok((Resource { kind, name }, configs))
    })?;
    let validate_only = r.bool()?;
    // The whole set: every configuration it leaves out returns to its default, except `cleanup.policy`, which
    // cannot change and keeps its value.
    let calls = resources.iter().map(|(resource, configs)| async move {
        let clear: Vec<String> = TOPIC_CONFIGS
            .iter()
            .map(|(name, _, _)| (*name).to_owned())
            .filter(|name| name != "cleanup.policy" && !configs.iter().any(|(k, _)| k == name))
            .collect();
        alter(ctx, resource, configs, &clear, validate_only).await
    });
    let results = futures_util::future::join_all(calls).await;
    let resources: Vec<Resource> = resources.into_iter().map(|(r, _)| r).collect();
    Ok(write_alter_results(&resources, &results))
}

pub async fn incremental_alter_configs(ctx: &Ctx<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(body);
    let resources = r.array(false, |r| {
        let kind = r.i8()?;
        let name = r.string(false)?;
        let configs = r.array(false, |r| {
            Ok((r.string(false)?, r.i8()?, r.nullable_string(false)?))
        })?;
        Ok((Resource { kind, name }, configs))
    })?;
    let validate_only = r.bool()?;
    let calls = resources.iter().map(|(resource, configs)| async move {
        let mut set = Vec::new();
        let mut clear = Vec::new();
        for (name, operation, value) in configs {
            match *operation {
                SET => set.push((name.clone(), value.clone())),
                DELETE => clear.push(name.clone()),
                _ => {
                    return (
                        error::INVALID_CONFIG,
                        Some(format!("`{name}` only takes SET and DELETE.")),
                    );
                }
            }
        }
        alter(ctx, resource, &set, &clear, validate_only).await
    });
    let results = futures_util::future::join_all(calls).await;
    let resources: Vec<Resource> = resources.into_iter().map(|(r, _)| r).collect();
    Ok(write_alter_results(&resources, &results))
}
