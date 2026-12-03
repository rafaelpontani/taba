//! An AMQP message as a Taba message and back (doc 39, "AMQP properties and headers"; RMQ-11, RMQ-12).
//!
//! A Taba message has a body and a `contentType`. An AMQP message also has properties, headers, and the exchange and
//! routing key it was published with. So:
//!
//! * **Default exchange, no headers, no property other than `content_type`:** the body as it is, with the
//!   `content_type` as the `contentType`. With no `content_type`, the `contentType` is `text/plain; amqp=none` (a UTF-8
//!   body) or `application/octet-stream; amqp=none`, and the parameter tells the gateway to give none back. A native
//!   consumer reads exactly what was published.
//! * **Anything else:** the envelope `{"tabaAmqp":1, ...}` as `application/json`, with the body (text, or base64), the
//!   `contentType`, every property, every header with its type, and the exchange and routing key.
//!
//! A header keeps its AMQP type (`["I", 42]`, `["S", "text"]`, `["T", 1700000000]`...), so the consumer gets it back
//! byte for byte; floats keep their bits.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use super::codec::{Field, Properties, Table};
use crate::core::content::ContentType;

/// The mark of the envelope.
pub const MARK: &str = "tabaAmqp";
/// The parameter of a `contentType` that stands for "no `content_type`".
const NONE_PARAM: &str = "amqp=none";

/// A message as Taba stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub body: Vec<u8>,
    pub content_type: String,
}

/// A message as an AMQP consumer gets it.
#[derive(Debug, Clone, PartialEq)]
pub struct Amqp {
    pub properties: Properties,
    pub body: Vec<u8>,
    /// From the envelope; `None` for a message of the default exchange (the gateway fills them in).
    pub exchange: Option<String>,
    pub routing_key: Option<String>,
}

/// A publication as Taba stores it.
pub fn to_taba(
    properties: &Properties,
    body: Vec<u8>,
    exchange: &str,
    routing_key: &str,
) -> Stored {
    let plain = exchange.is_empty() && only_content_type(properties);
    if plain {
        match &properties.content_type {
            Some(ct) => {
                if let Ok(parsed) = ContentType::parse(ct)
                    && !ct.contains(NONE_PARAM)
                    && parsed.validate_body(&body).is_ok()
                {
                    return Stored {
                        body,
                        content_type: ct.clone(),
                    };
                }
            }
            None => {
                let content_type = if std::str::from_utf8(&body).is_ok() {
                    format!("text/plain; {NONE_PARAM}")
                } else {
                    format!("application/octet-stream; {NONE_PARAM}")
                };
                return Stored { body, content_type };
            }
        }
    }
    let mut envelope = Map::new();
    envelope.insert(MARK.into(), json!(1));
    match String::from_utf8(body) {
        Ok(text) => {
            envelope.insert("body".into(), json!(text));
        }
        Err(e) => {
            envelope.insert("body".into(), json!(STANDARD.encode(e.as_bytes())));
            envelope.insert("bodyEncoding".into(), json!("base64"));
        }
    }
    if let Some(ct) = &properties.content_type {
        envelope.insert("contentType".into(), json!(ct));
    }
    let props = properties_json(properties);
    if !props.is_empty() {
        envelope.insert("properties".into(), Value::Object(props));
    }
    if let Some(headers) = &properties.headers {
        envelope.insert("headers".into(), table_json(headers));
    }
    if !exchange.is_empty() {
        envelope.insert("exchange".into(), json!(exchange));
        envelope.insert("routingKey".into(), json!(routing_key));
    }
    Stored {
        body: serde_json::to_vec(&Value::Object(envelope)).unwrap_or_default(),
        content_type: "application/json".into(),
    }
}

fn only_content_type(p: &Properties) -> bool {
    let Properties {
        content_type: _,
        content_encoding,
        headers,
        delivery_mode,
        priority,
        correlation_id,
        reply_to,
        expiration,
        message_id,
        timestamp,
        kind,
        user_id,
        app_id,
        cluster_id,
    } = p;
    content_encoding.is_none()
        && headers.is_none()
        && delivery_mode.is_none()
        && priority.is_none()
        && correlation_id.is_none()
        && reply_to.is_none()
        && expiration.is_none()
        && message_id.is_none()
        && timestamp.is_none()
        && kind.is_none()
        && user_id.is_none()
        && app_id.is_none()
        && cluster_id.is_none()
}

