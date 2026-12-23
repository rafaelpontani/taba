//! The AMQP gateway against a real node (doc 39, "AMQP"), with AMQP written by hand on the gateway's own codec: the port
//! only opens with `gateway.amqp.enabled`, the password is a Taba token, a message published by AMQP is read back by AMQP
//! and by the native API, what was not acknowledged goes back to the queue when the channel closes, and a draining node
//! says goodbye with `320 CONNECTION_FORCED`. The client libraries of six languages run the full contract in
//! `connectors/gateway-contract-broker`.

mod common;

use common::TestNode;
use serde_json::Value;
use taba_node::gateway::amqp::codec::{
    ContentHeader, FRAME_BODY, FRAME_HEADER, FRAME_METHOD, Field, Frame, Method, PROTOCOL_HEADER,
    Properties, Reader, Table, Writer,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const ROOT: &str = "raiz-raiz-raiz-raiz-raiz-raiz-raiz-0001";

async fn amqp_node() -> TestNode {
    TestNode::builder()
        .env("TABA_GATEWAY_AMQP_ENABLED", "true")
        .env("TABA_GATEWAY_AMQP_PORT", "0")
        .start()
        .await
}

/// A server method as the tests read it: class, method and the reader over its arguments.
struct Got {
    class: u16,
    method: u16,
    payload: Vec<u8>,
}

impl Got {
    fn args(&self) -> Reader<'_> {
        Reader::new(&self.payload[4..])
    }
}

struct Client {
    stream: TcpStream,
    buf: Vec<u8>,
}

impl Client {
    async fn connect(node: &TestNode) -> Self {
        let addr = node.node.amqp_addr().expect("the AMQP port is open");
        let stream = TcpStream::connect(addr).await.unwrap();
        Self {
            stream,
            buf: Vec::new(),
        }
    }

