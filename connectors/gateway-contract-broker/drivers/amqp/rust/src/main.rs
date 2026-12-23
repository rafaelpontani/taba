//! The Rust driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
//! files and runs each line through lapin, the way an application would. Prints one `RESULT` line per scenario line.
//!
//!     gbdriver --client lapin-4.13.0 --uri amqp://user:password@host:5672 --cred name=user:password ... \
//!         --prefix gb-rust-0101 --lang rust --variant current --scenario file.scn ...

use std::collections::{BTreeMap, HashMap};
use std::pin::Pin;
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_lite::{Stream, StreamExt};
use lapin::options::*;
use lapin::types::{AMQPValue, ByteArray, FieldArray, FieldTable, LongString, ShortString};
use lapin::{BasicProperties, Channel, Confirmation, Connection, ConnectionProperties, ErrorKind, Event, ExchangeKind};
use serde_json::Value;

/// An answer of the broker that closed the channel or the connection.
#[derive(Debug)]
struct AmqpError {
    code: String,
    closed: &'static str,
    text: String,
}

/// A failure of a line: an answer of the broker, or anything else.
enum Failure {
    Amqp(AmqpError),
    Other(String),
}

type Res<T> = Result<T, Failure>;
type Fields = HashMap<String, String>;
type Vars = HashMap<String, (Fields, Vec<u64>)>;

/// One delivery, from a consumer or a get.
struct Message {
    tag: u64,
    redelivered: bool,
    exchange: String,
    routing_key: String,
    props: BasicProperties,
    body: Vec<u8>,
}

struct State {
    host: String,
    port: u16,
    user: String,
    password: String,
    vhost: Option<String>,
    conn: Option<Connection>,
    /// The events of the connection: lapin reports there the reason of a channel the broker closed.
    events: Option<Pin<Box<dyn Stream<Item = Event> + Send>>>,
    ch: Option<Channel>,
    confirm: bool,
}

// ---- small helpers: percent-encoding of the scenario and of the URI ---------------------------------------------------------