/// A stored message back as AMQP.
pub fn from_taba(stored: &Stored) -> Amqp {
    let essence = stored
        .content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if essence == "application/json"
        && let Ok(Value::Object(envelope)) = serde_json::from_slice::<Value>(&stored.body)
        && envelope.contains_key(MARK)
    {
        return from_envelope(&envelope);
    }
    let content_type = if stored.content_type.contains(NONE_PARAM) {
        None
    } else {
        Some(stored.content_type.clone())
    };
    Amqp {
        properties: Properties {
            content_type,
            ..Properties::default()
        },
        body: stored.body.clone(),
        exchange: None,
        routing_key: None,
    }
}

fn from_envelope(envelope: &Map<String, Value>) -> Amqp {
    let text = |key: &str| envelope.get(key).and_then(Value::as_str).map(str::to_owned);
    let body = match (text("body"), text("bodyEncoding").as_deref()) {
        (Some(b), Some("base64")) => STANDARD.decode(b).unwrap_or_default(),
        (Some(b), _) => b.into_bytes(),
        (None, _) => Vec::new(),
    };
    let mut properties = envelope
        .get("properties")
        .and_then(Value::as_object)
        .map(properties_from)
        .unwrap_or_default();
    properties.content_type = text("contentType");
    properties.headers = envelope.get("headers").and_then(json_table);
    Amqp {
        properties,
        body,
        exchange: text("exchange"),
        routing_key: text("routingKey"),
    }
}

fn properties_json(p: &Properties) -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(v) = value {
            m.insert(key.into(), v);
        }
    };
    put(
        "contentEncoding",
        p.content_encoding.as_ref().map(|v| json!(v)),
    );
    put("deliveryMode", p.delivery_mode.map(|v| json!(v)));
    put("priority", p.priority.map(|v| json!(v)));
    put("correlationId", p.correlation_id.as_ref().map(|v| json!(v)));
    put("replyTo", p.reply_to.as_ref().map(|v| json!(v)));
    put("expiration", p.expiration.as_ref().map(|v| json!(v)));
    put("messageId", p.message_id.as_ref().map(|v| json!(v)));
    put("timestamp", p.timestamp.map(|v| json!(v)));
    put("type", p.kind.as_ref().map(|v| json!(v)));
    put("userId", p.user_id.as_ref().map(|v| json!(v)));
    put("appId", p.app_id.as_ref().map(|v| json!(v)));
    put("clusterId", p.cluster_id.as_ref().map(|v| json!(v)));
    m
}

fn properties_from(m: &Map<String, Value>) -> Properties {
    let text = |key: &str| m.get(key).and_then(Value::as_str).map(str::to_owned);
    let octet = |key: &str| {
        m.get(key)
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
    };
    Properties {
        content_encoding: text("contentEncoding"),
        delivery_mode: octet("deliveryMode"),
        priority: octet("priority"),
        correlation_id: text("correlationId"),
        reply_to: text("replyTo"),
        expiration: text("expiration"),
        message_id: text("messageId"),
        timestamp: m.get("timestamp").and_then(Value::as_u64),
        kind: text("type"),
        user_id: text("userId"),
        app_id: text("appId"),
        cluster_id: text("clusterId"),
        ..Properties::default()
    }
}

/// A field table as JSON, each value with its type.
pub fn table_json(table: &Table) -> Value {
    Value::Object(
        table
            .iter()
            .map(|(k, v)| (k.clone(), field_json(v)))
            .collect(),
    )
}