    async fn frame(&mut self) -> Option<Frame> {
        loop {
            if let Some((frame, used)) = Frame::parse(&self.buf, 1 << 20).unwrap() {
                self.buf.drain(..used);
                return Some(frame);
            }
            let mut chunk = [0u8; 8192];
            let n = tokio::time::timeout(common::events::SAFETY_NET, self.stream.read(&mut chunk))
                .await
                .expect("the server answers")
                .ok()?;
            if n == 0 {
                return None;
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }

    /// The next method frame (heartbeats skipped).
    async fn method(&mut self) -> Got {
        loop {
            let frame = self.frame().await.expect("a frame");
            if frame.kind == FRAME_METHOD {
                let p = &frame.payload;
                return Got {
                    class: u16::from_be_bytes([p[0], p[1]]),
                    method: u16::from_be_bytes([p[2], p[3]]),
                    payload: frame.payload,
                };
            }
        }
    }

    async fn send(&mut self, channel: u16, w: Writer) {
        let mut out = Vec::new();
        w.frame(FRAME_METHOD, channel).write(&mut out);
        self.stream.write_all(&out).await.unwrap();
    }

    /// The handshake up to `connection.open-ok`, or the `connection.close` the server answered instead.
    async fn open(&mut self, password: &str, vhost: &str) -> Got {
        self.stream.write_all(PROTOCOL_HEADER).await.unwrap();
        let start = self.method().await;
        assert_eq!((start.class, start.method), (10, 10));
        let mut ok = Writer::method(10, 11);
        ok.table(&Table::new())
            .shortstr("PLAIN")
            .longstr(format!("\0any-user\0{password}").as_bytes())
            .shortstr("en_US");
        self.send(0, ok).await;
        let tune = self.method().await;
        if tune.method == 50 {
            return tune;
        }
        let mut tune_ok = Writer::method(10, 31);
        tune_ok.short(2047).long(131_072).short(0);
        self.send(0, tune_ok).await;
        let mut open = Writer::method(10, 40);
        open.shortstr(vhost).shortstr("").bit(false);
        self.send(0, open).await;
        self.method().await
    }

    async fn channel(&mut self, channel: u16) {
        let mut open = Writer::method(20, 10);
        open.shortstr("");
        self.send(channel, open).await;
        let ok = self.method().await;
        assert_eq!((ok.class, ok.method), (20, 11));
    }

    /// `confirm.select`: every publication is then acknowledged by the server once it is stored.
    async fn confirms(&mut self, channel: u16) {
        let mut w = Writer::method(85, 10);
        w.bit(false);
        self.send(channel, w).await;
        let ok = self.method().await;
        assert_eq!((ok.class, ok.method), (85, 11));
    }

    /// Publishes and waits for the server's `basic.ack`.
    async fn publish_confirmed(
        &mut self,
        channel: u16,
        routing_key: &str,
        body: &[u8],
        properties: Properties,
    ) {
        self.publish(channel, routing_key, body, properties).await;
        let ack = self.method().await;
        assert_eq!((ack.class, ack.method), (60, 80), "confirmed");
    }

    async fn declare(&mut self, channel: u16, queue: &str) -> Got {
        let mut w = Writer::method(50, 10);
        w.short(0)
            .shortstr(queue)
            .bit(false)
            .bit(true)
            .bit(false)
            .bit(false)
            .bit(false)
            .table(&Table::new());
        self.send(channel, w).await;
        self.method().await
    }

    async fn publish(
        &mut self,
        channel: u16,
        routing_key: &str,
        body: &[u8],
        properties: Properties,
    ) {
        self.publish_to(channel, "", routing_key, body, properties)
            .await;
    }

    async fn publish_to(
        &mut self,
        channel: u16,
        exchange: &str,
        routing_key: &str,
        body: &[u8],
        properties: Properties,
    ) {
        let mut w = Writer::method(60, 40);
        w.short(0)
            .shortstr(exchange)
            .shortstr(routing_key)
            .bit(false)
            .bit(false);
        self.send(channel, w).await;
        let header = ContentHeader {
            class: 60,
            body_size: body.len() as u64,
            properties,
        };
        let mut out = Vec::new();
        Frame {
            kind: FRAME_HEADER,
            channel,
            payload: header.encode(),
        }
        .write(&mut out);
        Frame {
            kind: FRAME_BODY,
            channel,
            payload: body.to_vec(),
        }
        .write(&mut out);
        self.stream.write_all(&out).await.unwrap();
    }

    async fn get(&mut self, channel: u16, queue: &str) -> Option<(u64, bool, Properties, Vec<u8>)> {
        let mut w = Writer::method(60, 70);
        w.short(0).shortstr(queue).bit(false);
        self.send(channel, w).await;
        let first = self.method().await;
        if first.method == 72 {
            return None;
        }
        assert_eq!((first.class, first.method), (60, 71));
        let mut args = first.args();
        let tag = args.longlong().unwrap();
        let redelivered = args.bit().unwrap();
        let header = ContentHeader::decode(&self.frame().await.unwrap().payload).unwrap();
        let mut body = Vec::new();
        while (body.len() as u64) < header.body_size {
            body.extend_from_slice(&self.frame().await.unwrap().payload);
        }
        Some((tag, redelivered, header.properties, body))
    }
}

/// UC: UC-GTW-033
#[tokio::test]
async fn a_server_named_queue_is_gone_when_close_ok_arrives() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    client.channel(1).await;
    let mut w = Writer::method(50, 10);
    w.short(0)
        .shortstr("")
        .bit(false)
        .bit(false)
        .bit(true)
        .bit(false)
        .bit(false)
        .table(&Table::new());
    client.send(1, w).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (50, 11));
    let name = ok.args().shortstr().unwrap();
    assert!(name.starts_with("amq.gen-"), "{name}");

    let mut close = Writer::method(10, 50);
    close.short(200).shortstr("bye").short(0).short(0);
    client.send(0, close).await;
    let close_ok = client.method().await;
    assert_eq!((close_ok.class, close_ok.method), (10, 51));
    // No waiting: the moment close-ok arrives, the queue is already gone.
    let topics: Value = node.client_get("/topics").await.json().await.unwrap();
    assert!(!topics.to_string().contains("amq_gen"), "{topics}");
}

/// UC: UC-GTW-038
#[tokio::test]
async fn the_amqp_port_only_opens_with_the_key_on() {
    let off = TestNode::single().await;
    assert!(off.node.amqp_addr().is_none());
    let on = amqp_node().await;
    assert!(on.node.amqp_addr().is_some());
}