fn unquote(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn quote(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn amqp_error(e: lapin::Error) -> Failure {
    match e.kind() {
        ErrorKind::ProtocolError(err) => {
            let closed = if e.is_amqp_soft_error() { "channel" } else { "connection" };
            Failure::Amqp(AmqpError { code: err.get_id().to_string(), closed, text: err.get_message().to_string() })
        }
        ErrorKind::InvalidChannelState(..) => Failure::Amqp(AmqpError { code: "0".into(), closed: "channel", text: e.to_string() }),
        _ => Failure::Other(format!("{e}")),
    }
}

impl State {
    fn uri(&self) -> String {
        let mut u = format!("amqp://{}:{}@{}:{}", quote(&self.user), quote(&self.password), self.host, self.port);
        if let Some(v) = &self.vhost {
            u.push('/');
            u.push_str(&quote(v));
        }
        u
    }

    async fn drop_connection(&mut self) {
        self.ch = None;
        self.confirm = false;
        self.events = None;
        if let Some(c) = self.conn.take() {
            if c.status().connected() {
                let _ = tokio::time::timeout(Duration::from_secs(5), c.close(200, "OK".into())).await;
            }
        }
    }

    async fn connection(&mut self) -> Res<()> {
        if self.conn.as_ref().map(|c| c.status().connected()) != Some(true) {
            self.ch = None;
            self.confirm = false;
            self.conn = None;
            let c = tokio::time::timeout(Duration::from_secs(15), Connection::connect(&self.uri(), ConnectionProperties::default()))
                .await
                .map_err(|_| Failure::Other("the connection did not open in 15 s".into()))?
                .map_err(|e| match amqp_error(e) {
                    // A refusal during the handshake always closes the connection.
                    Failure::Amqp(mut a) => {
                        a.closed = "connection";
                        Failure::Amqp(a)
                    }
                    other => other,
                })?;
            self.events = Some(Box::pin(c.events_listener()));
            self.conn = Some(c);
        }
        Ok(())
    }

    /// Forgets the events already received, so that the next error read is about the channel in use.
    fn forget_events(&mut self) {
        if let Some(events) = self.events.as_mut() {
            while let Some(Some(_)) = futures_lite::future::block_on(futures_lite::future::poll_once(events.next())) {}
        }
    }

    /// The reason of the channel that the broker closed: the next error of the connection's events.
    async fn closed_reason(&mut self) -> Failure {
        let Some(events) = self.events.as_mut() else {
            return Failure::Other("the channel was closed and the connection has no events".into());
        };
        let wait = async {
            while let Some(event) = events.next().await {
                if let Event::Error(e) = event {
                    return Some(e);
                }
            }
            None
        };
        let got = tokio::time::timeout(Duration::from_secs(10), wait).await;
        match got {
            Ok(Some(e)) => self.lost(e),
            _ => {
                self.ch = None;
                self.confirm = false;
                Failure::Other("the channel was closed with no reason in 10 s".into())
            }
        }
    }

    async fn channel(&mut self) -> Res<Channel> {
        self.connection().await?;
        if self.ch.as_ref().map(|c| c.status().connected()) != Some(true) {
            self.forget_events();
            let created = self.conn.as_ref().unwrap().create_channel().await;
            self.ch = Some(created.map_err(|e| self.lost(e))?);
            self.confirm = false;
        }
        Ok(self.ch.clone().unwrap())
    }

    /// Turns an error of a call into a Failure and forgets the channel (and the connection) that it closed.
    fn lost(&mut self, e: lapin::Error) -> Failure {
        let f = amqp_error(e);
        match &f {
            Failure::Amqp(a) if a.closed == "connection" => {
                self.conn = None;
                self.ch = None;
                self.confirm = false;
            }
            Failure::Amqp(_) => {
                self.ch = None;
                self.confirm = false;
            }
            Failure::Other(_) => {}
        }
        f
    }

    /// A synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the broker
    /// closed in the meantime shows up on this line and not on the next one.
    /// It uses the channel of the call, never a new one: when the broker's channel.close arrives before this line runs,
    /// the channel is no longer open and the reason is read from the connection's events.
    async fn barrier(&mut self) -> Res<()> {
        let Some(ch) = self.ch.clone() else { return self.channel().await.map(|_| ()) };
        if !ch.status().connected() {
            return Err(self.closed_reason().await);
        }
        let r = ch
            .exchange_declare("amq.direct".into(), ExchangeKind::Direct, ExchangeDeclareOptions { passive: true, ..Default::default() }, FieldTable::default())
            .await;
        match r {
            Ok(()) => Ok(()),
            // The close arrived while the declare was being sent.
            Err(e) if matches!(e.kind(), ErrorKind::InvalidChannelState(..)) => Err(self.closed_reason().await),
            Err(e) => Err(self.lost(e)),
        }
    }
}

// ---- the scenario language -------------------------------------------------------------------------------------------

struct Ctx {
    args: HashMap<String, String>,
}

impl Ctx {
    /// Replaces {p}, {lang}, {prev} and $name.field, and percent-decodes the rest.
    fn expand(&self, value: &str, vars: &Vars) -> String {
        let mut out = String::new();
        let mut literal = String::new();
        let chars: Vec<char> = value.chars().collect();
        let mut i = 0;
        let flush = |lit: &mut String, out: &mut String| {
            out.push_str(&unquote(lit));
            lit.clear();
        };
        while i < chars.len() {
            let rest: String = chars[i..].iter().collect();
            let mut matched = false;
            for (token, key) in [("{p}", "prefix"), ("{lang}", "lang"), ("{prev}", "prev")] {
                if rest.starts_with(token) {
                    flush(&mut literal, &mut out);
                    out.push_str(self.args.get(key).map(String::as_str).unwrap_or(""));
                    i += token.chars().count();
                    matched = true;
                    break;
                }
            }
            if matched {
                continue;
            }
            if chars[i] == '$' {
                let word = |from: usize| {
                    let mut j = from;
                    while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                        j += 1;
                    }
                    j
                };
                let a = word(i + 1);
                if a > i + 1 && a < chars.len() && chars[a] == '.' {
                    let b = word(a + 1);
                    if b > a + 1 {
                        flush(&mut literal, &mut out);
                        let name: String = chars[i + 1..a].iter().collect();
                        let field: String = chars[a + 1..b].iter().collect();
                        if let Some((f, _)) = vars.get(&name) {
                            out.push_str(f.get(&field).map(String::as_str).unwrap_or(""));
                        }
                        i = b;
                        continue;
                    }
                }
            }
            literal.push(chars[i]);
            i += 1;
        }
        flush(&mut literal, &mut out);
        out
    }

    /// A list parameter: split on the raw commas, then decode each item (so %2C is a comma inside an item).
    fn items(&self, raw: Option<&String>, vars: &Vars) -> Vec<String> {
        match raw {
            Some(r) if !r.is_empty() => r.split(',').map(|x| self.expand(x, vars)).collect(),
            _ => vec![],
        }
    }
}

fn check(r: &Fields, expects: &[(String, String, String)]) -> Option<String> {
    for (key, op, want) in expects {
        if key == "error" {
            continue;
        }
        let got = r.get(key).cloned().unwrap_or_default();
        let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
        let ok = match op.as_str() {
            "=" if want == "*" => !got.is_empty(),
            "=" => &got == want,
            "!=" => &got != want,
            "~" => got.contains(want.as_str()),
            ">=" => num(&got) >= num(want),
            _ => num(&got) <= num(want),
        };
        if !ok {
            let shown: String = got.chars().take(200).collect();
            return Some(format!("{key}{op}{want} but was '{shown}'"));
        }
    }
    None
}

// ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares -----------------------------------

/// JSON numbers that are integral and fit become 32-bit integers, as a table literal in an application would.
fn from_json(v: &Value) -> AMQPValue {
    match v {
        Value::Null => AMQPValue::Void,
        Value::Bool(b) => AMQPValue::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) if i32::try_from(i).is_ok() => AMQPValue::LongInt(i as i32),
            Some(i) => AMQPValue::LongLongInt(i),
            None => AMQPValue::Double(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => AMQPValue::LongString(LongString::from(s.as_bytes().to_vec())),
        Value::Array(a) => AMQPValue::FieldArray(FieldArray::from(a.iter().map(from_json).collect::<Vec<_>>())),
        Value::Object(o) => {
            let mut t = FieldTable::default();
            for (k, x) in o {
                t.insert(ShortString::from(k.as_str()), from_json(x));
            }
            AMQPValue::FieldTable(t)
        }
    }
}

fn field_value(typ: &str, text: &str) -> Res<AMQPValue> {
    let bad = |e: String| Failure::Other(format!("bad {typ} value {text}: {e}"));
    Ok(match typ {
        "str" => AMQPValue::LongString(LongString::from(text.as_bytes().to_vec())),
        "int" => AMQPValue::LongInt(text.parse().map_err(|e: std::num::ParseIntError| bad(e.to_string()))?),
        "long" => AMQPValue::LongLongInt(text.parse().map_err(|e: std::num::ParseIntError| bad(e.to_string()))?),
        "bool" => AMQPValue::Boolean(text == "true"),
        "float" => AMQPValue::Double(text.parse().map_err(|e: std::num::ParseFloatError| bad(e.to_string()))?),
        "bytes" => AMQPValue::ByteArray(ByteArray::from(B64.decode(text).map_err(|e| bad(e.to_string()))?)),
        "timestamp" => AMQPValue::Timestamp(text.parse().map_err(|e: std::num::ParseIntError| bad(e.to_string()))?),
        "table" | "array" => from_json(&serde_json::from_str(text).map_err(|e| bad(e.to_string()))?),
        _ => return Err(Failure::Other(format!("unknown field type {typ}"))),
    })
}

fn field_table(entries: &[String]) -> Res<FieldTable> {
    let mut t = FieldTable::default();
    for e in entries {
        let mut parts = e.splitn(3, ':');
        let (name, typ, value) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        t.insert(ShortString::from(name), field_value(typ, value)?);
    }
    Ok(t)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A decoded AMQP value as JSON, for tables and arrays.
fn plain(v: &AMQPValue) -> Value {
    match v {
        AMQPValue::Boolean(b) => Value::Bool(*b),
        AMQPValue::ShortShortInt(n) => (*n).into(),
        AMQPValue::ShortShortUInt(n) => (*n).into(),
        AMQPValue::ShortInt(n) => (*n).into(),
        AMQPValue::ShortUInt(n) => (*n).into(),
        AMQPValue::LongInt(n) => (*n).into(),
        AMQPValue::LongUInt(n) => (*n).into(),
        AMQPValue::LongLongInt(n) => (*n).into(),
        AMQPValue::Float(f) => serde_json::Number::from_f64(*f as f64).map(Value::Number).unwrap_or(Value::Null),
        AMQPValue::Double(f) => serde_json::Number::from_f64(*f).map(Value::Number).unwrap_or(Value::Null),
        AMQPValue::DecimalValue(_) => Value::String(render(v)),
        AMQPValue::ShortString(s) => Value::String(s.as_str().to_string()),
        AMQPValue::LongString(s) => Value::String(text(s.as_bytes())),
        AMQPValue::FieldArray(a) => Value::Array(a.as_slice().iter().map(plain).collect()),
        AMQPValue::Timestamp(t) => (*t).into(),
        AMQPValue::FieldTable(t) => Value::Object(t.inner().iter().map(|(k, x)| (k.as_str().to_string(), plain(x))).collect()),
        AMQPValue::ByteArray(b) => Value::String(format!("b64:{}", B64.encode(b.as_slice()))),
        AMQPValue::Void => Value::Null,
    }
}

fn render(v: &AMQPValue) -> String {
    match v {
        AMQPValue::Boolean(b) => b.to_string(),
        AMQPValue::LongString(s) => text(s.as_bytes()),
        AMQPValue::ShortString(s) => s.as_str().to_string(),
        AMQPValue::ByteArray(b) => format!("b64:{}", B64.encode(b.as_slice())),
        AMQPValue::Timestamp(t) => t.to_string(),
        AMQPValue::Float(f) => f.to_string(),
        AMQPValue::Double(f) => f.to_string(),
        AMQPValue::DecimalValue(d) => {
            let m = (d.value as i32) as f64 / 10f64.powi(d.scale as i32);
            m.to_string()
        }
        AMQPValue::FieldTable(_) | AMQPValue::FieldArray(_) => serde_json::to_string(&plain(v)).unwrap_or_default(),
        AMQPValue::Void => String::new(),
        other => match plain(other) {
            Value::Number(n) => n.to_string(),
            x => x.to_string(),
        },
    }
}

fn properties(p: &HashMap<String, String>, raw: &HashMap<String, String>, ctx: &Ctx, vars: &Vars) -> Res<BasicProperties> {
    let mut props = BasicProperties::default();
    if let Some(ct) = p.get("contentType").filter(|s| !s.is_empty()) {
        props = props.with_content_type(ct.as_str().into());
    }
    for entry in ctx.items(raw.get("props"), vars) {
        let (name, value) = entry.split_once(':').unwrap_or((&entry, ""));
        let int = || value.parse::<u64>().map_err(|e| Failure::Other(format!("bad {name}: {e}")));
        props = match name {
            "contentEncoding" => props.with_content_encoding(value.into()),
            "correlationId" => props.with_correlation_id(value.into()),
            "replyTo" => props.with_reply_to(value.into()),
            "messageId" => props.with_message_id(value.into()),
            "timestamp" => props.with_timestamp(int()?),
            "type" => props.with_type(value.into()),
            "appId" => props.with_app_id(value.into()),
            "deliveryMode" => props.with_delivery_mode(int()? as u8),
            "priority" => props.with_priority(int()? as u8),
            "expiration" => props.with_expiration(value.into()),
            "userId" => props.with_user_id(value.into()),
            _ => return Err(Failure::Other(format!("unknown property {name}"))),
        };
    }
    let headers = ctx.items(raw.get("headers"), vars);
    if !headers.is_empty() {
        props = props.with_headers(field_table(&headers)?);
    }
    Ok(props)
}

fn message_fields(m: &Message, r: &mut Fields) {
    let s = |v: &Option<ShortString>| v.as_ref().map(|x| x.as_str().to_string());
    r.insert("empty".into(), "false".into());
    r.insert("tag".into(), m.tag.to_string());
    r.insert("redelivered".into(), m.redelivered.to_string());
    r.insert("exchange".into(), m.exchange.clone());
    r.insert("routingKey".into(), m.routing_key.clone());
    r.insert("size".into(), m.body.len().to_string());
    r.insert("body".into(), text(&m.body));
    r.insert("bodyB64".into(), B64.encode(&m.body));
    r.insert("contentType".into(), s(m.props.content_type()).unwrap_or_default());
    let p = &m.props;
    let props: [(&str, Option<String>); 11] = [
        ("contentEncoding", s(p.content_encoding())),
        ("correlationId", s(p.correlation_id())),
        ("replyTo", s(p.reply_to())),
        ("messageId", s(p.message_id())),
        ("timestamp", p.timestamp().map(|t| t.to_string())),
        ("type", s(p.kind())),
        ("appId", s(p.app_id())),
        ("deliveryMode", p.delivery_mode().map(|t| t.to_string())),
        ("priority", p.priority().map(|t| t.to_string())),
        ("expiration", s(p.expiration())),
        ("userId", s(p.user_id())),
    ];
    for (name, value) in props {
        if let Some(v) = value {
            r.insert(format!("prop_{name}"), v);
        }
    }
    let empty = BTreeMap::new();
    let headers = p.headers().as_ref().map(|h| h.inner()).unwrap_or(&empty);
    // RabbitMQ.Client 7 with confirms marks each publish with a header of its own: the client's, not counted.
    let counted = headers.keys().filter(|k| k.as_str() != "x-dotnet-pub-seq-no").count();
    r.insert("headers".into(), counted.to_string());
    for (k, v) in headers {
        r.insert(format!("header_{}", k.as_str()), render(v));
    }
    if let Some(AMQPValue::FieldArray(death)) = headers.get(&ShortString::from("x-death")) {
        if let Some(AMQPValue::FieldTable(first)) = death.as_slice().first() {
            let get = |k: &str| first.inner().get(&ShortString::from(k)).map(render).unwrap_or_default();
            r.insert("xdeathReason".into(), get("reason"));
            r.insert("xdeathQueue".into(), get("queue"));
            r.insert("xdeathCount".into(), get("count"));
        }
    }
}

// ---- the operations --------------------------------------------------------------------------------------------------------

fn flag(p: &HashMap<String, String>, key: &str) -> bool {
    p.get(key).map(|v| v == "true").unwrap_or(false)
}

fn get<'a>(p: &'a HashMap<String, String>, key: &str) -> &'a str {
    p.get(key).map(String::as_str).unwrap_or("")
}

