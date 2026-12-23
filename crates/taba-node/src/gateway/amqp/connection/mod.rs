//! One AMQP connection (doc 39, "AMQP connection, channels and consumers"): the handshake with the token as password,
//! the channels, the consumers fed by one stream session, the acknowledgements, the publisher confirms, the heartbeat,
//! the renewal of the visibility of what is in flight, and the goodbye of a draining node (`320 CONNECTION_FORCED`).
//!
//! Everything a connection does runs in its own task, one frame at a time: the order of the client's methods is the
//! order of their effects, as AMQP requires. The one exception is a run of `basic.publish`: the publications that
//! arrive together for one target go in one batch call of the client API, several batches are in flight at once (up
//! to `PUBLISHING_MAX` messages), their confirms and returns go out in the order they were published, and any other
//! method of the connection waits for them first (D265).

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::StreamExt;
use futures_util::stream::FuturesOrdered;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufWriter, ReadHalf, WriteHalf};
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::time::Instant;

use super::codec::{
    ContentHeader, FRAME_BODY, FRAME_END, FRAME_HEADER, FRAME_HEARTBEAT, FRAME_METHOD, FRAME_MIN,
    Field, Frame, Method, PROTOCOL_HEADER, Properties, Table, Writer, out,
};
use super::message::{self, Stored};
use super::resources::{
    Api, Destination, Names, Outgoing, QueueInfo, Wire, max_age_secs, queue_spec,
};
use super::{Amqp, AmqpError, code};
use crate::core::content::{BodyKind, ContentType};
use crate::engine::messages::Delivered;
use crate::engine::stream::{Outcome, Session, Source};
use crate::gateway::backend::Caller;
use crate::gateway::connection::Io;
use crate::gateway::connection::auth::{self, Identity};
use crate::gateway::connection::session::{Deliveries, InFlight, Settle, settle};

mod transaction;

use self::transaction::Transaction;

/// How often the token of an open connection is checked again (a revoked token closes it; RMQ-24).
const REVALIDATE: Duration = Duration::from_secs(30);
/// How long the handshake may take.
const HANDSHAKE: Duration = Duration::from_secs(10);
/// The most channels a connection may open.
const CHANNEL_MAX: u16 = 2047;
/// The most publications of one connection in flight or waiting for their batch (D265); above it the connection
/// stops reading until a batch is answered, so a fast publisher is held back by TCP.
const PUBLISHING_MAX: usize = 1000;
/// The most messages and bytes of one batch call.
const BATCH_MAX: usize = 100;
const BATCH_BYTES: usize = 4 << 20;
/// The most batch calls of one connection in flight: while they are, the next batch keeps growing.
const BATCHES_IN_FLIGHT: usize = 8;
/// The numbers of the stream consumers' subscriptions start here, far above the stream session's (STR-10).
const STREAM_SUB_BASE: u64 = 1 << 48;
/// How long one read of a stream consumer waits for new records, in seconds (the client API's longest wait).
const STREAM_WAIT_SECS: u64 = 20;
/// The most records one read of a stream consumer asks for.
const STREAM_READ_MAX: usize = 1000;

/// A batch of publications in flight: the call to the client API and what each answer needs (the confirm, the return).
/// The output is how many publications the batch held and their answers (none if its task was lost).
type Publishing = Pin<Box<dyn Future<Output = (usize, Vec<Published>)> + Send>>;

/// A publication waiting for its batch.
struct Queued {
    ch: u16,
    seq: Option<u64>,
    mandatory: bool,
    properties: Properties,
    /// The body, kept only for a `basic.return` (a `mandatory` publication).
    body: Vec<u8>,
    out: Outgoing,
}

/// The batch being filled: the publications for one target that arrived together.
#[derive(Default)]
struct Batch {
    /// The AMQP exchange and the topic the call goes to.
    exchange: String,
    topic: String,
    items: Vec<Queued>,
    bytes: usize,
}

/// The answer of one publication.
struct Published {
    ch: u16,
    seq: Option<u64>,
    mandatory: bool,
    exchange: String,
    routing_key: String,
    properties: Properties,
    /// The body, kept only for a `basic.return` (a `mandatory` publication).
    body: Vec<u8>,
    result: Result<bool, AmqpError>,
}

/// Reads frames off the socket.
struct Frames {
    read: ReadHalf<Box<dyn Io>>,
    buf: Vec<u8>,
    frame_max: u32,
}

impl Frames {
    /// Whether a whole frame already arrived (the next `next` answers without reading).
    fn ready(&self) -> bool {
        matches!(
            Frame::parse(&self.buf, self.frame_max),
            Ok(Some(_)) | Err(_)
        )
    }

    /// The next frame. Cancel-safe: a read cut in the middle loses nothing. `Ok(None)` when the client closed.
    async fn next(&mut self) -> Result<Option<Frame>, AmqpError> {
        loop {
            match Frame::parse(&self.buf, self.frame_max) {
                Ok(Some((frame, used))) => {
                    self.buf.drain(..used);
                    return Ok(Some(frame));
                }
                Ok(None) => {}
                Err(e) => {
                    return Err(AmqpError::connection(
                        code::FRAME_ERROR,
                        &format!("FRAME_ERROR - {e}"),
                    ));
                }
            }
            self.buf.reserve(64 * 1024);
            match self.read.read_buf(&mut self.buf).await {
                Ok(0) | Err(_) => return Ok(None),
                Ok(_) => {}
            }
        }
    }
}

type Out = BufWriter<WriteHalf<Box<dyn Io>>>;

async fn send(out: &mut Out, frame: Frame) {
    let mut bytes = Vec::with_capacity(frame.payload.len() + 8);
    frame.write(&mut bytes);
    let _ = out.write_all(&bytes).await;
}

async fn send_method(out: &mut Out, channel: u16, method: Writer) {
    send(out, method.frame(FRAME_METHOD, channel)).await;
}

/// A method with content: the method, the header and the body cut to the frame size.
async fn send_content(
    out: &mut Out,
    channel: u16,
    frame_max: u32,
    method: Writer,
    properties: Properties,
    body: &[u8],
) {
    send_method(out, channel, method).await;
    let header = ContentHeader {
        class: 60,
        body_size: body.len() as u64,
        properties,
    };
    send(
        out,
        Frame {
            kind: FRAME_HEADER,
            channel,
            payload: header.encode(),
        },
    )
    .await;
    let size = (frame_max as usize).saturating_sub(8).max(1);
    for chunk in body.chunks(size) {
        send(
            out,
            Frame {
                kind: FRAME_BODY,
                channel,
                payload: chunk.to_vec(),
            },
        )
        .await;
    }
}

fn server_properties() -> Table {
    let capabilities = Table::from(
        [
            "publisher_confirms",
            "exchange_exchange_bindings",
            "basic.nack",
            "consumer_cancel_notify",
            "authentication_failure_close",
            "per_consumer_qos",
            "connection.blocked",
        ]
        .map(|c| (c.to_owned(), Field::Bool(c != "connection.blocked"))),
    );
    Table::from([
        ("product".into(), Field::string("Taba")),
        ("version".into(), Field::string(env!("CARGO_PKG_VERSION"))),
        ("platform".into(), Field::string("Rust")),
        (
            "information".into(),
            Field::string("Taba AMQP 0-9-1 gateway; see doc 39"),
        ),
        ("capabilities".into(), Field::Table(capabilities)),
    ])
}

/// Reads the next method of channel 0 during the handshake.
async fn handshake_method(frames: &mut Frames) -> Option<Method> {
    loop {
        let frame = tokio::time::timeout(HANDSHAKE, frames.next())
            .await
            .ok()?
            .ok()??;
        match frame.kind {
            FRAME_HEARTBEAT => continue,
            FRAME_METHOD => return Method::decode(&frame.payload).ok(),
            _ => return None,
        }
    }
}

async fn protocol_header(frames: &mut Frames, out: &mut Out) -> bool {
    let mut header = [0u8; 8];
    let ok = matches!(
        tokio::time::timeout(HANDSHAKE, frames.read.read_exact(&mut header)).await,
        Ok(Ok(_))
    );
    if !ok || &header != PROTOCOL_HEADER {
        let _ = out.write_all(PROTOCOL_HEADER).await;
        let _ = out.flush().await;
        return false;
    }
    true
}

/// The password of `connection.start-ok`: the third part of `PLAIN` (`\0user\0password`), or `PASSWORD` of `AMQPLAIN`.
pub fn password(mechanism: &str, response: &[u8]) -> Option<String> {
    match mechanism {
        "PLAIN" => {
            let mut parts = response.split(|b| *b == 0);
            let (_authzid, _user, pass) = (parts.next()?, parts.next()?, parts.next()?);
            String::from_utf8(pass.to_vec()).ok()
        }
        "AMQPLAIN" => {
            // A field table without the length in front.
            let mut framed = (response.len() as u32).to_be_bytes().to_vec();
            framed.extend_from_slice(response);
            let table = super::codec::Reader::new(&framed).table().ok()?;
            table.get("PASSWORD")?.as_str().map(str::to_owned)
        }
        _ => None,
    }
}

async fn close_connection(out: &mut Out, code: u16, text: &str, failing: (u16, u16)) {
    send_method(out, 0, out::close(10, code, text, failing)).await;
    let _ = out.flush().await;
}

/// A connection above the limits: the handshake up to the credentials, then `530 NOT_ALLOWED`.
pub async fn refuse(io: Box<dyn Io>, reason: &'static str) {
    let (read, write) = tokio::io::split(io);
    let mut frames = Frames {
        read,
        buf: Vec::new(),
        frame_max: FRAME_MIN * 32,
    };
    let mut out = BufWriter::new(write);
    if !protocol_header(&mut frames, &mut out).await {
        return;
    }
    send_method(&mut out, 0, out::connection_start(&server_properties())).await;
    let _ = out.flush().await;
    if handshake_method(&mut frames).await.is_some() {
        close_connection(
            &mut out,
            code::NOT_ALLOWED,
            &format!("NOT_ALLOWED - the node refuses new connections ({reason}); try another node"),
            (10, 11),
        )
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(1), handshake_method(&mut frames)).await;
    }
}