/// UC: UC-GTW-032
#[tokio::test]
async fn the_password_is_a_taba_token_and_only_the_vhost_slash_exists() {
    let node = TestNode::builder()
        .production()
        .env("TABA_AUTH_ROOT_TOKEN", ROOT)
        .env("TABA_GATEWAY_AMQP_ENABLED", "true")
        .env("TABA_GATEWAY_AMQP_PORT", "0")
        .start()
        .await;
    let mut wrong = Client::connect(&node).await;
    let close = wrong.open("tb_not.atoken", "/").await;
    assert_eq!((close.class, close.method), (10, 50));
    assert_eq!(close.args().short().unwrap(), 403);

    let mut other = Client::connect(&node).await;
    let close = other.open(ROOT, "other").await;
    assert_eq!((close.class, close.method), (10, 50));
    assert_eq!(close.args().short().unwrap(), 530);

    let mut root = Client::connect(&node).await;
    let ok = root.open(ROOT, "/").await;
    assert_eq!((ok.class, ok.method), (10, 41));
}

/// UC: UC-GTW-040
#[tokio::test]
async fn the_publications_of_a_channel_are_in_flight_together_and_answered_in_order() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    assert_eq!(client.open("guest", "/").await.method, 41);
    client.channel(1).await;
    client.declare(1, "burst").await;
    client.confirms(1).await;

    // Many publications sent without waiting: one confirm each, in the order they were published.
    const BURST: u64 = 300;
    for i in 0..BURST {
        client
            .publish(
                1,
                "burst",
                format!("m{i}").as_bytes(),
                Properties::default(),
            )
            .await;
    }
    for expected in 1..=BURST {
        let ack = client.method().await;
        assert_eq!((ack.class, ack.method), (60, 80), "a confirm");
        assert_eq!(ack.args().longlong().unwrap(), expected, "in order");
    }

    // A method after a publication sees it: `basic.get` right after `basic.publish`, with no confirm between them.
    client.channel(2).await;
    client.declare(2, "after").await;
    client
        .publish(2, "after", b"just-published", Properties::default())
        .await;
    let got = client
        .get(2, "after")
        .await
        .expect("the publication before the get");
    assert_eq!(got.3, b"just-published");

    // A missing exchange closes the channel, after the publications before it are confirmed.
    for i in 0..3 {
        client
            .publish(
                1,
                "burst",
                format!("late{i}").as_bytes(),
                Properties::default(),
            )
            .await;
    }
    client
        .publish_to(1, "no-such-exchange", "k", b"lost", Properties::default())
        .await;
    for expected in BURST + 1..=BURST + 3 {
        let ack = client.method().await;
        assert_eq!((ack.class, ack.method), (60, 80));
        assert_eq!(ack.args().longlong().unwrap(), expected);
    }
    let close = client.method().await;
    assert_eq!((close.class, close.method), (20, 40), "channel.close");
    assert_eq!(close.args().short().unwrap(), 404);
}

/// UC: UC-GTW-038, UC-GTW-036
#[tokio::test]
async fn a_message_published_by_amqp_is_read_by_amqp_and_by_the_native_api() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    let ok = client.open("guest", "/").await;
    assert_eq!(
        ok.method, 41,
        "with the authentication off any password passes"
    );
    client.channel(1).await;
    let declared = client.declare(1, "orders.created").await;
    assert_eq!((declared.class, declared.method), (50, 11));
    assert_eq!(declared.args().shortstr().unwrap(), "orders.created");

    client.confirms(1).await;
    client
        .publish_confirmed(1, "orders.created", b"plain", Properties::default())
        .await;
    let with_headers = Properties {
        content_type: Some("text/plain".into()),
        correlation_id: Some("c-1".into()),
        ..Properties::default()
    };
    client
        .publish_confirmed(1, "orders.created", b"rich", with_headers.clone())
        .await;

    // The plain one, as a native consumer reads it: the body as it is.
    let page: Value = node
        .client_get("/topics/orders_created/messages?maxMessages=10&visibilityTimeout=0")
        .await
        .json()
        .await
        .unwrap();
    let native = page["messages"].as_array().unwrap().clone();
    assert_eq!(native.len(), 2, "{native:?}");
    assert!(native.iter().any(|m| m["body"] == "plain"), "{native:?}");

    let mut got = Vec::new();
    while let Some((tag, _, properties, body)) = client.get(1, "orders.created").await {
        got.push((body, properties));
        let mut ack = Writer::method(60, 80);
        ack.longlong(tag).bit(false);
        client.send(1, ack).await;
    }
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got[0], (b"plain".to_vec(), Properties::default()));
    assert_eq!(got[1], (b"rich".to_vec(), with_headers));
}