fn sn(s: &str) -> ShortString {
    ShortString::from(s)
}

fn exchange_kind(t: &str) -> ExchangeKind {
    match t {
        "direct" => ExchangeKind::Direct,
        "fanout" => ExchangeKind::Fanout,
        "topic" => ExchangeKind::Topic,
        "headers" => ExchangeKind::Headers,
        other => ExchangeKind::Custom(other.to_string()),
    }
}

impl State {
    async fn publish_one(&mut self, exchange: &str, key: &str, body: &[u8], props: BasicProperties, mandatory: bool) -> Res<Fields> {
        let ch = self.channel().await?;
        let mut r = Fields::new();
        r.insert("returned".into(), "false".into());
        let sent = ch.basic_publish(sn(exchange), sn(key), BasicPublishOptions { mandatory, ..Default::default() }, body, props).await;
        let confirm = match sent {
            Ok(c) => c.await,
            Err(e) => Err(e),
        };
        match confirm.map_err(|e| self.lost(e))? {
            Confirmation::Ack(ret) => {
                r.insert("confirmed".into(), "true".into());
                if let Some(m) = ret {
                    r.insert("returned".into(), "true".into());
                    r.insert("replyCode".into(), m.reply_code.to_string());
                }
            }
            Confirmation::Nack(_) => {
                r.insert("confirmed".into(), "false".into());
            }
            Confirmation::NotRequested => {
                r.insert("confirmed".into(), String::new());
            }
        }
        if !self.confirm {
            self.barrier().await?;
        }
        Ok(r)
    }