fn field_json(field: &Field) -> Value {
    match field {
        Field::Bool(v) => json!(["t", v]),
        Field::I8(v) => json!(["b", v]),
        Field::U8(v) => json!(["B", v]),
        Field::I16(v) => json!(["s", v]),
        Field::U16(v) => json!(["u", v]),
        Field::I32(v) => json!(["I", v]),
        Field::U32(v) => json!(["i", v]),
        Field::I64(v) => json!(["l", v]),
        Field::F32(v) => json!(["f", v.to_bits()]),
        Field::F64(v) => json!(["d", v.to_bits()]),
        Field::Decimal { scale, value } => json!(["D", scale, value]),
        Field::LongString(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => json!(["S", text]),
            Err(_) => json!(["Sx", STANDARD.encode(bytes)]),
        },
        Field::ShortString(text) => json!(["S", text]),
        Field::Bytes(bytes) => json!(["x", STANDARD.encode(bytes)]),
        Field::Array(items) => json!(["A", items.iter().map(field_json).collect::<Vec<_>>()]),
        Field::Timestamp(v) => json!(["T", v]),
        Field::Table(t) => json!(["F", table_json(t)]),
        Field::Void => json!(["V"]),
    }
}

fn json_table(value: &Value) -> Option<Table> {
    value.as_object().map(|m| {
        m.iter()
            .filter_map(|(k, v)| json_field(v).map(|f| (k.clone(), f)))
            .collect()
    })
}

fn json_field(value: &Value) -> Option<Field> {
    let a = value.as_array()?;
    let kind = a.first()?.as_str()?;
    let v = a.get(1);
    let int = || v.and_then(Value::as_i64);
    let uint = || v.and_then(Value::as_u64);
    let b64 = || {
        v.and_then(Value::as_str)
            .and_then(|s| STANDARD.decode(s).ok())
    };
    Some(match kind {
        "t" => Field::Bool(v?.as_bool()?),
        "b" => Field::I8(i8::try_from(int()?).ok()?),
        "B" => Field::U8(u8::try_from(uint()?).ok()?),
        "s" => Field::I16(i16::try_from(int()?).ok()?),
        "u" => Field::U16(u16::try_from(uint()?).ok()?),
        "I" => Field::I32(i32::try_from(int()?).ok()?),
        "i" => Field::U32(u32::try_from(uint()?).ok()?),
        "l" => Field::I64(int()?),
        "f" => Field::F32(f32::from_bits(u32::try_from(uint()?).ok()?)),
        "d" => Field::F64(f64::from_bits(uint()?)),
        "D" => Field::Decimal {
            scale: u8::try_from(uint()?).ok()?,
            value: u32::try_from(a.get(2)?.as_u64()?).ok()?,
        },
        "S" => Field::LongString(v?.as_str()?.as_bytes().to_vec()),
        "Sx" => Field::LongString(b64()?),
        "x" => Field::Bytes(b64()?),
        "A" => Field::Array(v?.as_array()?.iter().filter_map(json_field).collect()),
        "T" => Field::Timestamp(uint()?),
        "F" => Field::Table(json_table(v?)?),
        "V" => Field::Void,
        _ => return None,
    })
}

/// The `x-death` header RabbitMQ puts on a dead-lettered message, built from what Taba recorded: `reason` is
/// `rejected` or `delivery_limit` (Taba's `max-deliveries`), `queue` the source, `count` 1.
pub fn x_death(reason: &str, queue: &str, at_secs: u64, routing_key: &str) -> Field {
    let reason = match reason {
        "max-deliveries" => "delivery_limit",
        other => other,
    };
    let entry = Table::from([
        ("count".into(), Field::I64(1)),
        ("reason".into(), Field::string(reason)),
        ("queue".into(), Field::string(queue)),
        ("time".into(), Field::Timestamp(at_secs)),
        ("exchange".into(), Field::string("")),
        (
            "routing-keys".into(),
            Field::Array(vec![Field::string(routing_key)]),
        ),
    ]);
    Field::Array(vec![Field::Table(entry)])
}

/// Has the `expiration` of the message (milliseconds, as text) passed since it was published? (RMQ-19)
pub fn expired(properties: &Properties, published_ms: u64, now_ms: u64) -> bool {
    properties
        .expiration
        .as_deref()
        .and_then(|e| e.trim().parse::<u64>().ok())
        .is_some_and(|ttl| published_ms.saturating_add(ttl) <= now_ms)
}

#[cfg(test)]
mod tests;