/// UC: UC-GTW-052
#[tokio::test]
async fn a_delayed_exchange_holds_each_publication_for_its_x_delay() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    assert_eq!(client.open("guest", "/").await.method, 41);
    client.channel(1).await;
    let mut declare = Writer::method(40, 10);
    let mut args = Table::new();
    args.insert("x-delayed-type".into(), Field::string("direct"));
    declare
        .short(0)
        .shortstr("later")
        .shortstr("x-delayed-message")
        .bit(false)
        .bit(true)
        .bit(false)
        .bit(false)
        .bit(false)
        .table(&args);
    client.send(1, declare).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (40, 11), "exchange.declare-ok");
    client.declare(1, "held").await;
    let mut bind = Writer::method(50, 20);
    bind.short(0)
        .shortstr("held")
        .shortstr("later")
        .shortstr("k")
        .bit(false)
        .table(&Table::new());
    client.send(1, bind).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (50, 21), "queue.bind-ok");

    client.confirms(1).await;
    let mut headers = Table::new();
    headers.insert("x-delay".into(), Field::I32(3000));
    let delayed = Properties {
        headers: Some(headers),
        ..Properties::default()
    };
    client
        .publish_to(1, "later", "k", b"in-three-seconds", delayed)
        .await;
    let ack = client.method().await;
    assert_eq!((ack.class, ack.method), (60, 80), "confirmed when stored");
    client
        .publish_to(1, "later", "k", b"now", Properties::default())
        .await;
    let ack = client.method().await;
    assert_eq!((ack.class, ack.method), (60, 80));

    // Stored and routed, but invisible until its delay passes: only the one without x-delay is there now.
    let (tag, _, _, body) = client.get(1, "held").await.expect("the undelayed one");
    assert_eq!(body, b"now");
    let mut ack = Writer::method(60, 80);
    ack.longlong(tag).bit(false);
    client.send(1, ack).await;
    assert!(client.get(1, "held").await.is_none(), "still waiting");
    // The node's clock is manual: two seconds are not enough (3000 ms is 3 s), three are.
    node.advance_and_wait(std::time::Duration::from_secs(2), "taba.retention.swept")
        .await;
    assert!(client.get(1, "held").await.is_none(), "rounded up to 3 s");
    node.advance_and_wait(std::time::Duration::from_secs(1), "taba.retention.swept")
        .await;
    let (_, redelivered, _, body) = client.get(1, "held").await.expect("after its delay");
    assert_eq!(
        (body.as_slice(), redelivered),
        (&b"in-three-seconds"[..], false)
    );
}

/// `exchange.declare` (not passive) of the `x-delayed-message` exchange `name`, routed as `routing`; the answer.
async fn declare_delayed(client: &mut Client, name: &str, durable: bool, routing: &str) -> Got {
    let mut args = Table::new();
    args.insert("x-delayed-type".into(), Field::string(routing));
    let mut declare = Writer::method(40, 10);
    declare
        .short(0)
        .shortstr(name)
        .shortstr("x-delayed-message")
        .bit(false)
        .bit(durable)
        .bit(false)
        .bit(false)
        .bit(false)
        .table(&args);
    client.send(1, declare).await;
    client.method().await
}

/// UC: UC-GTW-059
#[tokio::test]
async fn an_exchange_redeclared_with_other_arguments_is_the_same_one_and_another_flag_is_refused() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    assert_eq!(client.open("guest", "/").await.method, 41);
    client.channel(1).await;
    let ok = declare_delayed(&mut client, "later", true, "direct").await;
    assert_eq!((ok.class, ok.method), (40, 11), "exchange.declare-ok");
    for (queue, key) in [("held", "k"), ("other", "elsewhere")] {
        client.declare(1, queue).await;
        let mut bind = Writer::method(50, 20);
        bind.short(0)
            .shortstr(queue)
            .shortstr("later")
            .shortstr(key)
            .bit(false)
            .table(&Table::new());
        client.send(1, bind).await;
        let ok = client.method().await;
        assert_eq!((ok.class, ok.method), (50, 21), "queue.bind-ok");
    }

    // RabbitMQ compares only the type and the flags of an exchange: another x-delayed-type is the same exchange,
    // which keeps routing as direct.
    let ok = declare_delayed(&mut client, "later", true, "fanout").await;
    assert_eq!((ok.class, ok.method), (40, 11), "the same exchange");
    client.confirms(1).await;
    client
        .publish_to(1, "later", "k", b"again", Properties::default())
        .await;
    let ack = client.method().await;
    assert_eq!((ack.class, ack.method), (60, 80));
    let (_, _, _, body) = client.get(1, "held").await.expect("routed by key");
    assert_eq!(body, b"again");
    assert!(client.get(1, "other").await.is_none(), "still direct");

    let closed = declare_delayed(&mut client, "later", false, "direct").await;
    assert_eq!((closed.class, closed.method), (20, 40), "channel.close");
    assert_eq!(closed.args().short().unwrap(), 406);
}