    /// An RPC with direct reply-to on one channel: the requester consumes `amq.rabbitmq.reply-to` (no ack) and publishes
    /// the request; the server takes it from `queue` and answers to its reply_to; the requester receives the answer.
    async fn direct_reply(&mut self, queue: &str, body: &str) -> Res<Fields> {
        let ch = self.channel().await?;
        let no_ack = BasicConsumeOptions { no_ack: true, ..Default::default() };
        let mut replies = ch.basic_consume(sn("amq.rabbitmq.reply-to"), sn(""), no_ack, FieldTable::default()).await.map_err(|e| self.lost(e))?;
        let mut requests = ch.basic_consume(sn(queue), sn(""), no_ack, FieldTable::default()).await.map_err(|e| self.lost(e))?;
        let request = BasicProperties::default().with_reply_to(sn("amq.rabbitmq.reply-to")).with_correlation_id(sn("rpc-1"));
        let sent = ch.basic_publish(sn(""), sn(queue), BasicPublishOptions::default(), body.as_bytes(), request).await;
        sent.map_err(|e| self.lost(e))?.await.map_err(|e| self.lost(e))?;
        let got = match tokio::time::timeout(Duration::from_secs(10), requests.next()).await {
            Ok(Some(Ok(d))) => d,
            Ok(Some(Err(e))) => return Err(self.lost(e)),
            _ => return Err(Failure::Other(format!("the request never reached {queue}"))),
        };
        let reply_to = got.properties.reply_to().as_ref().map(|s| s.as_str().to_string()).unwrap_or_default();
        let mut answer = BasicProperties::default();
        if let Some(c) = got.properties.correlation_id() {
            answer = answer.with_correlation_id(c.clone());
        }
        let answer_body = format!("re:{}", text(&got.data));
        let sent = ch.basic_publish(sn(""), sn(&reply_to), BasicPublishOptions::default(), answer_body.as_bytes(), answer).await;
        sent.map_err(|e| self.lost(e))?.await.map_err(|e| self.lost(e))?;
        let mut r = Fields::new();
        r.insert("replyTo".into(), reply_to);
        r.insert("reply".into(), String::new());
        r.insert("correlation".into(), String::new());
        if let Ok(Some(Ok(d))) = tokio::time::timeout(Duration::from_secs(10), replies.next()).await {
            r.insert("reply".into(), text(&d.data));
            r.insert("correlation".into(), d.properties.correlation_id().as_ref().map(|s| s.as_str().to_string()).unwrap_or_default());
        }
        if ch.status().connected() {
            ch.basic_cancel(requests.tag(), BasicCancelOptions::default()).await.map_err(|e| self.lost(e))?;
            ch.basic_cancel(replies.tag(), BasicCancelOptions::default()).await.map_err(|e| self.lost(e))?;
        }
        Ok(r)
    }