/// A publication being received: the method, then the header, then the body frames.
struct Pending {
    exchange: String,
    routing_key: String,
    mandatory: bool,
    header: Option<ContentHeader>,
    body: Vec<u8>,
}

struct Consumer {
    /// The AMQP queue name.
    queue: String,
    /// The subscriptions of the stream session (the queue, and the dead-letter of its alias source).
    subs: Vec<u64>,
    topics: Vec<String>,
    no_ack: bool,
    /// The reader of a stream queue's consumer (STR-10); `None` for a queue.
    stream: Option<StreamReader>,
}

/// The reader of a stream consumer (STR-10): its own task reads partition 0 of the stream from an offset with the client
/// API and sends the records to the connection. The channel's prefetch is its credit (`Conn::stream_credit`), which
/// `ack`, `nack` and `reject` give back (nothing is settled: in a stream the position belongs to the application).
/// Dropping it stops the task.
struct StreamReader {
    task: tokio::task::JoinHandle<()>,
}

impl Drop for StreamReader {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Where a stream consumer starts (`x-stream-offset`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum StreamStart {
    First,
    /// The last record (RabbitMQ: the start of the last chunk).
    Last,
    /// What is published from now on (RabbitMQ's default).
    Next,
    Offset(u64),
    /// The first record at or after this instant, in milliseconds.
    At(u64),
}

/// `x-stream-offset` of a `basic.consume`: `first`, `last`, `next`, an offset, a timestamp, or an interval back from
/// now (`1h`, `30m`...).
fn stream_start(args: &Table, now_ms: u64) -> Result<StreamStart, AmqpError> {
    let invalid = || {
        AmqpError::channel(
            code::PRECONDITION_FAILED,
            "PRECONDITION_FAILED - x-stream-offset: first, last, next, an offset, a timestamp or an interval (doc 39)",
        )
    };
    if args.contains_key("x-stream-filter") {
        return Err(AmqpError::channel(
            code::PRECONDITION_FAILED,
            "PRECONDITION_FAILED - x-stream-filter: Taba does not filter a stream (doc 39)",
        ));
    }
    match args.get("x-stream-offset") {
        None => Ok(StreamStart::Next),
        Some(Field::Timestamp(secs)) => Ok(StreamStart::At(secs.saturating_mul(1000))),
        Some(field) => {
            if let Some(n) = field.as_i64() {
                return Ok(StreamStart::Offset(u64::try_from(n).unwrap_or(0)));
            }
            match field.as_str().ok_or_else(invalid)? {
                "first" => Ok(StreamStart::First),
                "last" => Ok(StreamStart::Last),
                "next" => Ok(StreamStart::Next),
                interval => max_age_secs(interval)
                    .map(|secs| StreamStart::At(now_ms.saturating_sub(secs.saturating_mul(1000))))
                    .ok_or_else(invalid),
            }
        }
    }
}

/// Records a stream consumer's reader brought for subscription `sub`; `None` when the stream is gone.
struct StreamRecords {
    sub: u64,
    topic: String,
    records: Option<Vec<StreamWire>>,
}

/// A record of `GET /topics/{topic}/messages?partition=0` on a stream.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreamWire {
    id: String,
    body: Box<serde_json::value::RawValue>,
    content_type: String,
    body_encoding: Option<String>,
    published_at: String,
    offset: u64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreamPage {
    messages: Vec<StreamWire>,
    next_offset: u64,
}

/// A delivery of a stream consumer: no receipt, nothing to settle (STR-10).
fn from_stream(item: &InFlight) -> bool {
    item.receipt.is_empty()
}

/// The start and the end of partition 0 of a stream, from the headers of an empty read.
async fn stream_bounds(amqp: &Amqp, caller: &Caller, topic: &str) -> Option<(u64, u64)> {
    let reply = amqp
        .backend
        .json(
            caller,
            axum::http::Method::GET,
            &format!("/topics/{topic}/messages?partition=0&from=latest&maxMessages=1&waitTime=0"),
            None,
        )
        .await
        .ok()
        .filter(|r| r.is_success())?;
    let header = |name: &str| {
        reply
            .headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
    };
    Some((header("taba-start-offset")?, header("taba-end-offset")?))
}

/// The reader of a stream consumer: reads with the credit it has, waits on the client API for new records, and starts
/// again from the next offset. An offset outside the log starts at its nearest end, as RabbitMQ does.
async fn read_stream(
    amqp: Arc<Amqp>,
    caller: Caller,
    topic: String,
    start: StreamStart,
    credit: Arc<Semaphore>,
    sub: u64,
    tx: mpsc::Sender<StreamRecords>,
) {
    let mut start = start;
    if start == StreamStart::Last {
        start = match stream_bounds(&amqp, &caller, &topic).await {
            Some((first, end)) if end > first => StreamStart::Offset(end - 1),
            Some((_, end)) => StreamStart::Offset(end),
            None => StreamStart::Next,
        };
    }
    loop {
        let Ok(permit) = credit.acquire().await else {
            return;
        };
        permit.forget();
        let mut asked = 1;
        while asked < STREAM_READ_MAX {
            let Ok(permit) = credit.try_acquire() else {
                break;
            };
            permit.forget();
            asked += 1;
        }
        let position = match &start {
            StreamStart::First => "from=earliest".to_owned(),
            StreamStart::Next | StreamStart::Last => "from=latest".to_owned(),
            StreamStart::Offset(n) => format!("offset={n}"),
            StreamStart::At(ms) => format!("from={}", crate::core::time::format_ms(*ms)),
        };
        let path = format!(
            "/topics/{topic}/messages?partition=0&{position}&maxMessages={asked}&waitTime={STREAM_WAIT_SECS}"
        );
        let reply = amqp
            .backend
            .json(&caller, axum::http::Method::GET, &path, None)
            .await;
        let page = match reply {
            Ok(reply) if reply.is_success() => {
                serde_json::from_slice::<StreamPage>(&reply.body).ok()
            }
            Ok(reply) if reply.status == 404 => {
                let _ = tx
                    .send(StreamRecords {
                        sub,
                        topic,
                        records: None,
                    })
                    .await;
                return;
            }
            Ok(reply) if reply.failure().code == "stream.offset-out-of-range" => {
                credit.add_permits(asked);
                if let (StreamStart::Offset(wanted), Some((first, end))) =
                    (&start, stream_bounds(&amqp, &caller, &topic).await)
                {
                    start = StreamStart::Offset((*wanted).clamp(first, end));
                    continue;
                }
                None
            }
            _ => None,
        };
        let Some(page) = page else {
            // The node could not answer now (a primary moving, a drain): try again in a moment.
            credit.add_permits(asked);
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        credit.add_permits(asked.saturating_sub(page.messages.len()));
        start = StreamStart::Offset(page.next_offset);
        if !page.messages.is_empty()
            && tx
                .send(StreamRecords {
                    sub,
                    topic: topic.clone(),
                    records: Some(page.messages),
                })
                .await
                .is_err()
        {
            return;
        }
    }
}

#[derive(Default)]
struct Channel {
    deliveries: Deliveries,
    confirm: bool,
    /// What waits for `tx.commit`, on a channel with `tx.select`.
    transaction: Option<Transaction>,
    publish_seq: u64,
    prefetch: u16,
    consumers: HashMap<String, Consumer>,
    pending: Option<Pending>,
    /// The server closed the channel and waits for `close-ok`; until then every frame is dropped.
    closing: bool,
    last_queue: Option<String>,
    /// The queue behind `amq.rabbitmq.reply-to` on this channel (D357): a server-named volatile queue of the
    /// connection, consumed with automatic acknowledgement.
    reply_queue: Option<String>,
}

impl Channel {
    /// What the client received and still holds: the acknowledgements of a transaction only count at its commit.
    fn unsettled(&self) -> impl Iterator<Item = &InFlight> {
        let acknowledged = self.transaction.iter().flat_map(Transaction::deliveries);
        self.deliveries.iter().chain(acknowledged)
    }
}

/// The pseudo-queue of direct reply-to, and the prefix of the `reply_to` a request carries (D357).
pub const REPLY_TO: &str = "amq.rabbitmq.reply-to";
const REPLY_TO_PREFIX: &str = "amq.rabbitmq.reply-to.";

/// One delivered message, from a `basic.get` or the stream session, ready to become AMQP.
struct Incoming {
    topic: String,
    id: String,
    receipt: String,
    stored: Stored,
    delivery_count: u32,
    published_ms: u64,
    dead_letter_reason: Option<String>,
    dead_lettered_ms: Option<u64>,
    /// The offset of a stream record (the `x-stream-offset` header of its delivery).
    stream_offset: Option<u64>,
}

/// The bytes of a body as the client API gives it: JSON as it is, a text as a string, anything else in base64.
fn wire_body(raw: &str, encoding: Option<&str>, content_type: &str) -> Vec<u8> {
    if encoding == Some("base64") {
        serde_json::from_str::<String>(raw)
            .ok()
            .and_then(|s| STANDARD.decode(s).ok())
            .unwrap_or_default()
    } else {
        match ContentType::parse(content_type).map(|c| c.kind()) {
            Ok(BodyKind::Json) => raw.as_bytes().to_vec(),
            _ => serde_json::from_str::<String>(raw)
                .map(String::into_bytes)
                .unwrap_or_else(|_| raw.as_bytes().to_vec()),
        }
    }
}

impl Incoming {
    fn from_stream(topic: &str, w: StreamWire) -> Self {
        let body = wire_body(w.body.get(), w.body_encoding.as_deref(), &w.content_type);
        Self {
            topic: topic.to_owned(),
            id: w.id,
            receipt: String::new(),
            stored: Stored {
                body,
                content_type: w.content_type,
            },
            delivery_count: 1,
            published_ms: crate::core::time::parse_ms(&w.published_at).unwrap_or(0),
            dead_letter_reason: None,
            dead_lettered_ms: None,
            stream_offset: Some(w.offset),
        }
    }

    fn from_wire(topic: &str, w: Wire) -> Self {
        let body = wire_body(w.body.get(), w.body_encoding.as_deref(), &w.content_type);
        Self {
            topic: topic.to_owned(),
            id: w.id,
            receipt: w.receipt_token,
            stored: Stored {
                body,
                content_type: w.content_type,
            },
            delivery_count: w.delivery_count,
            published_ms: crate::core::time::parse_ms(&w.published_at).unwrap_or(0),
            dead_letter_reason: w.dead_letter_reason,
            dead_lettered_ms: w
                .dead_lettered_at
                .as_deref()
                .and_then(crate::core::time::parse_ms),
            stream_offset: None,
        }
    }

    fn from_delivered(topic: &str, d: Delivered) -> Self {
        use crate::core::content::Body;
        let body = match d.body {
            Body::Json(raw) => raw.get().as_bytes().to_vec(),
            Body::Text(text) => text.into_bytes(),
            Body::Base64(b64) => STANDARD.decode(b64).unwrap_or_default(),
        };
        Self {
            topic: topic.to_owned(),
            id: d.id,
            receipt: d.receipt_token,
            stored: Stored {
                body,
                content_type: d.content_type,
            },
            delivery_count: d.delivery_count,
            published_ms: d.published_ms,
            dead_letter_reason: d.dead_letter_reason,
            dead_lettered_ms: d.dead_lettered_ms,
            stream_offset: None,
        }
    }
}

struct Conn {
    amqp: Arc<Amqp>,
    caller: Caller,
    identity: Identity,
    names: Names,
    frames: Frames,
    out: Out,
    frame_max: u32,
    heartbeat: Option<Duration>,
    channels: HashMap<u16, Channel>,
    session: Session<dyn Source>,
    outcomes: mpsc::Receiver<Outcome>,
    /// Subscription of the stream session → (channel, consumer tag).
    subs: HashMap<u64, (u16, String)>,
    /// The queues the server named for this connection: deleted when it closes (RMQ-14).
    owned: Vec<String>,
    /// For each source topic, whether it has a dead-letter alias (where a `reject` without requeue goes), and the
    /// AMQP name of a topic (for `x-death`).
    has_alias: HashMap<String, bool>,
    original_names: HashMap<String, String>,
    /// The batches of publications in flight, answered in the order they were made, and how many messages they hold
    /// (D265).
    publishing: FuturesOrdered<Publishing>,
    in_flight: usize,
    batch: Batch,
    /// What was delivered without an acknowledgement to wait for (`no_ack`, or expired): acknowledged together, in a
    /// task of its own, once the deliveries at hand are out (D265).
    auto_acks: Vec<InFlight>,
    /// The `basic.ack`s that arrived together: settled in one batch call of their own task, which gives the credit
    /// back when it is done (D265).
    acks: Vec<InFlight>,
    /// The tasks settling acknowledgements: a method that is not a publication or a settlement waits for them, so it
    /// sees their effect (the count of `queue.declare-ok`).
    settling: Vec<tokio::task::JoinHandle<()>>,
    /// The exchanges this connection already found, by AMQP name → distributor: one call per publication.
    /// And whether it is an `x-delayed-message` one (D355).
    exchanges: HashMap<String, (String, bool)>,
    /// What the readers of the stream consumers bring, and the credit of each (STR-10).
    stream_tx: mpsc::Sender<StreamRecords>,
    stream_rx: mpsc::Receiver<StreamRecords>,
    stream_credit: HashMap<u64, Arc<Semaphore>>,
    next_stream_sub: u64,
    last_read: Instant,
    peer: SocketAddr,
}

/// Serves one connection until it closes.
pub async fn run(
    amqp: Arc<Amqp>,
    io: Box<dyn Io>,
    peer: SocketAddr,
    mut closing: watch::Receiver<bool>,
) {
    let (read, write) = tokio::io::split(io);
    let mut frames = Frames {
        read,
        buf: Vec::new(),
        frame_max: amqp.settings.frame_max,
    };
    let mut out = BufWriter::new(write);
    let Some((caller, identity, frame_max, heartbeat)) =
        handshake(&amqp, &mut frames, &mut out, peer).await
    else {
        return;
    };
    frames.frame_max = frame_max;
    let session = Session::new(amqp.source.clone());
    let (tx, outcomes) = mpsc::channel(16);
    let runner = session.clone().spawn(tx);
    let names = Names {
        dead_letter_suffix: amqp.settings.dead_letter_suffix.clone(),
    };
    let (stream_tx, stream_rx) = mpsc::channel(16);
    let mut conn = Conn {
        amqp,
        caller,
        identity,
        names,
        frames,
        out,
        frame_max,
        heartbeat,
        channels: HashMap::new(),
        session,
        outcomes,
        subs: HashMap::new(),
        owned: Vec::new(),
        has_alias: HashMap::new(),
        original_names: HashMap::new(),
        publishing: FuturesOrdered::new(),
        in_flight: 0,
        batch: Batch::default(),
        auto_acks: Vec::new(),
        acks: Vec::new(),
        settling: Vec::new(),
        exchanges: HashMap::new(),
        stream_tx,
        stream_rx,
        stream_credit: HashMap::new(),
        next_stream_sub: STREAM_SUB_BASE,
        last_read: Instant::now(),
        peer,
    };
    conn.serve(&mut closing).await;
    conn.cleanup().await;
    runner.abort();
}

/// The handshake: protocol header, start, credentials (the token), tune, open with the vhost `/`.
async fn handshake(
    amqp: &Amqp,
    frames: &mut Frames,
    out: &mut Out,
    peer: SocketAddr,
) -> Option<(Caller, Identity, u32, Option<Duration>)> {
    if !protocol_header(frames, out).await {
        return None;
    }
    send_method(out, 0, out::connection_start(&server_properties())).await;
    let _ = out.flush().await;
    let Some(Method::ConnectionStartOk {
        mechanism,
        response,
        ..
    }) = handshake_method(frames).await
    else {
        return None;
    };
    let token = password(&mechanism, &response).filter(|t| !t.is_empty());
    let caller = auth::caller(token, peer);
    let identity = match auth::authenticate(&amqp.backend, &caller).await {
        Ok(identity) => identity,
        Err(failure) => {
            tracing::info!(%peer, status = failure.status, "amqp connection refused: the password is not a valid token");
            let text = if failure.status == 401 || failure.status == 403 {
                format!(
                    "ACCESS_REFUSED - Login was refused using authentication mechanism {mechanism}: the password must be a Taba token"
                )
            } else {
                format!("ACCESS_REFUSED - {}", failure.message)
            };
            close_connection(out, code::ACCESS_REFUSED, &text, (10, 11)).await;
            let _ = tokio::time::timeout(Duration::from_secs(1), handshake_method(frames)).await;
            return None;
        }
    };
    let heartbeat_secs = u16::try_from(amqp.settings.heartbeat.as_secs()).unwrap_or(u16::MAX);
    send_method(
        out,
        0,
        out::connection_tune(CHANNEL_MAX, amqp.settings.frame_max, heartbeat_secs),
    )
    .await;
    let _ = out.flush().await;
    let Some(Method::ConnectionTuneOk {
        frame_max,
        heartbeat,
        ..
    }) = handshake_method(frames).await
    else {
        return None;
    };
    let frame_max = if frame_max == 0 {
        amqp.settings.frame_max
    } else {
        frame_max.clamp(FRAME_MIN, amqp.settings.frame_max)
    };
    let heartbeat = (heartbeat > 0).then(|| Duration::from_secs(heartbeat.into()));
    let Some(Method::ConnectionOpen { vhost }) = handshake_method(frames).await else {
        return None;
    };
    if !(vhost.is_empty() || vhost == "/") {
        close_connection(
            out,
            code::NOT_ALLOWED,
            &format!("NOT_ALLOWED - vhost {vhost} not found: Taba has only the vhost /"),
            (10, 40),
        )
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(1), handshake_method(frames)).await;
        return None;
    }
    send_method(out, 0, out::connection_open_ok()).await;
    let _ = out.flush().await;
    Some((caller, identity, frame_max, heartbeat))
}

/// The class and method of a method frame, for the `close` that names what failed.
fn ids(payload: &[u8]) -> (u16, u16) {
    if payload.len() < 4 {
        return (0, 0);
    }
    (
        u16::from_be_bytes([payload[0], payload[1]]),
        u16::from_be_bytes([payload[2], payload[3]]),
    )
}

enum Flow {
    Continue,
    /// The connection ends (closed by the client, by an error or by the drain).
    End,
}

impl Conn {
    fn api(&self) -> Api<'_> {
        Api {
            backend: &self.amqp.backend,
            caller: &self.caller,
            names: &self.names,
        }
    }

    fn visibility_secs(&self) -> u64 {
        self.amqp.settings.visibility.as_secs().max(1)
    }

    async fn serve(&mut self, closing: &mut watch::Receiver<bool>) {
        let renew_every = (self.amqp.settings.visibility / 3).max(Duration::from_secs(1));
        let mut renew = tokio::time::interval_at(Instant::now() + renew_every, renew_every);
        let beat_every = self.heartbeat.unwrap_or(Duration::from_secs(3600));
        let mut beat = tokio::time::interval_at(Instant::now() + beat_every, beat_every);
        let mut revalidate = tokio::time::interval_at(Instant::now() + REVALIDATE, REVALIDATE);
        loop {
            // A batch goes as soon as nothing more has arrived, unless enough are in flight: then it keeps growing.
            if !self.batch.items.is_empty()
                && !self.frames.ready()
                && self.publishing.len() < BATCHES_IN_FLIGHT
            {
                self.flush_batch();
            }
            if !self.acks.is_empty() && !self.frames.ready() {
                self.flush_acks();
            }
            let reading = self.in_flight + self.batch.items.len() < PUBLISHING_MAX;
            let flow = tokio::select! {
                frame = self.frames.next(), if reading => match frame {
                    Ok(Some(frame)) => {
                        self.last_read = Instant::now();
                        self.on_frame(frame).await
                    }
                    Ok(None) => Flow::End,
                    Err(e) => self.fail_connection(e, (0, 0)).await,
                },
                Some(done) = self.publishing.next(), if !self.publishing.is_empty() => {
                    self.on_published(done).await
                }
                Some(outcome) = self.outcomes.recv() => {
                    self.on_outcome(outcome).await;
                    Flow::Continue
                }
                Some(records) = self.stream_rx.recv() => {
                    self.on_stream_records(records).await;
                    Flow::Continue
                }
                _ = beat.tick() => self.on_beat().await,
                _ = renew.tick() => self.on_renew().await,
                _ = revalidate.tick() => self.on_revalidate().await,
                () = crate::gateway::connection::closed(closing) => {
                    self.goodbye(code::CONNECTION_FORCED, "CONNECTION_FORCED - the node is draining; reconnect to another node").await;
                    Flow::End
                }
            };
            let _ = self.out.flush().await;
            if matches!(flow, Flow::End) {
                return;
            }
        }
    }

    /// Closes the connection from the server: `connection.close`, then waits a moment for `close-ok`.
    async fn goodbye(&mut self, code: u16, text: &str) {
        close_connection(&mut self.out, code, text, (0, 0)).await;
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(Some(frame)) = self.frames.next().await {
                if frame.kind == FRAME_METHOD
                    && frame.channel == 0
                    && matches!(
                        Method::decode(&frame.payload),
                        Ok(Method::ConnectionCloseOk | Method::ConnectionClose { .. })
                    )
                {
                    return;
                }
            }
        })
        .await;
    }

    async fn fail_connection(&mut self, e: AmqpError, failing: (u16, u16)) -> Flow {
        close_connection(&mut self.out, e.code, &e.text, failing).await;
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            while let Ok(Some(frame)) = self.frames.next().await {
                if frame.kind == FRAME_METHOD && frame.channel == 0 {
                    return;
                }
            }
        })
        .await;
        Flow::End
    }

    async fn on_beat(&mut self) -> Flow {
        let Some(hb) = self.heartbeat else {
            return Flow::Continue;
        };
        if self.last_read.elapsed() > hb * 2 {
            tracing::info!(peer = %self.peer, "amqp connection closed: missed heartbeats");
            return Flow::End;
        }
        send(
            &mut self.out,
            Frame {
                kind: FRAME_HEARTBEAT,
                channel: 0,
                payload: Vec::new(),
            },
        )
        .await;
        Flow::Continue
    }

    /// Renews the visibility of every delivery in flight, and closes a channel whose oldest delivery passed the consumer
    /// timeout.
    async fn on_renew(&mut self) -> Flow {
        let timeout = self.amqp.settings.consumer_timeout;
        let mut late = Vec::new();
        let mut items = Vec::new();
        for (id, ch) in &self.channels {
            if ch.unsettled().any(|d| d.since.elapsed() > timeout) {
                late.push(*id);
            } else {
                items.extend(ch.unsettled().filter(|d| !from_stream(d)).cloned());
            }
        }
        let vis = self.visibility_secs();
        let _ = settle(
            &self.amqp.backend,
            &self.caller,
            items.iter(),
            Settle::Renew(vis),
        )
        .await;
        for id in late {
            let e = AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - delivery acknowledgement on channel {id} timed out (consumer-timeout)"
                ),
            );
            self.fail_channel(id, e, (0, 0)).await;
        }
        Flow::Continue
    }

    /// Checks the token again: removed or expired closes the connection; a consumer whose queue the token no longer
    /// reaches is cancelled by the server.
    async fn on_revalidate(&mut self) -> Flow {
        match auth::authenticate(&self.amqp.backend, &self.caller).await {
            Ok(identity) => {
                self.identity = identity;
                let mut lost = Vec::new();
                for (ch_id, ch) in &self.channels {
                    for (tag, c) in &ch.consumers {
                        if c.topics
                            .first()
                            .is_some_and(|t| !self.identity.may_consume(t))
                        {
                            lost.push((*ch_id, tag.clone()));
                        }
                    }
                }
                for (ch, tag) in lost {
                    self.drop_consumer(ch, &tag);
                    send_method(&mut self.out, ch, out::basic_cancel(&tag)).await;
                }
                Flow::Continue
            }
            Err(f) if f.status == 401 => {
                self.goodbye(
                    code::CONNECTION_FORCED,
                    "CONNECTION_FORCED - the token was revoked or expired",
                )
                .await;
                Flow::End
            }
            Err(_) => Flow::Continue,
        }
    }

    async fn on_frame(&mut self, frame: Frame) -> Flow {
        match frame.kind {
            FRAME_HEARTBEAT => Flow::Continue,
            FRAME_METHOD => {
                let failing = ids(&frame.payload);
                let method = match Method::decode(&frame.payload) {
                    Ok(m) => m,
                    Err(e) => {
                        return self
                            .fail_connection(
                                AmqpError::connection(
                                    code::SYNTAX_ERROR,
                                    &format!("SYNTAX_ERROR - {e}"),
                                ),
                                failing,
                            )
                            .await;
                    }
                };
                if frame.channel == 0 {
                    return self.on_connection_method(method, failing).await;
                }
                self.on_channel_method(frame.channel, method, failing).await
            }
            FRAME_HEADER | FRAME_BODY => self.on_content(frame).await,
            _ => Flow::Continue,
        }
    }

    async fn on_connection_method(&mut self, method: Method, failing: (u16, u16)) -> Flow {
        match method {
            Method::ConnectionClose { .. } => {
                if let Flow::End = self.drain_publishing().await {
                    return Flow::End;
                }
                // As RabbitMQ: what the connection owned (its server-named queues, its unacknowledged messages) is
                // gone before `close-ok`, so a client that reconnects at once does not find it. `serve`'s caller runs
                // the cleanup again, which then finds nothing.
                self.cleanup().await;
                send_method(&mut self.out, 0, out::close_ok(10)).await;
                Flow::End
            }
            Method::ConnectionCloseOk => Flow::End,
            Method::ConnectionBlocked | Method::ConnectionUnblocked => Flow::Continue,
            _ => {
                self.fail_connection(
                    AmqpError::connection(
                        code::COMMAND_INVALID,
                        "COMMAND_INVALID - unexpected method on channel 0",
                    ),
                    failing,
                )
                .await
            }
        }
    }

    async fn on_channel_method(&mut self, ch: u16, method: Method, failing: (u16, u16)) -> Flow {
        // A method sees the effect of every publication before it (a `basic.get` finds the message just published);
        // only the next publication and the settling of deliveries, which do not depend on them, go on at once.
        let independent = matches!(
            method,
            Method::BasicPublish { .. }
                | Method::BasicAck { .. }
                | Method::BasicNack { .. }
                | Method::BasicReject { .. }
        );
        if !independent && let Flow::End = self.drain_publishing().await {
            return Flow::End;
        }
        if let Method::ChannelOpen = method {
            if self.channels.contains_key(&ch) || ch > CHANNEL_MAX {
                return self
                    .fail_connection(
                        AmqpError::connection(
                            code::CHANNEL_ERROR,
                            "CHANNEL_ERROR - channel already open",
                        ),
                        failing,
                    )
                    .await;
            }
            self.channels.insert(ch, Channel::default());
            send_method(&mut self.out, ch, out::channel_open_ok()).await;
            return Flow::Continue;
        }
        let Some(channel) = self.channels.get(&ch) else {
            return self
                .fail_connection(
                    AmqpError::connection(
                        code::CHANNEL_ERROR,
                        &format!("CHANNEL_ERROR - channel {ch} is not open"),
                    ),
                    failing,
                )
                .await;
        };
        if channel.closing {
            if matches!(method, Method::ChannelCloseOk | Method::ChannelClose { .. }) {
                self.channels.remove(&ch);
            }
            return Flow::Continue;
        }
        match self.on_method(ch, method).await {
            Ok(()) => Flow::Continue,
            Err(e) if e.connection => self.fail_connection(e, failing).await,
            Err(e) => {
                self.fail_channel(ch, e, failing).await;
                Flow::Continue
            }
        }
    }

    /// Closes a channel from the server: what it had in flight goes back to the queues, its consumers end.
    async fn fail_channel(&mut self, ch: u16, e: AmqpError, failing: (u16, u16)) {
        self.release_channel(ch).await;
        if let Some(channel) = self.channels.get_mut(&ch) {
            channel.closing = true;
            channel.pending = None;
        }
        send_method(&mut self.out, ch, out::close(20, e.code, &e.text, failing)).await;
    }

    fn drop_consumer(&mut self, ch: u16, tag: &str) {
        let Some(consumer) = self
            .channels
            .get_mut(&ch)
            .and_then(|c| c.consumers.remove(tag))
        else {
            return;
        };
        for sub in &consumer.subs {
            self.session.cancel(*sub);
            self.subs.remove(sub);
            self.stream_credit.remove(sub);
        }
        if let Some(topic) = consumer.topics.first() {
            self.amqp.count_consumer(topic, -1);
        }
        // The reply consumer is gone: the channel may set another one (its queue goes when the connection closes).
        if let Some(c) = self.channels.get_mut(&ch)
            && c.reply_queue.as_deref() == Some(consumer.queue.as_str())
        {
            c.reply_queue = None;
        }
        // A stream consumer's reader stops here.
        drop(consumer.stream);
    }

    /// Cancels the consumers of the channel and gives back what it had in flight.
    async fn release_channel(&mut self, ch: u16) {
        let tags: Vec<String> = self
            .channels
            .get(&ch)
            .map(|c| c.consumers.keys().cloned().collect())
            .unwrap_or_default();
        for tag in tags {
            self.drop_consumer(ch, &tag);
        }
        let items: Vec<InFlight> = self
            .channels
            .get_mut(&ch)
            .map(|c| {
                let items = c.unsettled().cloned().collect();
                c.deliveries.take_all();
                c.transaction = None;
                items
            })
            .unwrap_or_default();
        let _ = settle(
            &self.amqp.backend,
            &self.caller,
            items.iter().filter(|d| !from_stream(d)),
            Settle::Release,
        )
        .await;
    }

    async fn cleanup(&mut self) {
        // The publications the client already sent are finished; their answers have nowhere to go.
        self.flush_batch();
        while self.publishing.next().await.is_some() {}
        self.flush_auto_acks();
        self.flush_acks();
        self.session.close();
        let ids: Vec<u16> = self.channels.keys().copied().collect();
        for ch in ids {
            self.release_channel(ch).await;
        }
        // Deliveries already on their way from the session go back too.
        while let Ok(outcome) = self.outcomes.try_recv() {
            let items: Vec<InFlight> = outcome
                .deliveries
                .into_iter()
                .map(|d| InFlight {
                    topic: d.topic,
                    id: d.message.id,
                    receipt: d.message.receipt_token,
                    since: Instant::now(),
                    subscription: None,
                })
                .collect();
            let _ = settle(
                &self.amqp.backend,
                &self.caller,
                items.iter(),
                Settle::Release,
            )
            .await;
        }
        for name in std::mem::take(&mut self.owned) {
            let _ = self.api().delete_queue(&name).await;
        }
    }

    fn queue_name(&self, ch: u16, name: &str) -> String {
        if name.is_empty() {
            self.channels
                .get(&ch)
                .and_then(|c| c.last_queue.clone())
                .unwrap_or_default()
        } else {
            name.to_owned()
        }
    }

    /// The topics a consumer of the queue reads: the queue's, and the dead-letter of the source it is the alias of.
    fn topics_of(&self, info: &QueueInfo) -> Vec<String> {
        let mut topics = vec![info.topic.clone()];
        if let Some(source) = info.dead_letter_source() {
            topics.push(self.names.dead_letter_of(source));
        }
        topics
    }

    async fn on_method(&mut self, ch: u16, method: Method) -> Result<(), AmqpError> {
        match method {
            Method::ChannelClose { .. } => {
                self.release_channel(ch).await;
                self.channels.remove(&ch);
                send_method(&mut self.out, ch, out::close_ok(20)).await;
            }
            Method::ChannelCloseOk => {
                self.channels.remove(&ch);
            }
            Method::ChannelFlow { active } => {
                let subs: Vec<(u64, usize)> = self.channel_subs(ch);
                for (sub, credit) in subs {
                    self.session
                        .set_credit(sub, if active { credit } else { 0 });
                }
                send_method(&mut self.out, ch, out::channel_flow_ok(active)).await;
            }
            Method::ChannelFlowOk => {}
            Method::ConfirmSelect { no_wait } => {
                if self.is_transactional(ch) {
                    return Err(AmqpError::channel(
                        code::PRECONDITION_FAILED,
                        "PRECONDITION_FAILED - cannot switch from tx to confirm mode",
                    ));
                }
                if let Some(c) = self.channels.get_mut(&ch) {
                    c.confirm = true;
                }
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(85, 11)).await;
                }
            }
            Method::BasicQos { prefetch_count, .. } => {
                if let Some(c) = self.channels.get_mut(&ch) {
                    c.prefetch = prefetch_count;
                }
                send_method(&mut self.out, ch, Writer::method(60, 11)).await;
            }
            Method::ExchangeDeclare {
                exchange,
                kind,
                passive,
                durable,
                no_wait,
                arguments,
                ..
            } => {
                if passive {
                    if !exchange.is_empty() {
                        self.api().exchange(&exchange).await?;
                    }
                } else {
                    self.api()
                        .declare_exchange(&exchange, &kind, durable, &arguments)
                        .await?;
                }
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(40, 11)).await;
                }
            }
            Method::ExchangeDelete {
                exchange, no_wait, ..
            } => {
                self.exchanges.remove(&exchange);
                self.api().delete_exchange(&exchange).await?;
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(40, 21)).await;
                }
            }
            Method::ExchangeBind {
                destination,
                source,
                routing_key,
                no_wait,
                arguments,
            } => {
                self.api()
                    .bind(
                        true,
                        &source,
                        Destination::Exchange(&destination),
                        &routing_key,
                        &arguments,
                    )
                    .await?;
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(40, 31)).await;
                }
            }
            Method::ExchangeUnbind {
                destination,
                source,
                routing_key,
                no_wait,
                arguments,
            } => {
                self.api()
                    .bind(
                        false,
                        &source,
                        Destination::Exchange(&destination),
                        &routing_key,
                        &arguments,
                    )
                    .await?;
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(40, 51)).await;
                }
            }
            Method::QueueDeclare {
                queue,
                passive,
                durable,
                exclusive,
                auto_delete,
                no_wait,
                arguments,
            } => {
                self.declare_queue(
                    ch,
                    queue,
                    passive,
                    durable,
                    exclusive,
                    auto_delete,
                    no_wait,
                    &arguments,
                )
                .await?;
            }
            Method::QueueBind {
                queue,
                exchange,
                routing_key,
                no_wait,
                arguments,
            } => {
                let queue = self.queue_name(ch, &queue);
                self.api()
                    .bind(
                        true,
                        &exchange,
                        Destination::Queue(&queue),
                        &routing_key,
                        &arguments,
                    )
                    .await?;
                if !no_wait {
                    send_method(&mut self.out, ch, Writer::method(50, 21)).await;
                }
            }
            Method::QueueUnbind {
                queue,
                exchange,
                routing_key,
                arguments,
            } => {
                let queue = self.queue_name(ch, &queue);
                self.api()
                    .bind(
                        false,
                        &exchange,
                        Destination::Queue(&queue),
                        &routing_key,
                        &arguments,
                    )
                    .await?;
                send_method(&mut self.out, ch, Writer::method(50, 51)).await;
            }
            Method::QueuePurge { queue, no_wait } => {
                let queue = self.queue_name(ch, &queue);
                let count = self.api().purge_queue(&queue).await?;
                if !no_wait {
                    send_method(&mut self.out, ch, out::count_ok(50, 31, count)).await;
                }
            }
            Method::QueueDelete { queue, no_wait, .. } => {
                let queue = self.queue_name(ch, &queue);
                let count = self.api().delete_queue(&queue).await?;
                self.owned.retain(|q| *q != queue);
                if !no_wait {
                    send_method(&mut self.out, ch, out::count_ok(50, 41, count)).await;
                }
            }
            Method::BasicPublish {
                exchange,
                routing_key,
                mandatory,
                ..
            } => {
                if let Some(c) = self.channels.get_mut(&ch) {
                    c.pending = Some(Pending {
                        exchange,
                        routing_key,
                        mandatory,
                        header: None,
                        body: Vec::new(),
                    });
                }
            }
            Method::BasicGet { queue, no_ack } => self.get(ch, &queue, no_ack).await?,
            Method::BasicConsume {
                queue,
                consumer_tag,
                no_ack,
                no_wait,
                arguments,
                ..
            } => {
                self.consume(ch, &queue, consumer_tag, no_ack, no_wait, &arguments)
                    .await?;
            }
            Method::BasicCancel {
                consumer_tag,
                no_wait,
            } => {
                self.drop_consumer(ch, &consumer_tag);
                if !no_wait {
                    send_method(&mut self.out, ch, out::basic_cancel_ok(&consumer_tag)).await;
                }
            }
            Method::TxSelect => self.tx_select(ch).await?,
            Method::TxCommit => self.tx_commit(ch).await?,
            Method::TxRollback => self.tx_rollback(ch).await?,
            Method::BasicAck {
                delivery_tag,
                multiple,
            } if self.is_transactional(ch) => {
                self.tx_settle(ch, delivery_tag, multiple, None).await?;
            }
            Method::BasicReject {
                delivery_tag,
                requeue,
            } if self.is_transactional(ch) => {
                self.tx_settle(ch, delivery_tag, false, Some(requeue))
                    .await?;
            }
            Method::BasicNack {
                delivery_tag,
                multiple,
                requeue,
            } if self.is_transactional(ch) => {
                self.tx_settle(ch, delivery_tag, multiple, Some(requeue))
                    .await?;
            }
            Method::BasicAck {
                delivery_tag,
                multiple,
            } => {
                let items = self.take_deliveries(ch, delivery_tag, multiple)?;
                self.acks.extend(items);
            }
            Method::BasicReject {
                delivery_tag,
                requeue,
            } => {
                let items = self.take_deliveries(ch, delivery_tag, false)?;
                self.reject(items, requeue).await;
            }
            Method::BasicNack {
                delivery_tag,
                multiple,
                requeue,
            } => {
                let items = self.take_deliveries(ch, delivery_tag, multiple)?;
                self.reject(items, requeue).await;
            }
            Method::BasicRecover { reply, .. } => {
                let items = self
                    .channels
                    .get_mut(&ch)
                    .map(|c| c.deliveries.take_all())
                    .unwrap_or_default();
                self.settle_items(&items, Settle::Release).await;
                if reply {
                    send_method(&mut self.out, ch, Writer::method(60, 111)).await;
                }
            }
            Method::Other { class, method } => {
                return Err(AmqpError::connection(
                    code::NOT_IMPLEMENTED,
                    &format!("NOT_IMPLEMENTED - method {class}.{method} is not supported (doc 39)"),
                ));
            }
            _ => {
                return Err(AmqpError::connection(
                    code::COMMAND_INVALID,
                    "COMMAND_INVALID - unexpected method",
                ));
            }
        }
        Ok(())
    }

    /// The subscriptions of a channel's consumers with the credit each would have now.
    fn channel_subs(&self, ch: u16) -> Vec<(u64, usize)> {
        let Some(c) = self.channels.get(&ch) else {
            return Vec::new();
        };
        let window = self.window(c.prefetch);
        c.consumers
            .values()
            .flat_map(|consumer| consumer.subs.iter())
            .map(|sub| {
                let used = c
                    .deliveries
                    .iter()
                    .filter(|d| d.subscription == Some(*sub))
                    .count();
                (*sub, window.saturating_sub(used))
            })
            .collect()
    }

    fn window(&self, prefetch: u16) -> usize {
        if prefetch == 0 {
            usize::from(self.amqp.settings.prefetch_max)
        } else {
            usize::from(prefetch)
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn declare_queue(
        &mut self,
        ch: u16,
        queue: String,
        passive: bool,
        durable: bool,
        exclusive: bool,
        auto_delete: bool,
        no_wait: bool,
        arguments: &Table,
    ) -> Result<(), AmqpError> {
        // The pseudo-queue of direct reply-to always exists (D357).
        if passive && queue == REPLY_TO {
            if !no_wait {
                send_method(&mut self.out, ch, out::queue_declare_ok(REPLY_TO, 0, 0)).await;
            }
            return Ok(());
        }
        let (name, info) = if passive {
            let name = self.queue_name(ch, &queue);
            let info = self.api().queue(&name).await?;
            (name, info)
        } else {
            let server_named = queue.is_empty();
            if exclusive && !server_named {
                return Err(AmqpError::channel(
                    code::PRECONDITION_FAILED,
                    "PRECONDITION_FAILED - exclusive: a named exclusive queue is not supported; declare it with an empty name (doc 39)",
                ));
            }
            let name = if server_named {
                super::naming::server_named()
            } else {
                queue
            };
            let spec = queue_spec(durable, auto_delete || server_named, arguments)?;
            let info = self.api().declare_queue(&name, &spec).await?;
            if server_named {
                self.owned.push(name.clone());
            }
            (name, info)
        };
        if let Some(c) = self.channels.get_mut(&ch) {
            c.last_queue = Some(name.clone());
        }
        if !no_wait {
            let ready = if info.stream {
                0
            } else {
                let topics = self.topics_of(&info);
                self.api().ready(&topics).await
            };
            let consumers = self.amqp.consumers_of(&info.topic);
            send_method(
                &mut self.out,
                ch,
                out::queue_declare_ok(&name, ready, consumers),
            )
            .await;
        }
        Ok(())
    }

    async fn consume(
        &mut self,
        ch: u16,
        queue: &str,
        tag: String,
        no_ack: bool,
        no_wait: bool,
        arguments: &Table,
    ) -> Result<(), AmqpError> {
        let name = if queue == REPLY_TO {
            self.reply_queue(ch, no_ack).await?
        } else {
            self.queue_name(ch, queue)
        };
        let info = self.api().queue(&name).await?;
        if !self.identity.may_consume(&info.topic) {
            return Err(AmqpError::channel(
                code::ACCESS_REFUSED,
                &format!("ACCESS_REFUSED - the token may not consume from queue '{name}'"),
            ));
        }
        let tag = if tag.is_empty() {
            format!("amq.ctag-{}", uuid::Uuid::now_v7().simple())
        } else {
            tag
        };
        if self
            .channels
            .get(&ch)
            .is_some_and(|c| c.consumers.contains_key(&tag))
        {
            return Err(AmqpError::connection(
                code::NOT_ALLOWED,
                &format!("NOT_ALLOWED - attempt to reuse consumer tag '{tag}'"),
            ));
        }
        let prefetch = self.channels.get(&ch).map_or(0, |c| c.prefetch);
        if info.stream {
            return self
                .consume_stream(ch, name, info, tag, (no_ack, no_wait), prefetch, arguments)
                .await;
        }
        let credit = if no_ack {
            self.window(0)
        } else {
            self.window(prefetch)
        };
        let topics = self.topics_of(&info);
        let vis = self.visibility_secs();
        let subs: Vec<u64> = topics
            .iter()
            .map(|t| self.session.subscribe(t, vis, credit))
            .collect();
        for sub in &subs {
            self.subs.insert(*sub, (ch, tag.clone()));
        }
        self.amqp.count_consumer(&info.topic, 1);
        if let Some(c) = self.channels.get_mut(&ch) {
            c.consumers.insert(
                tag.clone(),
                Consumer {
                    queue: name,
                    subs,
                    topics,
                    no_ack,
                    stream: None,
                },
            );
        }
        if !no_wait {
            send_method(&mut self.out, ch, out::basic_consume_ok(&tag)).await;
        }
        Ok(())
    }

    /// Direct reply-to (D357): the consumer of `amq.rabbitmq.reply-to` reads a server-named volatile queue of the
    /// connection, created here and deleted when the connection closes, as RabbitMQ requires with automatic
    /// acknowledgement and one per channel.
    async fn reply_queue(&mut self, ch: u16, no_ack: bool) -> Result<String, AmqpError> {
        if !no_ack {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                "PRECONDITION_FAILED - reply consumer cannot acknowledge",
            ));
        }
        if self
            .channels
            .get(&ch)
            .is_some_and(|c| c.reply_queue.is_some())
        {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                "PRECONDITION_FAILED - reply consumer already set",
            ));
        }
        let name = super::naming::server_named();
        let spec = queue_spec(false, true, &Table::default())?;
        self.api().declare_queue(&name, &spec).await?;
        self.owned.push(name.clone());
        if let Some(c) = self.channels.get_mut(&ch) {
            c.reply_queue = Some(name.clone());
        }
        Ok(name)
    }

    /// `basic.consume` on a stream queue (STR-10): manual acknowledgement and a prefetch are required, as in RabbitMQ;
    /// the reader starts at `x-stream-offset`.
    #[allow(clippy::too_many_arguments)]
    async fn consume_stream(
        &mut self,
        ch: u16,
        name: String,
        info: QueueInfo,
        tag: String,
        (no_ack, no_wait): (bool, bool),
        prefetch: u16,
        arguments: &Table,
    ) -> Result<(), AmqpError> {
        if no_ack {
            return Err(AmqpError::connection(
                code::NOT_IMPLEMENTED,
                &format!(
                    "NOT_IMPLEMENTED - automatic acknowledgement not supported by stream queues queue '{name}' in vhost '/'"
                ),
            ));
        }
        if prefetch == 0 {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - consumer prefetch count is not set for stream queue '{name}' in vhost '/'"
                ),
            ));
        }
        if info.partitions != 1 {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - '{name}' is a stream of {} partitions: read it with Kafka or the client API (doc 39)",
                    info.partitions
                ),
            ));
        }
        let start = stream_start(arguments, self.amqp.source.now_millis())?;
        self.next_stream_sub += 1;
        let sub = self.next_stream_sub;
        let credit = Arc::new(Semaphore::new(usize::from(prefetch)));
        let task = tokio::spawn(read_stream(
            self.amqp.clone(),
            self.caller.clone(),
            info.topic.clone(),
            start,
            credit.clone(),
            sub,
            self.stream_tx.clone(),
        ));
        self.subs.insert(sub, (ch, tag.clone()));
        self.stream_credit.insert(sub, credit.clone());
        self.amqp.count_consumer(&info.topic, 1);
        if let Some(c) = self.channels.get_mut(&ch) {
            c.consumers.insert(
                tag.clone(),
                Consumer {
                    queue: name,
                    subs: vec![sub],
                    topics: vec![info.topic],
                    no_ack: false,
                    stream: Some(StreamReader { task }),
                },
            );
        }
        if !no_wait {
            send_method(&mut self.out, ch, out::basic_consume_ok(&tag)).await;
        }
        Ok(())
    }

    /// Records from a stream consumer's reader: each one a `basic.deliver` with its `x-stream-offset`. A stream that
    /// is gone cancels the consumer.
    async fn on_stream_records(&mut self, batch: StreamRecords) {
        let Some((ch, tag)) = self.subs.get(&batch.sub).cloned() else {
            return;
        };
        let Some(records) = batch.records else {
            self.drop_consumer(ch, &tag);
            send_method(&mut self.out, ch, out::basic_cancel(&tag)).await;
            return;
        };
        let Some(queue) = self
            .channels
            .get(&ch)
            .filter(|c| !c.closing)
            .and_then(|c| c.consumers.get(&tag))
            .map(|c| c.queue.clone())
        else {
            return;
        };
        for record in records {
            let incoming = Incoming::from_stream(&batch.topic, record);
            if !self
                .deliver(ch, Some((&tag, Some(batch.sub))), &queue, incoming, false)
                .await
            {
                self.give_credit(batch.sub, 1);
            }
        }
    }

    /// Gives a consumer one delivery of credit back: to its stream reader, or to the stream session.
    fn give_credit(&self, sub: u64, count: usize) {
        match self.stream_credit.get(&sub) {
            Some(credit) => credit.add_permits(count),
            None => self.session.add_credit(sub, count),
        }
    }

    async fn get(&mut self, ch: u16, queue: &str, no_ack: bool) -> Result<(), AmqpError> {
        let name = self.queue_name(ch, queue);
        let info = self.api().queue(&name).await?;
        if info.stream {
            return Err(AmqpError::connection(
                code::NOT_IMPLEMENTED,
                &format!(
                    "NOT_IMPLEMENTED - basic.get not supported by stream queues queue '{name}' in vhost '/'"
                ),
            ));
        }
        let vis = self.visibility_secs();
        for topic in self.topics_of(&info) {
            let Some(wire) = self.api().get_one(&topic, vis).await? else {
                continue;
            };
            let incoming = Incoming::from_wire(&topic, wire);
            let delivered = self.deliver(ch, None, &name, incoming, no_ack).await;
            self.flush_auto_acks();
            if delivered {
                return Ok(());
            }
        }
        send_method(&mut self.out, ch, out::basic_get_empty()).await;
        Ok(())
    }

    /// The AMQP name of a topic, for the `x-death` of what its dead-letter delivers.
    async fn original_name(&mut self, topic: &str) -> String {
        if let Some(name) = self.original_names.get(topic) {
            return name.clone();
        }
        let name = match self.api().topic(topic).await {
            Ok(Some(value)) => value
                .pointer("/tags/amqp.name")
                .and_then(serde_json::Value::as_str)
                .and_then(super::naming::name_from_tag)
                .unwrap_or(topic)
                .to_owned(),
            _ => topic.to_owned(),
        };
        self.original_names.insert(topic.to_owned(), name.clone());
        name
    }

    /// Hands one message to the client: `basic.deliver` for a consumer (`tag`), `basic.get-ok` otherwise. Returns `false`
    /// when the message had expired (RMQ-19) and was settled instead of delivered.
    async fn deliver(
        &mut self,
        ch: u16,
        consumer: Option<(&str, Option<u64>)>,
        queue: &str,
        incoming: Incoming,
        no_ack: bool,
    ) -> bool {
        let mut msg = message::from_taba(&incoming.stored);
        let flight = InFlight {
            topic: incoming.topic.clone(),
            id: incoming.id.clone(),
            receipt: incoming.receipt.clone(),
            since: Instant::now(),
            subscription: consumer.and_then(|c| c.1),
        };
        let now = self.amqp.source.now_millis();
        if let Some(offset) = incoming.stream_offset {
            msg.properties
                .headers
                .get_or_insert_with(Table::new)
                .insert(
                    "x-stream-offset".into(),
                    Field::I64(i64::try_from(offset).unwrap_or(i64::MAX)),
                );
        } else if message::expired(&msg.properties, incoming.published_ms, now) {
            // The caller gives the credit back: it was not delivered.
            self.auto_acks.push(InFlight {
                subscription: None,
                ..flight
            });
            return false;
        }
        if let Some(reason) = &incoming.dead_letter_reason
            && let Some(source_topic) = incoming.topic.strip_suffix(&self.names.dead_letter_suffix)
        {
            let source = self.original_name(source_topic).await;
            let at = incoming.dead_lettered_ms.unwrap_or(now) / 1000;
            msg.properties
                .headers
                .get_or_insert_with(Table::new)
                .insert(
                    "x-death".into(),
                    message::x_death(reason, &source, at, &source),
                );
        }
        let exchange = msg.exchange.clone().unwrap_or_default();
        let routing_key = msg.routing_key.clone().unwrap_or_else(|| {
            // A direct reply arrives with the name it was sent to, as in RabbitMQ (D357).
            let reply = self
                .channels
                .get(&ch)
                .and_then(|c| c.reply_queue.as_deref())
                == Some(queue);
            if reply {
                format!("{REPLY_TO_PREFIX}{queue}")
            } else {
                queue.to_owned()
            }
        });
        let redelivered = incoming.delivery_count > 1;
        let Some(channel) = self.channels.get_mut(&ch) else {
            return false;
        };
        let number = if no_ack {
            channel.deliveries.next_number()
        } else {
            channel.deliveries.add(flight.clone())
        };
        let method = match consumer {
            Some((tag, _)) => out::basic_deliver(tag, number, redelivered, &exchange, &routing_key),
            None => out::basic_get_ok(number, redelivered, &exchange, &routing_key, 0),
        };
        send_content(
            &mut self.out,
            ch,
            self.frame_max,
            method,
            msg.properties,
            &msg.body,
        )
        .await;
        if no_ack {
            // The caller gives the credit back at once: nothing is waited for.
            self.auto_acks.push(InFlight {
                subscription: None,
                ..flight
            });
        }
        true
    }

    /// Settles the `basic.ack`s that arrived together in one batch call of its own task; the credit of each consumer
    /// comes back when it is done, so a consumer never has more than its prefetch unsettled.
    fn flush_acks(&mut self) {
        if self.acks.is_empty() {
            return;
        }
        let (streamed, items): (Vec<InFlight>, Vec<InFlight>) = std::mem::take(&mut self.acks)
            .into_iter()
            .partition(from_stream);
        for item in &streamed {
            if let Some(sub) = item.subscription {
                self.give_credit(sub, 1);
            }
        }
        if items.is_empty() {
            return;
        }
        let amqp = self.amqp.clone();
        let caller = self.caller.clone();
        let session = self.session.clone();
        self.settling.retain(|t| !t.is_finished());
        self.settling.push(tokio::spawn(async move {
            let _ = settle(&amqp.backend, &caller, items.iter(), Settle::Ack).await;
            for item in &items {
                if let Some(sub) = item.subscription {
                    session.add_credit(sub, 1);
                }
            }
        }));
    }

    /// Acknowledges what was delivered with nothing to wait for, in one batch call of its own task: the connection
    /// goes on delivering meanwhile.
    fn flush_auto_acks(&mut self) {
        if self.auto_acks.is_empty() {
            return;
        }
        let items: Vec<InFlight> = std::mem::take(&mut self.auto_acks)
            .into_iter()
            .filter(|d| !from_stream(d))
            .collect();
        if items.is_empty() {
            return;
        }
        let amqp = self.amqp.clone();
        let caller = self.caller.clone();
        self.settling.retain(|t| !t.is_finished());
        self.settling.push(tokio::spawn(async move {
            let _ = settle(&amqp.backend, &caller, items.iter(), Settle::Ack).await;
        }));
    }

    async fn on_outcome(&mut self, outcome: Outcome) {
        for (sub, _) in outcome.ended {
            if let Some((ch, tag)) = self.subs.get(&sub).cloned() {
                self.drop_consumer(ch, &tag);
                send_method(&mut self.out, ch, out::basic_cancel(&tag)).await;
            }
        }
        for delivery in outcome.deliveries {
            let target = self.subs.get(&delivery.subscription).cloned();
            let consumer = target.as_ref().and_then(|(ch, tag)| {
                self.channels
                    .get(ch)
                    .filter(|c| !c.closing)
                    .and_then(|c| c.consumers.get(tag))
                    .map(|c| (c.queue.clone(), c.no_ack))
            });
            let incoming = Incoming::from_delivered(&delivery.topic, delivery.message);
            let (Some((ch, tag)), Some((queue, no_ack))) = (target, consumer) else {
                // The consumer is gone: the message goes back to its queue.
                let item = InFlight {
                    topic: incoming.topic,
                    id: incoming.id,
                    receipt: incoming.receipt,
                    since: Instant::now(),
                    subscription: None,
                };
                self.settle_items(&[item], Settle::Release).await;
                continue;
            };
            let sub = delivery.subscription;
            let delivered = self
                .deliver(ch, Some((&tag, Some(sub))), &queue, incoming, no_ack)
                .await;
            if no_ack || !delivered {
                self.session.add_credit(sub, 1);
            }
        }
        self.flush_auto_acks();
    }

    fn take_deliveries(
        &mut self,
        ch: u16,
        tag: u64,
        multiple: bool,
    ) -> Result<Vec<InFlight>, AmqpError> {
        let taken = self.take_numbered(ch, tag, multiple)?;
        Ok(taken.into_iter().map(|(_, item)| item).collect())
    }

    /// The deliveries an acknowledgement is about, with their tags.
    fn take_numbered(
        &mut self,
        ch: u16,
        tag: u64,
        multiple: bool,
    ) -> Result<Vec<(u64, InFlight)>, AmqpError> {
        let channel = self
            .channels
            .get_mut(&ch)
            .ok_or_else(|| AmqpError::channel(code::CHANNEL_ERROR, "CHANNEL_ERROR"))?;
        if multiple {
            let last = if tag == 0 { u64::MAX } else { tag };
            return Ok(channel.deliveries.take_numbered(last));
        }
        channel
            .deliveries
            .take(tag)
            .map(|d| vec![(tag, d)])
            .ok_or_else(|| {
                AmqpError::channel(
                    code::PRECONDITION_FAILED,
                    &format!("PRECONDITION_FAILED - unknown delivery tag {tag}"),
                )
            })
    }

    /// Settles deliveries and gives their consumers the credit back.
    async fn settle_items(&mut self, items: &[InFlight], how: Settle) {
        if items.is_empty() {
            return;
        }
        let _ = settle(
            &self.amqp.backend,
            &self.caller,
            items.iter().filter(|d| !from_stream(d)),
            how,
        )
        .await;
        for item in items {
            if let Some(sub) = item.subscription {
                self.give_credit(sub, 1);
            }
        }
    }

    /// `nack`/`reject`: back to the queue with `requeue`; without it, to the dead-letter of an alias queue, or dropped.
    async fn reject(&mut self, items: Vec<InFlight>, requeue: bool) {
        let (streamed, items): (Vec<InFlight>, Vec<InFlight>) =
            items.into_iter().partition(from_stream);
        self.settle_items(&streamed, Settle::Ack).await;
        if requeue {
            self.settle_items(&items, Settle::Release).await;
            return;
        }
        let mut dead = Vec::new();
        let mut dropped = Vec::new();
        for item in items {
            if self.alias_of(&item.topic).await {
                dead.push(item);
            } else {
                dropped.push(item);
            }
        }
        self.settle_items(&dead, Settle::DeadLetter("rejected"))
            .await;
        self.settle_items(&dropped, Settle::Ack).await;
    }

    async fn alias_of(&mut self, topic: &str) -> bool {
        if let Some(known) = self.has_alias.get(topic) {
            return *known;
        }
        let alias = matches!(self.api().topic(topic).await, Ok(Some(v)) if v.pointer("/tags/amqp.dlq").is_some());
        self.has_alias.insert(topic.to_owned(), alias);
        alias
    }

    async fn on_content(&mut self, frame: Frame) -> Flow {
        let ch = frame.channel;
        let Some(channel) = self.channels.get_mut(&ch) else {
            return self
                .fail_connection(
                    AmqpError::connection(
                        code::CHANNEL_ERROR,
                        "CHANNEL_ERROR - content on a channel that is not open",
                    ),
                    (60, 40),
                )
                .await;
        };
        if channel.closing {
            return Flow::Continue;
        }
        let Some(pending) = channel.pending.as_mut() else {
            return self
                .fail_connection(
                    AmqpError::connection(
                        code::UNEXPECTED_FRAME,
                        "UNEXPECTED_FRAME - content without basic.publish",
                    ),
                    (60, 40),
                )
                .await;
        };
        if frame.kind == FRAME_HEADER {
            match ContentHeader::decode(&frame.payload) {
                Ok(h) if pending.header.is_none() => pending.header = Some(h),
                _ => {
                    return self
                        .fail_connection(
                            AmqpError::connection(
                                code::FRAME_ERROR,
                                "FRAME_ERROR - bad content header",
                            ),
                            (60, 40),
                        )
                        .await;
                }
            }
        } else {
            if pending.header.is_none() {
                return self
                    .fail_connection(
                        AmqpError::connection(
                            code::UNEXPECTED_FRAME,
                            "UNEXPECTED_FRAME - body before header",
                        ),
                        (60, 40),
                    )
                    .await;
            }
            pending.body.extend_from_slice(&frame.payload);
        }
        let size = pending.header.as_ref().map_or(u64::MAX, |h| h.body_size);
        if (pending.body.len() as u64) < size {
            return Flow::Continue;
        }
        let Some(pending) = channel.pending.take() else {
            return Flow::Continue;
        };
        match self.publish(ch, pending).await {
            Ok(()) => Flow::Continue,
            Err(e) if e.connection => self.fail_connection(e, (60, 40)).await,
            Err(e) => {
                self.fail_channel(ch, e, (60, 40)).await;
                Flow::Continue
            }
        }
    }

    /// Queues one publication: the exchange is looked up once per connection, then the publication waits in the
    /// batch of its target, which `serve` sends when nothing more has arrived (D265).
    async fn publish(&mut self, ch: u16, pending: Pending) -> Result<(), AmqpError> {
        let Pending {
            exchange,
            routing_key,
            mandatory,
            header,
            body,
        } = pending;
        let mut properties = header.map(|h| h.properties).unwrap_or_default();
        // A request that asks for a direct reply carries the name of this channel's reply queue (D357).
        if properties.reply_to.as_deref() == Some(REPLY_TO) {
            let Some(queue) = self.channels.get(&ch).and_then(|c| c.reply_queue.clone()) else {
                return Err(AmqpError::channel(
                    code::PRECONDITION_FAILED,
                    "PRECONDITION_FAILED - fast reply consumer does not exist",
                ));
            };
            properties.reply_to = Some(format!("{REPLY_TO_PREFIX}{queue}"));
        }
        let (topic, delayed) = if exchange.is_empty() {
            // A reply goes to the queue its name carries, from any node; one whose requester left has no route.
            let queue = routing_key
                .strip_prefix(REPLY_TO_PREFIX)
                .unwrap_or(&routing_key);
            (self.names.queue(queue), false)
        } else if let Some(known) = self.exchanges.get(&exchange) {
            known.clone()
        } else {
            // A missing exchange closes the channel: what was published before is answered first.
            if let Flow::End = self.drain_publishing().await {
                return Ok(());
            }
            let found = self.api().exchange(&exchange).await?;
            let known = (found.topic, found.delayed);
            self.exchanges.insert(exchange.clone(), known.clone());
            known
        };
        let keep = if mandatory { body.clone() } else { Vec::new() };
        let stored = message::to_taba(&properties, body, &exchange, &routing_key);
        let queued = Queued {
            ch,
            seq: None,
            mandatory,
            out: Outgoing {
                delay_secs: if delayed {
                    super::resources::delay_secs(properties.headers.as_ref())
                } else {
                    0
                },
                routing_key,
                headers: properties.headers.clone(),
                stored,
            },
            properties,
            body: keep,
        };
        if self.is_transactional(ch) {
            return self.tx_publish(ch, exchange, topic, queued);
        }
        if !self.batch.items.is_empty()
            && (self.batch.exchange != exchange || self.batch.topic != topic)
        {
            self.flush_batch();
        }
        let seq = match self.channels.get_mut(&ch) {
            Some(c) if c.confirm => {
                c.publish_seq += 1;
                Some(c.publish_seq)
            }
            _ => None,
        };
        self.batch.bytes += queued.out.stored.body.len();
        if self.batch.items.is_empty() {
            self.batch.exchange = exchange;
            self.batch.topic = topic;
        }
        self.batch.items.push(Queued { seq, ..queued });
        if self.batch.items.len() >= BATCH_MAX || self.batch.bytes >= BATCH_BYTES {
            self.flush_batch();
        }
        Ok(())
    }

    /// Sends the batch being filled as one call of the client API.
    fn flush_batch(&mut self) {
        if self.batch.items.is_empty() {
            return;
        }
        let Batch {
            exchange,
            topic,
            items,
            ..
        } = std::mem::take(&mut self.batch);
        let count = items.len();
        self.in_flight += count;
        let amqp = self.amqp.clone();
        let caller = self.caller.clone();
        let names = self.names.clone();
        // The client API runs in this process: in its own task the call uses the other cores, instead of the one of
        // this connection (D265).
        let call = tokio::spawn(async move {
            let api = Api {
                backend: &amqp.backend,
                caller: &caller,
                names: &names,
            };
            let outgoing: Vec<&Outgoing> = items.iter().map(|q| &q.out).collect();
            let results = api.publish_batch(&exchange, &topic, &outgoing).await;
            items
                .into_iter()
                .zip(results)
                .map(|(q, result)| Published {
                    ch: q.ch,
                    seq: q.seq,
                    mandatory: q.mandatory,
                    exchange: exchange.clone(),
                    routing_key: q.out.routing_key,
                    properties: q.properties,
                    body: q.body,
                    result,
                })
                .collect::<Vec<_>>()
        });
        self.publishing.push_back(Box::pin(async move {
            match call.await {
                Ok(done) => (count, done),
                Err(e) => {
                    tracing::warn!(error = %e, "an AMQP publication batch was lost");
                    (count, Vec::new())
                }
            }
        }));
    }

    /// The answers of one batch, in the order the publications were made.
    async fn on_published(&mut self, (count, done): (usize, Vec<Published>)) -> Flow {
        self.in_flight -= count;
        for one in done {
            if let Flow::End = self.on_one_published(one).await {
                return Flow::End;
            }
        }
        Flow::Continue
    }

    /// The answer of one publication: the return, the confirm, or the closing of the channel. A channel closed since
    /// then gets nothing.
    async fn on_one_published(&mut self, done: Published) -> Flow {
        let Published {
            ch,
            seq,
            mandatory,
            exchange,
            routing_key,
            properties,
            body,
            result,
        } = done;
        let open = self.channels.get(&ch).is_some_and(|c| !c.closing);
        match result {
            Ok(routed) => {
                if !open {
                    return Flow::Continue;
                }
                if !routed && mandatory {
                    let method =
                        out::basic_return(code::NO_ROUTE, "NO_ROUTE", &exchange, &routing_key);
                    send_content(&mut self.out, ch, self.frame_max, method, properties, &body)
                        .await;
                }
                if let Some(seq) = seq {
                    send_method(&mut self.out, ch, out::basic_ack(seq, false)).await;
                }
                Flow::Continue
            }
            // A refusal of the token or a missing exchange closes the channel, as RabbitMQ does.
            Err(e)
                if e.code == code::ACCESS_REFUSED || e.code == code::NOT_FOUND || e.connection =>
            {
                if e.code == code::NOT_FOUND {
                    self.exchanges.remove(&exchange);
                }
                if e.connection {
                    return self.fail_connection(e, (60, 40)).await;
                }
                if open {
                    self.fail_channel(ch, e, (60, 40)).await;
                }
                Flow::Continue
            }
            Err(_) => {
                if let (true, Some(seq)) = (open, seq) {
                    send_method(&mut self.out, ch, out::basic_nack(seq, false)).await;
                }
                Flow::Continue
            }
        }
    }

    /// Sends the batch being filled and waits for every publication in flight, answering them, and for every
    /// settlement of acknowledgements.
    async fn drain_publishing(&mut self) -> Flow {
        self.flush_batch();
        while let Some(done) = self.publishing.next().await {
            if let Flow::End = self.on_published(done).await {
                return Flow::End;
            }
        }
        self.flush_acks();
        self.flush_auto_acks();
        for task in std::mem::take(&mut self.settling) {
            let _ = task.await;
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests;

/// Used by the tests and the fuzz target: the bytes of a frame.
pub fn frame_bytes(kind: u8, channel: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 8);
    out.push(kind);
    out.extend_from_slice(&channel.to_be_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out.push(FRAME_END);
    out
}