/// A `basic.consume` of a stream queue from `first`, after a `basic.qos`.
async fn consume_from_first(client: &mut Client, queue: &str, prefetch: u16) {
    let mut qos = Writer::method(60, 10);
    qos.long(0).short(prefetch).bit(false);
    client.send(1, qos).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (60, 11));
    let mut consume = Writer::method(60, 20);
    consume
        .short(0)
        .shortstr(queue)
        .shortstr("reader")
        .bit(false)
        .bit(false)
        .bit(false)
        .bit(false)
        .table(&Table::from([(
            "x-stream-offset".into(),
            Field::string("first"),
        )]));
    client.send(1, consume).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (60, 21));
}

/// The next `basic.deliver`: its tag, its `x-stream-offset` and its body.
async fn delivery(client: &mut Client) -> (u64, Option<i64>, Vec<u8>) {
    let deliver = client.method().await;
    assert_eq!((deliver.class, deliver.method), (60, 60));
    let mut args = deliver.args();
    args.shortstr().unwrap();
    let tag = args.longlong().unwrap();
    let header = ContentHeader::decode(&client.frame().await.unwrap().payload).unwrap();
    let mut body = Vec::new();
    while (body.len() as u64) < header.body_size {
        body.extend_from_slice(&client.frame().await.unwrap().payload);
    }
    let offset = header
        .properties
        .headers
        .as_ref()
        .and_then(|h| h.get("x-stream-offset"))
        .and_then(Field::as_i64);
    (tag, offset, body)
}

/// UC: UC-GTW-049, UC-GTW-050
#[tokio::test]
async fn a_stream_queue_is_read_by_offset_with_the_prefetch_as_credit() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    client.channel(1).await;
    let mut declare = Writer::method(50, 10);
    declare
        .short(0)
        .shortstr("events")
        .bit(false)
        .bit(true)
        .bit(false)
        .bit(false)
        .bit(false)
        .table(&Table::from([(
            "x-queue-type".into(),
            Field::string("stream"),
        )]));
    client.send(1, declare).await;
    let declared = client.method().await;
    assert_eq!((declared.class, declared.method), (50, 11));
    client.confirms(1).await;
    for body in [b"s0", b"s1", b"s2"] {
        client
            .publish_confirmed(1, "events", body, Properties::default())
            .await;
    }

    consume_from_first(&mut client, "events", 2).await;
    let first = delivery(&mut client).await;
    let second = delivery(&mut client).await;
    assert_eq!((first.1, first.2.as_slice()), (Some(0), b"s0".as_slice()));
    assert_eq!((second.1, second.2.as_slice()), (Some(1), b"s1".as_slice()));
    // The third one waits for credit: an ack gives it back.
    let mut ack = Writer::method(60, 80);
    ack.longlong(first.0).bit(false);
    client.send(1, ack).await;
    let third = delivery(&mut client).await;
    assert_eq!((third.1, third.2.as_slice()), (Some(2), b"s2".as_slice()));

    // The records stay in the stream: the native API reads all of them after the ack.
    let page: Value = node
        .client_get("/topics/events/messages?partition=0&from=earliest&maxMessages=10")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(page["messages"].as_array().unwrap().len(), 3, "{page}");

    // `basic.get` is not a way to read a stream.
    let mut get = Writer::method(60, 70);
    get.short(0).shortstr("events").bit(false);
    client.send(1, get).await;
    let close = client.method().await;
    assert_eq!((close.class, close.method), (10, 50));
    assert_eq!(close.args().short().unwrap(), 540);
}

/// UC: UC-GTW-033
#[tokio::test]
async fn a_closed_channel_gives_back_what_it_did_not_acknowledge() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    client.channel(1).await;
    client.declare(1, "work").await;
    client.confirms(1).await;
    client
        .publish_confirmed(1, "work", b"job", Properties::default())
        .await;
    let (_, redelivered, _, _) = client.get(1, "work").await.expect("the message");
    assert!(!redelivered);
    let mut close = Writer::method(20, 40);
    close.short(200).shortstr("bye").short(0).short(0);
    client.send(1, close).await;
    let ok = client.method().await;
    assert_eq!((ok.class, ok.method), (20, 41));
    client.channel(2).await;
    let (_, redelivered, _, body) = client.get(2, "work").await.expect("back in the queue");
    assert!(redelivered);
    assert_eq!(body, b"job");
}