    /// Consumes until `count` deliveries arrive or `timeout` passes; the consumer is cancelled at the end and the deliveries
    /// stay unacknowledged (RabbitMQ does not requeue what a cancelled consumer holds).
    async fn collect(&mut self, queue: &str, count: usize, timeout: Duration, no_ack: bool, args: FieldTable) -> Res<Vec<Message>> {
        let ch = self.channel().await?;
        let mut consumer = ch
            .basic_consume(sn(queue), sn(""), BasicConsumeOptions { no_ack, ..Default::default() }, args)
            .await
            .map_err(|e| self.lost(e))?;
        let tag = consumer.tag();
        let deadline = Instant::now() + timeout;
        let mut got = Vec::new();
        while got.len() < count {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match tokio::time::timeout(left, consumer.next()).await {
                Err(_) | Ok(None) => break,
                Ok(Some(Err(e))) => return Err(self.lost(e)),
                Ok(Some(Ok(d))) => got.push(Message {
                    tag: d.delivery_tag,
                    redelivered: d.redelivered,
                    exchange: d.exchange.as_str().to_string(),
                    routing_key: d.routing_key.as_str().to_string(),
                    props: d.properties.clone(),
                    body: d.data.clone(),
                }),
            }
        }
        if ch.status().connected() {
            ch.basic_cancel(tag, BasicCancelOptions::default()).await.map_err(|e| self.lost(e))?;
        }
        Ok(got)
    }
}

fn consumed(got: &[Message]) -> (Fields, Vec<u64>) {
    let mut r = Fields::new();
    let bodies: Vec<String> = got.iter().map(|m| text(&m.body)).collect();
    let mut sorted = bodies.clone();
    sorted.sort();
    let tags: Vec<u64> = got.iter().map(|m| m.tag).collect();
    if let Some(first) = got.first() {
        message_fields(first, &mut r);
    }
    r.insert("count".into(), got.len().to_string());
    r.insert("bodies".into(), bodies.join(","));
    r.insert("sorted".into(), sorted.join(","));
    r.insert("lastTag".into(), tags.iter().max().map(|t| t.to_string()).unwrap_or_default());
    (r, tags)
}

async fn run(st: &mut State, ctx: &Ctx, op: &str, p: &HashMap<String, String>, raw: &HashMap<String, String>, vars: &Vars) -> Res<(Fields, Vec<u64>)> {
    let mut r = Fields::new();
    let args = |name: &str| -> Res<FieldTable> { field_table(&ctx.items(raw.get(name), vars)) };
    match op {
        "useCredentials" => {
            st.drop_connection().await;
            let (u, pw) = ctx.args.get(&format!("cred:{}", get(p, "name"))).and_then(|c| c.split_once(':')).ok_or_else(|| Failure::Other("unknown credentials".into()))?;
            st.user = u.to_string();
            st.password = pw.to_string();
            st.vhost = p.get("vhost").cloned();
        }
        "closeChannel" => {
            let ch = st.channel().await?;
            let res = ch.close(200, "OK".into()).await;
            res.map_err(|e| st.lost(e))?;
            st.ch = None;
            st.confirm = false;
        }
        "closeConnection" => {
            st.connection().await?;
            st.drop_connection().await;
        }
        "confirmSelect" => {
            let ch = st.channel().await?;
            if !st.confirm {
                let res = ch.confirm_select(ConfirmSelectOptions::default()).await;
                res.map_err(|e| st.lost(e))?;
                st.confirm = true;
            }
        }
        "txSelect" => {
            let ch = st.channel().await?;
            let res = ch.tx_select().await;
            res.map_err(|e| st.lost(e))?;
        }
        "txCommit" => {
            let ch = st.channel().await?;
            let res = ch.tx_commit().await;
            res.map_err(|e| st.lost(e))?;
            // The messages the broker returned with no confirm are handed over here.
            let res = ch.wait_for_confirms().await;
            let returned = res.map_err(|e| st.lost(e))?;
            r.insert("returned".into(), if returned.is_empty() { "false" } else { "true" }.into());
            if let Some(m) = returned.last() {
                r.insert("replyCode".into(), m.reply_code.to_string());
            }
        }
        "txRollback" => {
            let ch = st.channel().await?;
            let res = ch.tx_rollback().await;
            res.map_err(|e| st.lost(e))?;
        }
        "qos" => {
            let ch = st.channel().await?;
            let n: u16 = get(p, "prefetch").parse().map_err(|_| Failure::Other("bad prefetch".into()))?;
            let res = ch.basic_qos(n, BasicQosOptions { global: flag(p, "global") }).await;
            res.map_err(|e| st.lost(e))?;
        }
        "declareQueue" => {
            let ch = st.channel().await?;
            let opts = QueueDeclareOptions {
                passive: flag(p, "passive"),
                durable: flag(p, "durable"),
                exclusive: flag(p, "exclusive"),
                auto_delete: flag(p, "autoDelete"),
                nowait: false,
            };
            let res = ch.queue_declare(sn(get(p, "name")), opts, args("args")?).await;
            let q = res.map_err(|e| st.lost(e))?;
            r.insert("queue".into(), q.name().as_str().to_string());
            r.insert("messages".into(), q.message_count().to_string());
            r.insert("consumers".into(), q.consumer_count().to_string());
        }
        "deleteQueue" => {
            let ch = st.channel().await?;
            let opts = QueueDeleteOptions { if_unused: flag(p, "ifUnused"), if_empty: flag(p, "ifEmpty"), nowait: false };
            let res = ch.queue_delete(sn(get(p, "queue")), opts).await;
            r.insert("messages".into(), res.map_err(|e| st.lost(e))?.to_string());
        }
        "purgeQueue" => {
            let ch = st.channel().await?;
            let res = ch.queue_purge(sn(get(p, "queue")), QueuePurgeOptions::default()).await;
            r.insert("messages".into(), res.map_err(|e| st.lost(e))?.to_string());
        }
        "declareExchange" => {
            let ch = st.channel().await?;
            let opts = ExchangeDeclareOptions {
                passive: flag(p, "passive"),
                durable: flag(p, "durable"),
                auto_delete: flag(p, "autoDelete"),
                internal: flag(p, "internal"),
                nowait: false,
            };
            let kind = exchange_kind(p.get("type").map(String::as_str).unwrap_or("direct"));
            let res = ch.exchange_declare(sn(get(p, "name")), kind, opts, args("args")?).await;
            res.map_err(|e| st.lost(e))?;
        }
        "deleteExchange" => {
            let ch = st.channel().await?;
            let res = ch.exchange_delete(sn(get(p, "name")), ExchangeDeleteOptions::default()).await;
            res.map_err(|e| st.lost(e))?;
        }
        "bindQueue" => {
            let ch = st.channel().await?;
            let res = ch.queue_bind(sn(get(p, "queue")), sn(get(p, "exchange")), sn(get(p, "key")), QueueBindOptions::default(), args("args")?).await;
            res.map_err(|e| st.lost(e))?;
        }
        "unbindQueue" => {
            let ch = st.channel().await?;
            let res = ch.queue_unbind(sn(get(p, "queue")), sn(get(p, "exchange")), sn(get(p, "key")), args("args")?).await;
            res.map_err(|e| st.lost(e))?;
        }
        "bindExchange" => {
            let ch = st.channel().await?;
            let res = ch
                .exchange_bind(sn(get(p, "destination")), sn(get(p, "source")), sn(get(p, "key")), ExchangeBindOptions::default(), FieldTable::default())
                .await;
            res.map_err(|e| st.lost(e))?;
        }
        "unbindExchange" => {
            let ch = st.channel().await?;
            let res = ch
                .exchange_unbind(sn(get(p, "destination")), sn(get(p, "source")), sn(get(p, "key")), ExchangeUnbindOptions::default(), FieldTable::default())
                .await;
            res.map_err(|e| st.lost(e))?;
        }
        "publish" => {
            let body = match p.get("bodyB64") {
                Some(b) => B64.decode(b).map_err(|e| Failure::Other(e.to_string()))?,
                None => get(p, "body").as_bytes().to_vec(),
            };
            let props = properties(p, raw, ctx, vars)?;
            r = st.publish_one(get(p, "exchange"), get(p, "key"), &body, props, flag(p, "mandatory")).await?;
        }
        "directReply" => {
            r = st.direct_reply(get(p, "queue"), get(p, "body")).await?;
        }
        "publishBig" => {
            let size: usize = get(p, "size").parse().map_err(|_| Failure::Other("bad size".into()))?;
            let props = properties(p, raw, ctx, vars)?;
            r = st.publish_one(get(p, "exchange"), get(p, "key"), &vec![b'x'; size], props, false).await?;
        }
        "publishMany" => {
            let mut ok = 0;
            for body in ctx.items(raw.get("bodies"), vars) {
                let props = properties(p, raw, ctx, vars)?;
                let one = st.publish_one(get(p, "exchange"), get(p, "key"), body.as_bytes(), props, false).await?;
                if one.get("confirmed").map(String::as_str) == Some("true") {
                    ok += 1;
                }
            }
            r.insert("ok".into(), ok.to_string());
        }
        "get" => {
            let ch = st.channel().await?;
            let res = ch.basic_get(sn(get(p, "queue")), BasicGetOptions { no_ack: flag(p, "noAck") }).await;
            match res.map_err(|e| st.lost(e))? {
                None => {
                    r.insert("empty".into(), "true".into());
                }
                Some(m) => {
                    let msg = Message {
                        tag: m.delivery.delivery_tag,
                        redelivered: m.delivery.redelivered,
                        exchange: m.delivery.exchange.as_str().to_string(),
                        routing_key: m.delivery.routing_key.as_str().to_string(),
                        props: m.delivery.properties.clone(),
                        body: m.delivery.data.clone(),
                    };
                    message_fields(&msg, &mut r);
                    r.insert("messageCount".into(), m.message_count.to_string());
                }
            }
        }
        "consume" => {
            let count: usize = get(p, "count").parse().unwrap_or(1);
            let timeout: f64 = get(p, "timeout").parse().unwrap_or(5.0);
            let got = st.collect(get(p, "queue"), count, Duration::from_secs_f64(timeout), flag(p, "noAck"), args("args")?).await?;
            return Ok(consumed(&got));
        }
        "drainAll" => {
            let want: usize = get(p, "count").parse().unwrap_or(1);
            let deadline = Instant::now() + Duration::from_secs_f64(get(p, "timeout").parse().unwrap_or(10.0));
            let mut got = Vec::new();
            while got.len() < want && Instant::now() < deadline {
                let left = deadline.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(100), Duration::from_secs(1));
                let batch = st.collect(get(p, "queue"), want - got.len(), left, false, FieldTable::default()).await?;
                let ch = st.channel().await?;
                for m in &batch {
                    let res = ch.basic_ack(m.tag, BasicAckOptions::default()).await;
                    res.map_err(|e| st.lost(e))?;
                }
                got.extend(batch);
            }
            st.barrier().await?;
            return Ok(consumed(&got));
        }
        "ack" => {
            let ch = st.channel().await?;
            let tag: u64 = get(p, "tag").parse().map_err(|_| Failure::Other("bad tag".into()))?;
            let res = ch.basic_ack(tag, BasicAckOptions { multiple: flag(p, "multiple") }).await;
            res.map_err(|e| st.lost(e))?;
            st.barrier().await?;
        }
        "ackAll" => {
            let from = get(p, "from").trim_start_matches('$');
            let tags = vars.get(from).map(|v| v.1.clone()).unwrap_or_default();
            let ch = st.channel().await?;
            for tag in &tags {
                let res = ch.basic_ack(*tag, BasicAckOptions::default()).await;
                res.map_err(|e| st.lost(e))?;
            }
            st.barrier().await?;
            r.insert("count".into(), tags.len().to_string());
        }
        "nack" => {
            let ch = st.channel().await?;
            let tag: u64 = get(p, "tag").parse().map_err(|_| Failure::Other("bad tag".into()))?;
            let res = ch.basic_nack(tag, BasicNackOptions { multiple: flag(p, "multiple"), requeue: get(p, "requeue") != "false" }).await;
            res.map_err(|e| st.lost(e))?;
            st.barrier().await?;
        }
        "reject" => {
            let ch = st.channel().await?;
            let tag: u64 = get(p, "tag").parse().map_err(|_| Failure::Other("bad tag".into()))?;
            let res = ch.basic_reject(tag, BasicRejectOptions { requeue: get(p, "requeue") != "false" }).await;
            res.map_err(|e| st.lost(e))?;
            st.barrier().await?;
        }
        other => return Err(Failure::Other(format!("unknown operation {other}"))),
    }
    Ok((r, vec![]))
}