/// UC: UC-GTW-034
#[tokio::test]
async fn a_draining_node_closes_its_connections_with_320() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    let response = node
        .client
        .post(node.operations_url("/node/drain"))
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success(), "{}", response.status());
    let close = client.method().await;
    assert_eq!((close.class, close.method), (10, 50));
    assert_eq!(close.args().short().unwrap(), 320);
    client.send(0, Writer::method(10, 51)).await;
    let mut tail = Vec::new();
    let n = client.stream.read_to_end(&mut tail).await.unwrap_or(0);
    assert_eq!(n, 0, "the server closed the socket");
}

/// UC: UC-GTW-031
#[tokio::test]
async fn a_frame_that_is_not_amqp_closes_the_connection_with_an_error() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    // A frame type that does not exist.
    client
        .stream
        .write_all(&[9, 0, 0, 0, 0, 0, 0, 0xCE])
        .await
        .unwrap();
    let close = client.method().await;
    assert_eq!((close.class, close.method), (10, 50));
    assert_eq!(close.args().short().unwrap(), 501);
    let _ = Method::decode(&close.payload);
}

/// `basic.consume` of the direct reply-to pseudo-queue; the server's first answer.
async fn consume_replies(client: &mut Client, channel: u16, no_ack: bool) -> Got {
    let mut consume = Writer::method(60, 20);
    consume
        .short(0)
        .shortstr("amq.rabbitmq.reply-to")
        .shortstr("")
        .bit(false)
        .bit(no_ack)
        .bit(false)
        .bit(false)
        .table(&Table::new());
    client.send(channel, consume).await;
    client.method().await
}

/// UC: UC-GTW-058
#[tokio::test]
async fn a_direct_reply_reaches_the_channel_that_asked_and_one_without_a_requester_is_dropped() {
    let node = amqp_node().await;
    let mut requester = Client::connect(&node).await;
    requester.open("guest", "/").await;
    requester.channel(1).await;
    let mut server = Client::connect(&node).await;
    server.open("guest", "/").await;
    server.channel(1).await;
    server.declare(1, "rpc").await;
    server.confirms(1).await;

    // A request that asks for a direct reply before the reply consumer exists closes the channel with 406.
    let ask = Properties {
        reply_to: Some("amq.rabbitmq.reply-to".into()),
        correlation_id: Some("c-1".into()),
        ..Properties::default()
    };
    requester.publish(1, "rpc", b"too soon", ask.clone()).await;
    let closed = requester.method().await;
    assert_eq!((closed.class, closed.method), (20, 40));
    assert_eq!(closed.args().short().unwrap(), 406);
    requester.send(1, Writer::method(20, 41)).await;
    requester.channel(2).await;
    // The reply consumer acknowledges automatically, or the channel closes with 406.
    let refused = consume_replies(&mut requester, 2, false).await;
    assert_eq!(
        (
            refused.class,
            refused.method,
            refused.args().short().unwrap()
        ),
        (20, 40, 406)
    );
    requester.send(2, Writer::method(20, 41)).await;
    requester.channel(3).await;
    let ok = consume_replies(&mut requester, 3, true).await;
    assert_eq!((ok.class, ok.method), (60, 21));
    requester.confirms(3).await;
    requester.publish_confirmed(3, "rpc", b"2+2", ask).await;

    // The server reads the request: its reply_to names the requester's queue, and the reply goes there by name.
    let (tag, _, properties, body) = server.get(1, "rpc").await.expect("the request");
    assert_eq!(body, b"2+2");
    let reply_to = properties.reply_to.clone().unwrap();
    assert!(reply_to.starts_with("amq.rabbitmq.reply-to."), "{reply_to}");
    let mut ack = Writer::method(60, 80);
    ack.longlong(tag).bit(false);
    server.send(1, ack).await;
    let answer = Properties {
        correlation_id: properties.correlation_id.clone(),
        ..Properties::default()
    };
    server
        .publish_confirmed(1, &reply_to, b"4", answer.clone())
        .await;
    let deliver = requester.method().await;
    assert_eq!((deliver.class, deliver.method), (60, 60));
    let mut args = deliver.args();
    args.shortstr().unwrap();
    args.longlong().unwrap();
    args.bit().unwrap();
    assert_eq!(args.shortstr().unwrap(), "");
    assert_eq!(args.shortstr().unwrap(), reply_to);
    let header = ContentHeader::decode(&requester.frame().await.unwrap().payload).unwrap();
    assert_eq!(header.properties.correlation_id.as_deref(), Some("c-1"));
    assert_eq!(requester.frame().await.unwrap().payload, b"4");

    // The requester leaves: its queue goes with the connection, and a late reply is confirmed and dropped.
    let mut close = Writer::method(10, 50);
    close.short(200).shortstr("bye").short(0).short(0);
    requester.send(0, close).await;
    let close_ok = requester.method().await;
    assert_eq!((close_ok.class, close_ok.method), (10, 51));
    server
        .publish_confirmed(1, &reply_to, b"late", answer)
        .await;
    let queues: Value = node
        .client_get("/topics?limit=100")
        .await
        .json()
        .await
        .unwrap();
    assert!(
        !queues["items"].as_array().unwrap().iter().any(|t| t["name"]
            .as_str()
            .unwrap_or_default()
            .starts_with("amq_gen")),
        "{queues}"
    );
}

const SELECT: u16 = 10;
const COMMIT: u16 = 20;
const ROLLBACK: u16 = 30;

impl Client {
    /// A `tx.*` method, and what the server answered.
    async fn tx(&mut self, channel: u16, method: u16) -> Got {
        self.send(channel, Writer::method(90, method)).await;
        self.method().await
    }

    /// The same, answered with its `-ok`.
    async fn tx_ok(&mut self, channel: u16, method: u16) {
        let got = self.tx(channel, method).await;
        assert_eq!(
            (got.class, got.method),
            (90, method + 1),
            "{:?}",
            got.text()
        );
    }

    async fn ack(&mut self, channel: u16, tag: u64, multiple: bool) {
        let mut ack = Writer::method(60, 80);
        ack.longlong(tag).bit(multiple);
        self.send(channel, ack).await;
    }

    /// `queue.declare` with flags: durable, exclusive, auto-delete.
    async fn declare_with(&mut self, queue: &str, durable: bool, auto_delete: bool, args: &Table) {
        let mut w = Writer::method(50, 10);
        w.short(0)
            .shortstr(queue)
            .bit(false)
            .bit(durable)
            .bit(false)
            .bit(auto_delete)
            .bit(false)
            .table(args);
        self.send(1, w).await;
        let ok = self.method().await;
        assert_eq!((ok.class, ok.method), (50, 11), "{:?}", ok.text());
    }
}

impl Got {
    /// The code and the text of a `close`.
    fn text(&self) -> Option<(u16, String)> {
        let mut args = self.args();
        Some((args.short().ok()?, args.shortstr().ok()?))
    }
}

async fn transactional(node: &TestNode) -> Client {
    let mut client = Client::connect(node).await;
    assert_eq!(client.open("guest", "/").await.method, 41);
    client.channel(1).await;
    client.tx_ok(1, SELECT).await;
    client
}

/// UC: UC-GTW-063, UC-TRX-025
#[tokio::test]
async fn a_channel_with_tx_select_publishes_and_acknowledges_at_the_commit() {
    let node = amqp_node().await;
    let mut client = transactional(&node).await;
    client.declare(1, "in").await;
    client.declare(1, "out").await;
    // A queue that lives in memory is part of a transaction as any other.
    client
        .declare_with("reply", false, true, &Table::new())
        .await;
    let none = Properties::default;
    client.publish(1, "in", b"order", none()).await;
    assert!(client.get(1, "in").await.is_none(), "before the commit");
    client.tx_ok(1, COMMIT).await;
    let list: Value = node.client_get("/transactions").await.json().await.unwrap();
    assert_eq!(list["items"][0]["origin"], "amqp");

    // Rolled back: the publications are gone and the message is still this channel's, with the same tag.
    let (tag, ..) = client.get(1, "in").await.expect("the order");
    client.publish(1, "out", b"dropped", none()).await;
    client.ack(1, tag, false).await;
    client.tx_ok(1, ROLLBACK).await;
    client.tx_ok(1, COMMIT).await;
    assert!(client.get(1, "out").await.is_none());
    assert!(client.get(1, "in").await.is_none(), "not back in its queue");

    client.publish(1, "out", b"\x00\xff", none()).await;
    client.publish(1, "reply", b"done", none()).await;
    client.publish(1, "nowhere", b"no such queue", none()).await;
    client.ack(1, tag, true).await;
    client.tx_ok(1, COMMIT).await;
    let (.., body) = client.get(1, "out").await.expect("published");
    assert_eq!(body, b"\x00\xff");
    let (reply, .., body) = client.get(1, "reply").await.expect("published");
    assert_eq!(body, b"done");
    client.ack(1, reply, false).await;
    client.tx_ok(1, COMMIT).await;

    // The channel closes: what waited is dropped, what was held goes back, and the order stays consumed.
    client.publish(1, "in", b"never", none()).await;
    let mut close = Writer::method(20, 40);
    close.short(200).shortstr("bye").short(0).short(0);
    client.send(1, close).await;
    assert_eq!(client.method().await.method, 41);
    client.channel(2).await;
    assert!(client.get(2, "in").await.is_none());
    let (_, redelivered, _, _) = client.get(2, "out").await.expect("not acknowledged");
    assert!(redelivered);
}