async fn run_file(st: &mut State, ctx: &Ctx, path: &str, vars: &mut Vars, unreachable: bool) -> [u32; 3] {
    let mut counts = [0u32; 3];
    let name = path.rsplit('/').next().unwrap_or(path);
    let content = std::fs::read_to_string(path).unwrap_or_default();
    for (n, line) in content.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (head, tail) = t.split_once(" => ").unwrap_or((t, ""));
        let mut parts = head.split_whitespace();
        let op = parts.next().unwrap_or("").to_string();
        let mut p = HashMap::new();
        let mut raw = HashMap::new();
        for part in parts {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            raw.insert(k.to_string(), v.to_string());
            p.insert(k.to_string(), ctx.expand(v, vars));
        }
        let mut expects = Vec::new();
        let mut expected: Option<String> = None;
        for token in tail.split_whitespace() {
            let key_end = token.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(token.len());
            let pos = [">=", "<=", "!=", "=", "~"].into_iter().find(|o| token[key_end..].starts_with(o)).map(|o| (key_end, o));
            if let Some((i, o)) = pos {
                let e = (token[..i].to_string(), o.to_string(), ctx.expand(&token[i + o.len()..], vars));
                if e.0 == "error" {
                    expected = Some(e.2.clone());
                }
                expects.push(e);
            }
        }
        let (status, detail) = if unreachable && op != "useCredentials" {
            ("CONNECT", "unreachable".to_string())
        } else {
            match run(st, ctx, &op, &p, &raw, vars).await {
                Ok((r, tags)) => {
                    let outcome = if let Some(e) = &expected {
                        ("FAIL", format!("expected error {e} but the call worked"))
                    } else if let Some(problem) = check(&r, &expects) {
                        ("FAIL", problem)
                    } else {
                        ("PASS", String::new())
                    };
                    if let Some(a) = p.get("as") {
                        vars.insert(a.clone(), (r, tags));
                    }
                    outcome
                }
                Err(Failure::Amqp(a)) => match &expected {
                    Some(e) if e.split('|').any(|c| c == a.code) => {
                        let mut f = Fields::new();
                        f.insert("closed".into(), a.closed.into());
                        match check(&f, &expects) {
                            Some(problem) => ("FAIL", format!("error {}, but {}", a.code, problem)),
                            None => ("PASS", String::new()),
                        }
                    }
                    _ => ("FAIL", format!("error {} ({}): {}", a.code, a.closed, a.text.chars().take(160).collect::<String>())),
                },
                Err(Failure::Other(e)) => {
                    st.drop_connection().await;
                    ("FAIL", e.chars().take(200).collect())
                }
            }
        };
        counts[match status {
            "PASS" => 0,
            "FAIL" => 1,
            _ => 2,
        }] += 1;
        let sep = if detail.is_empty() { String::new() } else { format!(" :: {detail}") };
        println!("RESULT {status} {name}:{} {op}{sep}", n + 1);
    }
    counts
}