/// UC: UC-GTW-063
#[tokio::test]
async fn an_acknowledged_message_whose_queue_was_deleted_does_not_fail_the_commit() {
    let node = amqp_node().await;
    let mut client = transactional(&node).await;
    client.declare(1, "gone").await;
    client.declare(1, "kept").await;
    let none = Properties::default;
    client.publish(1, "gone", b"a", none()).await;
    client.tx_ok(1, COMMIT).await;
    let (tag, ..) = client.get(1, "gone").await.expect("the message");
    client.ack(1, tag, false).await;
    client.publish(1, "gone", b"b", none()).await;
    client.publish(1, "kept", b"c", none()).await;
    let mut delete = Writer::method(50, 40);
    delete
        .short(0)
        .shortstr("gone")
        .bit(false)
        .bit(false)
        .bit(false);
    client.send(1, delete).await;
    assert_eq!(client.method().await.method, 41);
    client.tx_ok(1, COMMIT).await;
    let (.., body) = client.get(1, "kept").await.expect("published");
    assert_eq!(body, b"c");
}

/// UC: UC-GTW-064
#[tokio::test]
async fn a_transaction_over_the_limits_closes_its_channel_at_the_operation_that_passed() {
    let node = TestNode::builder()
        .env("TABA_GATEWAY_AMQP_ENABLED", "true")
        .env("TABA_GATEWAY_AMQP_PORT", "0")
        .env("TABA_TRANSACTIONS_MAX_OPERATIONS", "2")
        .env("TABA_TRANSACTIONS_MAX_BYTES", "10")
        .start()
        .await;
    let mut client = transactional(&node).await;
    client.declare(1, "q").await;
    for (bodies, limit) in [
        (vec![&b"1"[..], b"2", b"3"], "max-operations"),
        (vec![&b"123456"[..], b"123456"], "max-bytes"),
    ] {
        for body in bodies {
            client.publish(1, "q", body, Properties::default()).await;
        }
        let close = client.method().await;
        assert_eq!((close.class, close.method), (20, 40));
        let (code, text) = close.text().unwrap();
        assert_eq!(code, 406);
        assert!(text.contains(limit), "{text}");
        client.send(1, Writer::method(20, 41)).await;
        client.channel(1).await;
        assert!(client.get(1, "q").await.is_none(), "nothing was published");
        client.tx_ok(1, SELECT).await;
    }
}

/// UC: UC-GTW-064
#[tokio::test]
async fn a_channel_is_transactional_or_has_confirms() {
    let node = amqp_node().await;
    let mut client = Client::connect(&node).await;
    client.open("guest", "/").await;
    for (first, then) in [
        (None, (90, COMMIT)),
        (None, (90, ROLLBACK)),
        (Some((85, 10)), (90, SELECT)),
        (Some((90, SELECT)), (85, 10)),
    ] {
        client.channel(1).await;
        let frame = |(class, method): (u16, u16)| {
            let mut w = Writer::method(class, method);
            if class == 85 {
                w.bit(false);
            }
            w
        };
        if let Some(first) = first {
            client.send(1, frame(first)).await;
            assert_eq!(client.method().await.method, 11);
        }
        client.send(1, frame(then)).await;
        let close = client.method().await;
        assert_eq!((close.class, close.method), (20, 40));
        assert_eq!(close.text().unwrap().0, 406);
        client.send(1, Writer::method(20, 41)).await;
    }
}