#[tokio::main]
async fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut args = HashMap::new();
    let mut files = Vec::new();
    for pair in argv.chunks(2) {
        let key = pair[0].trim_start_matches("--");
        let value = pair.get(1).cloned().unwrap_or_default();
        match key {
            "scenario" => files.push(value),
            "cred" => {
                let (name, cred) = value.split_once('=').unwrap_or((&value, ""));
                args.insert(format!("cred:{name}"), cred.to_string());
            }
            _ => {
                args.insert(key.to_string(), value);
            }
        }
    }
    // amqp://user:password@host:port
    let uri = args.get("uri").cloned().unwrap_or_default();
    let rest = uri.trim_start_matches("amqp://");
    let (userinfo, hostport) = rest.rsplit_once('@').unwrap_or(("", rest));
    let (user, password) = userinfo.split_once(':').unwrap_or((userinfo, ""));
    let hostport = hostport.split('/').next().unwrap_or("");
    let (host, port) = hostport.rsplit_once(':').map(|(h, p)| (h, p.parse().unwrap_or(5672))).unwrap_or((hostport, 5672));
    let mut st = State {
        host: host.to_string(),
        port,
        user: unquote(user),
        password: unquote(password),
        vhost: None,
        conn: None,
        events: None,
        ch: None,
        confirm: false,
    };
    let unreachable = tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect((host, port)))
        .await
        .map(|r| r.is_err())
        .unwrap_or(true);
    let ctx = Ctx { args };
    let mut vars = Vars::new();
    let mut total = [0u32; 3];
    for f in &files {
        let c = run_file(&mut st, &ctx, f, &mut vars, unreachable).await;
        for k in 0..3 {
            total[k] += c[k];
        }
    }
    st.drop_connection().await;
    println!(
        "SUMMARY lang={} variant={} client={} pass={} fail={} connect={}",
        ctx.args.get("lang").map(String::as_str).unwrap_or(""),
        ctx.args.get("variant").map(String::as_str).unwrap_or(""),
        ctx.args.get("client").map(String::as_str).unwrap_or("lapin"),
        total[0],
        total[1],
        total[2]
    );
}
