//! The AMQP 0-9-1 wire format (doc 39, "AMQP"): frames, field tables, the methods the gateway reads and writes, and the
//! content header with its properties. Written for the server side only: it decodes what a client sends and encodes
//! what a broker answers. Every decoder takes untrusted bytes and fails with [`CodecError`], never panics (the fuzz
//! target `amqp_frame` feeds it arbitrary input).

use std::collections::BTreeMap;

/// The protocol header a client opens the connection with.
pub const PROTOCOL_HEADER: &[u8; 8] = b"AMQP\x00\x00\x09\x01";
pub const FRAME_METHOD: u8 = 1;
pub const FRAME_HEADER: u8 = 2;
pub const FRAME_BODY: u8 = 3;
pub const FRAME_HEARTBEAT: u8 = 8;
pub const FRAME_END: u8 = 0xCE;
/// The smallest `frame-max` a peer may ask for (the specification's `frame-min-size`).
pub const FRAME_MIN: u32 = 4096;
/// The deepest field table nesting accepted (tables in arrays in tables...), against a stack overflow.
const MAX_DEPTH: usize = 16;

/// Bytes that are not valid AMQP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecError(pub String);

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(message: &str) -> Result<T, CodecError> {
    Err(CodecError(message.to_owned()))
}

/// One frame: its type, its channel and its payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub channel: u16,
    pub payload: Vec<u8>,
}

impl Frame {
    /// Reads one frame from the start of `buf`: `Ok(None)` when more bytes are needed, else the frame and how many bytes
    /// it took. A frame larger than `frame_max` is an error.
    pub fn parse(buf: &[u8], frame_max: u32) -> Result<Option<(Frame, usize)>, CodecError> {
        if buf.len() < 7 {
            return Ok(None);
        }
        let kind = buf[0];
        let channel = u16::from_be_bytes([buf[1], buf[2]]);
        let size = u32::from_be_bytes([buf[3], buf[4], buf[5], buf[6]]);
        if size.saturating_add(8) > frame_max {
            return err("The frame is larger than the negotiated frame-max.");
        }
        let total = 7 + size as usize + 1;
        if buf.len() < total {
            return Ok(None);
        }
        if buf[total - 1] != FRAME_END {
            return err("The frame does not end with the frame-end octet.");
        }
        if !matches!(
            kind,
            FRAME_METHOD | FRAME_HEADER | FRAME_BODY | FRAME_HEARTBEAT
        ) {
            return err("Unknown frame type.");
        }
        Ok(Some((
            Frame {
                kind,
                channel,
                payload: buf[7..total - 1].to_vec(),
            },
            total,
        )))
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        out.push(self.kind);
        out.extend_from_slice(&self.channel.to_be_bytes());
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.payload);
        out.push(FRAME_END);
    }
}

/// A value of a field table, with its type, so it goes back to the client exactly as it came.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Bool(bool),
    I8(i8),
    U8(u8),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    /// The `l` some clients send for unsigned 64-bit; read and written as signed.
    F32(f32),
    F64(f64),
    Decimal {
        scale: u8,
        value: u32,
    },
    /// `S`: a long string, kept as bytes (it need not be UTF-8).
    LongString(Vec<u8>),
    /// `s`: a short string (rare; RabbitMQ does not send it).
    ShortString(String),
    /// `x`: a byte array.
    Bytes(Vec<u8>),
    Array(Vec<Field>),
    Timestamp(u64),
    Table(Table),
    Void,
}

pub type Table = BTreeMap<String, Field>;

impl Field {
    /// The text of a string field, when it is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Field::LongString(bytes) => std::str::from_utf8(bytes).ok(),
            Field::ShortString(text) => Some(text),
            _ => None,
        }
    }

    /// The value of an integer field of any width.
    pub fn as_i64(&self) -> Option<i64> {
        Some(match *self {
            Field::I8(v) => v.into(),
            Field::U8(v) => v.into(),
            Field::I16(v) => v.into(),
            Field::U16(v) => v.into(),
            Field::I32(v) => v.into(),
            Field::U32(v) => v.into(),
            Field::I64(v) => v,
            Field::Timestamp(v) => i64::try_from(v).ok()?,
            _ => return None,
        })
    }

    pub fn string(text: &str) -> Field {
        Field::LongString(text.as_bytes().to_vec())
    }
}

/// Reads the fields of a method or a header, in order.
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    /// The octet the next bits come from, and how many of its bits were read.
    bits: Option<(u8, u8)>,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            bits: None,
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        self.bits = None;
        let end = self
            .pos
            .checked_add(n)
            .filter(|end| *end <= self.buf.len())
            .ok_or_else(|| CodecError("A field goes past the end of the frame.".into()))?;
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    pub fn octet(&mut self) -> Result<u8, CodecError> {
        Ok(self.take(1)?[0])
    }

    pub fn short(&mut self) -> Result<u16, CodecError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn long(&mut self) -> Result<u32, CodecError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn longlong(&mut self) -> Result<u64, CodecError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_be_bytes(a))
    }

    pub fn shortstr(&mut self) -> Result<String, CodecError> {
        let len = self.octet()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| CodecError("A short string is not UTF-8.".into()))
    }

    pub fn longstr(&mut self) -> Result<Vec<u8>, CodecError> {
        let len = self.long()? as usize;
        Ok(self.take(len)?.to_vec())
    }

    /// One bit; consecutive bits share an octet, lowest bit first.
    pub fn bit(&mut self) -> Result<bool, CodecError> {
        let (octet, used) = match self.bits {
            Some((octet, used)) if used < 8 => (octet, used),
            _ => {
                let end = self.pos + 1;
                if end > self.buf.len() {
                    return err("A bit goes past the end of the frame.");
                }
                let octet = self.buf[self.pos];
                self.pos = end;
                (octet, 0)
            }
        };
        self.bits = Some((octet, used + 1));
        Ok(octet & (1 << used) != 0)
    }

    pub fn table(&mut self) -> Result<Table, CodecError> {
        self.table_at(0)
    }

    fn table_at(&mut self, depth: usize) -> Result<Table, CodecError> {
        if depth > MAX_DEPTH {
            return err("The field table is nested too deep.");
        }
        let bytes = self.longstr()?;
        let mut inner = Reader::new(&bytes);
        let mut table = Table::new();
        while inner.pos < bytes.len() {
            let name = inner.shortstr()?;
            let value = inner.field(depth)?;
            table.insert(name, value);
        }
        Ok(table)
    }

    fn field(&mut self, depth: usize) -> Result<Field, CodecError> {
        Ok(match self.octet()? {
            b't' => Field::Bool(self.octet()? != 0),
            b'b' => Field::I8(self.octet()? as i8),
            b'B' => Field::U8(self.octet()?),
            b'U' => Field::I16(self.short()? as i16),
            b'u' => Field::U16(self.short()?),
            b'I' => Field::I32(self.long()? as i32),
            b'i' => Field::U32(self.long()?),
            b'L' | b'l' => Field::I64(self.longlong()? as i64),
            b'f' => Field::F32(f32::from_bits(self.long()?)),
            b'd' => Field::F64(f64::from_bits(self.longlong()?)),
            b'D' => Field::Decimal {
                scale: self.octet()?,
                value: self.long()?,
            },
            b'S' => Field::LongString(self.longstr()?),
            b'x' => Field::Bytes(self.longstr()?),
            b'A' => {
                if depth > MAX_DEPTH {
                    return err("The field array is nested too deep.");
                }
                let bytes = self.longstr()?;
                let mut inner = Reader::new(&bytes);
                let mut items = Vec::new();
                while inner.pos < bytes.len() {
                    items.push(inner.field(depth + 1)?);
                }
                Field::Array(items)
            }
            b'T' => Field::Timestamp(self.longlong()?),
            b'F' => Field::Table(self.table_at(depth + 1)?),
            b'V' => Field::Void,
            // RabbitMQ reads `s` as a 16-bit integer; a short string is not sent by any client in use.
            b's' => Field::I16(self.short()? as i16),
            _ => return err("Unknown field type in a table."),
        })
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }
}

/// Writes the fields of a method or a header, in order.
#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
    /// The position of the octet the next bits go to, and how many are used.
    bits: Option<(usize, u8)>,
}

impl Writer {
    pub fn method(class: u16, method: u16) -> Self {
        let mut w = Writer::default();
        w.short(class);
        w.short(method);
        w
    }

    pub fn octet(&mut self, v: u8) -> &mut Self {
        self.bits = None;
        self.buf.push(v);
        self
    }

    pub fn short(&mut self, v: u16) -> &mut Self {
        self.bits = None;
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn long(&mut self, v: u32) -> &mut Self {
        self.bits = None;
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn longlong(&mut self, v: u64) -> &mut Self {
        self.bits = None;
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    /// A short string; longer than 255 bytes is cut at a character boundary (only names the gateway made can be).
    pub fn shortstr(&mut self, v: &str) -> &mut Self {
        let mut end = v.len().min(255);
        while !v.is_char_boundary(end) {
            end -= 1;
        }
        self.octet(end as u8);
        self.buf.extend_from_slice(&v.as_bytes()[..end]);
        self
    }

    pub fn longstr(&mut self, v: &[u8]) -> &mut Self {
        self.long(v.len() as u32);
        self.buf.extend_from_slice(v);
        self
    }

    pub fn bit(&mut self, v: bool) -> &mut Self {
        let (at, used) = match self.bits {
            Some((at, used)) if used < 8 => (at, used),
            _ => {
                self.buf.push(0);
                (self.buf.len() - 1, 0)
            }
        };
        if v {
            self.buf[at] |= 1 << used;
        }
        self.bits = Some((at, used + 1));
        self
    }

    pub fn table(&mut self, table: &Table) -> &mut Self {
        let mut inner = Writer::default();
        for (name, value) in table {
            inner.shortstr(name);
            inner.field(value);
        }
        self.longstr(&inner.buf)
    }

    fn field(&mut self, value: &Field) {
        match value {
            Field::Bool(v) => {
                self.octet(b't').octet(u8::from(*v));
            }
            Field::I8(v) => {
                self.octet(b'b').octet(*v as u8);
            }
            Field::U8(v) => {
                self.octet(b'B').octet(*v);
            }
            Field::I16(v) => {
                self.octet(b's').short(*v as u16);
            }
            Field::U16(v) => {
                self.octet(b'u').short(*v);
            }
            Field::I32(v) => {
                self.octet(b'I').long(*v as u32);
            }
            Field::U32(v) => {
                self.octet(b'i').long(*v);
            }
            Field::I64(v) => {
                self.octet(b'l').longlong(*v as u64);
            }
            Field::F32(v) => {
                self.octet(b'f').long(v.to_bits());
            }
            Field::F64(v) => {
                self.octet(b'd').longlong(v.to_bits());
            }
            Field::Decimal { scale, value } => {
                self.octet(b'D').octet(*scale).long(*value);
            }
            Field::LongString(v) => {
                self.octet(b'S').longstr(v);
            }
            Field::ShortString(v) => {
                self.octet(b'S').longstr(v.as_bytes());
            }
            Field::Bytes(v) => {
                self.octet(b'x').longstr(v);
            }
            Field::Array(items) => {
                let mut inner = Writer::default();
                for item in items {
                    inner.field(item);
                }
                self.octet(b'A').longstr(&inner.buf);
            }
            Field::Timestamp(v) => {
                self.octet(b'T').longlong(*v);
            }
            Field::Table(t) => {
                self.octet(b'F').table(t);
            }
            Field::Void => {
                self.octet(b'V');
            }
        }
    }

    pub fn frame(self, kind: u8, channel: u16) -> Frame {
        Frame {
            kind,
            channel,
            payload: self.buf,
        }
    }
}

/// The basic properties of a message (the content header).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Properties {
    pub content_type: Option<String>,
    pub content_encoding: Option<String>,
    pub headers: Option<Table>,
    pub delivery_mode: Option<u8>,
    pub priority: Option<u8>,
    pub correlation_id: Option<String>,
    pub reply_to: Option<String>,
    pub expiration: Option<String>,
    pub message_id: Option<String>,
    pub timestamp: Option<u64>,
    pub kind: Option<String>,
    pub user_id: Option<String>,
    pub app_id: Option<String>,
    pub cluster_id: Option<String>,
}

/// A content header: the class, the body size and the properties.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentHeader {
    pub class: u16,
    pub body_size: u64,
    pub properties: Properties,
}

impl ContentHeader {
    pub fn decode(payload: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(payload);
        let class = r.short()?;
        let _weight = r.short()?;
        let body_size = r.longlong()?;
        let mut flags = Vec::new();
        loop {
            let word = r.short()?;
            flags.push(word);
            if word & 1 == 0 || flags.len() > 4 {
                break;
            }
        }
        let flags = flags[0];
        let on = |bit: u16| flags & (1 << bit) != 0;
        let mut p = Properties::default();
        if on(15) {
            p.content_type = Some(r.shortstr()?);
        }
        if on(14) {
            p.content_encoding = Some(r.shortstr()?);
        }
        if on(13) {
            p.headers = Some(r.table()?);
        }
        if on(12) {
            p.delivery_mode = Some(r.octet()?);
        }
        if on(11) {
            p.priority = Some(r.octet()?);
        }
        if on(10) {
            p.correlation_id = Some(r.shortstr()?);
        }
        if on(9) {
            p.reply_to = Some(r.shortstr()?);
        }
        if on(8) {
            p.expiration = Some(r.shortstr()?);
        }
        if on(7) {
            p.message_id = Some(r.shortstr()?);
        }
        if on(6) {
            p.timestamp = Some(r.longlong()?);
        }
        if on(5) {
            p.kind = Some(r.shortstr()?);
        }
        if on(4) {
            p.user_id = Some(r.shortstr()?);
        }
        if on(3) {
            p.app_id = Some(r.shortstr()?);
        }
        if on(2) {
            p.cluster_id = Some(r.shortstr()?);
        }
        Ok(Self {
            class,
            body_size,
            properties: p,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let p = &self.properties;
        let mut flags = 0u16;
        let mut body = Writer::default();
        if let Some(v) = &p.content_type {
            flags |= 1 << 15;
            body.shortstr(v);
        }
        if let Some(v) = &p.content_encoding {
            flags |= 1 << 14;
            body.shortstr(v);
        }
        if let Some(v) = &p.headers {
            flags |= 1 << 13;
            body.table(v);
        }
        if let Some(v) = p.delivery_mode {
            flags |= 1 << 12;
            body.octet(v);
        }
        if let Some(v) = p.priority {
            flags |= 1 << 11;
            body.octet(v);
        }
        if let Some(v) = &p.correlation_id {
            flags |= 1 << 10;
            body.shortstr(v);
        }
        if let Some(v) = &p.reply_to {
            flags |= 1 << 9;
            body.shortstr(v);
        }
        if let Some(v) = &p.expiration {
            flags |= 1 << 8;
            body.shortstr(v);
        }
        if let Some(v) = &p.message_id {
            flags |= 1 << 7;
            body.shortstr(v);
        }
        if let Some(v) = p.timestamp {
            flags |= 1 << 6;
            body.longlong(v);
        }
        if let Some(v) = &p.kind {
            flags |= 1 << 5;
            body.shortstr(v);
        }
        if let Some(v) = &p.user_id {
            flags |= 1 << 4;
            body.shortstr(v);
        }
        if let Some(v) = &p.app_id {
            flags |= 1 << 3;
            body.shortstr(v);
        }
        if let Some(v) = &p.cluster_id {
            flags |= 1 << 2;
            body.shortstr(v);
        }
        let mut w = Writer::default();
        w.short(self.class)
            .short(0)
            .longlong(self.body_size)
            .short(flags);
        w.buf.extend_from_slice(&body.buf);
        w.buf
    }
}

/// The methods a client sends that the gateway understands. Anything else is [`Method::Other`] (class and method id),
/// which the connection answers with `540 NOT_IMPLEMENTED` or `503 COMMAND_INVALID`.
#[derive(Debug, Clone, PartialEq)]
pub enum Method {
    ConnectionStartOk {
        client_properties: Table,
        mechanism: String,
        response: Vec<u8>,
    },
    ConnectionSecureOk,
    ConnectionTuneOk {
        channel_max: u16,
        frame_max: u32,
        heartbeat: u16,
    },
    ConnectionOpen {
        vhost: String,
    },
    ConnectionClose {
        code: u16,
        text: String,
    },
    ConnectionCloseOk,
    ConnectionBlocked,
    ConnectionUnblocked,
    ChannelOpen,
    ChannelFlow {
        active: bool,
    },
    ChannelFlowOk,
    ChannelClose {
        code: u16,
        text: String,
    },
    ChannelCloseOk,
    ExchangeDeclare {
        exchange: String,
        kind: String,
        passive: bool,
        durable: bool,
        auto_delete: bool,
        internal: bool,
        no_wait: bool,
        arguments: Table,
    },
    ExchangeDelete {
        exchange: String,
        if_unused: bool,
        no_wait: bool,
    },
    ExchangeBind {
        destination: String,
        source: String,
        routing_key: String,
        no_wait: bool,
        arguments: Table,
    },
    ExchangeUnbind {
        destination: String,
        source: String,
        routing_key: String,
        no_wait: bool,
        arguments: Table,
    },
    QueueDeclare {
        queue: String,
        passive: bool,
        durable: bool,
        exclusive: bool,
        auto_delete: bool,
        no_wait: bool,
        arguments: Table,
    },
    QueueBind {
        queue: String,
        exchange: String,
        routing_key: String,
        no_wait: bool,
        arguments: Table,
    },
    QueuePurge {
        queue: String,
        no_wait: bool,
    },
    QueueDelete {
        queue: String,
        if_unused: bool,
        if_empty: bool,
        no_wait: bool,
    },
    QueueUnbind {
        queue: String,
        exchange: String,
        routing_key: String,
        arguments: Table,
    },
    BasicQos {
        prefetch_size: u32,
        prefetch_count: u16,
        global: bool,
    },
    BasicConsume {
        queue: String,
        consumer_tag: String,
        no_local: bool,
        no_ack: bool,
        exclusive: bool,
        no_wait: bool,
        arguments: Table,
    },
    BasicCancel {
        consumer_tag: String,
        no_wait: bool,
    },
    BasicPublish {
        exchange: String,
        routing_key: String,
        mandatory: bool,
        immediate: bool,
    },
    BasicGet {
        queue: String,
        no_ack: bool,
    },
    BasicAck {
        delivery_tag: u64,
        multiple: bool,
    },
    BasicReject {
        delivery_tag: u64,
        requeue: bool,
    },
    BasicNack {
        delivery_tag: u64,
        multiple: bool,
        requeue: bool,
    },
    BasicRecover {
        requeue: bool,
        reply: bool,
    },
    ConfirmSelect {
        no_wait: bool,
    },
    TxSelect,
    TxCommit,
    TxRollback,
    Other {
        class: u16,
        method: u16,
    },
}

impl Method {
    pub fn decode(payload: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(payload);
        let class = r.short()?;
        let method = r.short()?;
        Ok(match (class, method) {
            (10, 11) => Method::ConnectionStartOk {
                client_properties: r.table()?,
                mechanism: r.shortstr()?,
                response: r.longstr()?,
                // The locale follows and is ignored.
            },
            (10, 21) => Method::ConnectionSecureOk,
            (10, 31) => Method::ConnectionTuneOk {
                channel_max: r.short()?,
                frame_max: r.long()?,
                heartbeat: r.short()?,
            },
            (10, 40) => Method::ConnectionOpen {
                vhost: r.shortstr()?,
            },
            (10, 50) => Method::ConnectionClose {
                code: r.short()?,
                text: r.shortstr()?,
            },
            (10, 51) => Method::ConnectionCloseOk,
            (10, 60) => Method::ConnectionBlocked,
            (10, 61) => Method::ConnectionUnblocked,
            (20, 10) => Method::ChannelOpen,
            (20, 20) => Method::ChannelFlow { active: r.bit()? },
            (20, 21) => Method::ChannelFlowOk,
            (20, 40) => Method::ChannelClose {
                code: r.short()?,
                text: r.shortstr()?,
            },
            (20, 41) => Method::ChannelCloseOk,
            (40, 10) => {
                let _ticket = r.short()?;
                Method::ExchangeDeclare {
                    exchange: r.shortstr()?,
                    kind: r.shortstr()?,
                    passive: r.bit()?,
                    durable: r.bit()?,
                    auto_delete: r.bit()?,
                    internal: r.bit()?,
                    no_wait: r.bit()?,
                    arguments: r.table()?,
                }
            }
            (40, 20) => {
                let _ticket = r.short()?;
                Method::ExchangeDelete {
                    exchange: r.shortstr()?,
                    if_unused: r.bit()?,
                    no_wait: r.bit()?,
                }
            }
            (40, 30) | (40, 40) => {
                let _ticket = r.short()?;
                let (destination, source, routing_key, no_wait, arguments) = (
                    r.shortstr()?,
                    r.shortstr()?,
                    r.shortstr()?,
                    r.bit()?,
                    r.table()?,
                );
                if method == 30 {
                    Method::ExchangeBind {
                        destination,
                        source,
                        routing_key,
                        no_wait,
                        arguments,
                    }
                } else {
                    Method::ExchangeUnbind {
                        destination,
                        source,
                        routing_key,
                        no_wait,
                        arguments,
                    }
                }
            }
            (50, 10) => {
                let _ticket = r.short()?;
                Method::QueueDeclare {
                    queue: r.shortstr()?,
                    passive: r.bit()?,
                    durable: r.bit()?,
                    exclusive: r.bit()?,
                    auto_delete: r.bit()?,
                    no_wait: r.bit()?,
                    arguments: r.table()?,
                }
            }
            (50, 20) => {
                let _ticket = r.short()?;
                Method::QueueBind {
                    queue: r.shortstr()?,
                    exchange: r.shortstr()?,
                    routing_key: r.shortstr()?,
                    no_wait: r.bit()?,
                    arguments: r.table()?,
                }
            }
            (50, 30) => {
                let _ticket = r.short()?;
                Method::QueuePurge {
                    queue: r.shortstr()?,
                    no_wait: r.bit()?,
                }
            }
            (50, 40) => {
                let _ticket = r.short()?;
                Method::QueueDelete {
                    queue: r.shortstr()?,
                    if_unused: r.bit()?,
                    if_empty: r.bit()?,
                    no_wait: r.bit()?,
                }
            }
            (50, 50) => {
                let _ticket = r.short()?;
                Method::QueueUnbind {
                    queue: r.shortstr()?,
                    exchange: r.shortstr()?,
                    routing_key: r.shortstr()?,
                    arguments: r.table()?,
                }
            }
            (60, 10) => Method::BasicQos {
                prefetch_size: r.long()?,
                prefetch_count: r.short()?,
                global: r.bit()?,
            },
            (60, 20) => {
                let _ticket = r.short()?;
                Method::BasicConsume {
                    queue: r.shortstr()?,
                    consumer_tag: r.shortstr()?,
                    no_local: r.bit()?,
                    no_ack: r.bit()?,
                    exclusive: r.bit()?,
                    no_wait: r.bit()?,
                    arguments: r.table()?,
                }
            }
            (60, 30) => Method::BasicCancel {
                consumer_tag: r.shortstr()?,
                no_wait: r.bit()?,
            },
            (60, 40) => {
                let _ticket = r.short()?;
                Method::BasicPublish {
                    exchange: r.shortstr()?,
                    routing_key: r.shortstr()?,
                    mandatory: r.bit()?,
                    immediate: r.bit()?,
                }
            }
            (60, 70) => {
                let _ticket = r.short()?;
                Method::BasicGet {
                    queue: r.shortstr()?,
                    no_ack: r.bit()?,
                }
            }
            (60, 80) => Method::BasicAck {
                delivery_tag: r.longlong()?,
                multiple: r.bit()?,
            },
            (60, 90) => Method::BasicReject {
                delivery_tag: r.longlong()?,
                requeue: r.bit()?,
            },
            (60, 100) => Method::BasicRecover {
                requeue: r.bit()?,
                reply: false,
            },
            (60, 110) => Method::BasicRecover {
                requeue: r.bit()?,
                reply: true,
            },
            (60, 120) => Method::BasicNack {
                delivery_tag: r.longlong()?,
                multiple: r.bit()?,
                requeue: r.bit()?,
            },
            (85, 10) => Method::ConfirmSelect { no_wait: r.bit()? },
            (90, 10) => Method::TxSelect,
            (90, 20) => Method::TxCommit,
            (90, 30) => Method::TxRollback,
            _ => Method::Other { class, method },
        })
    }
}

/// The methods the gateway sends, built on demand.
pub mod out {
    use super::{Table, Writer};

    pub fn connection_start(server_properties: &Table) -> Writer {
        let mut w = Writer::method(10, 10);
        w.octet(0).octet(9).table(server_properties);
        w.longstr(b"PLAIN AMQPLAIN").longstr(b"en_US");
        w
    }

    pub fn connection_tune(channel_max: u16, frame_max: u32, heartbeat: u16) -> Writer {
        let mut w = Writer::method(10, 30);
        w.short(channel_max).long(frame_max).short(heartbeat);
        w
    }

    pub fn connection_open_ok() -> Writer {
        let mut w = Writer::method(10, 41);
        w.shortstr("");
        w
    }

    pub fn close(class: u16, code: u16, text: &str, failing: (u16, u16)) -> Writer {
        // `class` is 10 (connection) or 20 (channel); the close method id is 50 or 40.
        let method = if class == 10 { 50 } else { 40 };
        let mut w = Writer::method(class, method);
        w.short(code)
            .shortstr(text)
            .short(failing.0)
            .short(failing.1);
        w
    }

    pub fn close_ok(class: u16) -> Writer {
        Writer::method(class, if class == 10 { 51 } else { 41 })
    }

    pub fn channel_open_ok() -> Writer {
        let mut w = Writer::method(20, 11);
        w.longstr(b"");
        w
    }

    pub fn channel_flow_ok(active: bool) -> Writer {
        let mut w = Writer::method(20, 21);
        w.bit(active);
        w
    }

    pub fn queue_declare_ok(queue: &str, messages: u32, consumers: u32) -> Writer {
        let mut w = Writer::method(50, 11);
        w.shortstr(queue).long(messages).long(consumers);
        w
    }

    pub fn count_ok(class: u16, method: u16, messages: u32) -> Writer {
        let mut w = Writer::method(class, method);
        w.long(messages);
        w
    }

    pub fn basic_consume_ok(tag: &str) -> Writer {
        let mut w = Writer::method(60, 21);
        w.shortstr(tag);
        w
    }

    pub fn basic_cancel(tag: &str) -> Writer {
        let mut w = Writer::method(60, 30);
        w.shortstr(tag).bit(true);
        w
    }

    pub fn basic_cancel_ok(tag: &str) -> Writer {
        let mut w = Writer::method(60, 31);
        w.shortstr(tag);
        w
    }

    pub fn basic_deliver(
        consumer_tag: &str,
        delivery_tag: u64,
        redelivered: bool,
        exchange: &str,
        routing_key: &str,
    ) -> Writer {
        let mut w = Writer::method(60, 60);
        w.shortstr(consumer_tag)
            .longlong(delivery_tag)
            .bit(redelivered)
            .shortstr(exchange)
            .shortstr(routing_key);
        w
    }

    pub fn basic_get_ok(
        delivery_tag: u64,
        redelivered: bool,
        exchange: &str,
        routing_key: &str,
        message_count: u32,
    ) -> Writer {
        let mut w = Writer::method(60, 71);
        w.longlong(delivery_tag)
            .bit(redelivered)
            .shortstr(exchange)
            .shortstr(routing_key)
            .long(message_count);
        w
    }

    pub fn basic_get_empty() -> Writer {
        let mut w = Writer::method(60, 72);
        w.shortstr("");
        w
    }

    pub fn basic_return(code: u16, text: &str, exchange: &str, routing_key: &str) -> Writer {
        let mut w = Writer::method(60, 50);
        w.short(code)
            .shortstr(text)
            .shortstr(exchange)
            .shortstr(routing_key);
        w
    }

    pub fn basic_ack(delivery_tag: u64, multiple: bool) -> Writer {
        let mut w = Writer::method(60, 80);
        w.longlong(delivery_tag).bit(multiple);
        w
    }

    pub fn basic_nack(delivery_tag: u64, multiple: bool) -> Writer {
        let mut w = Writer::method(60, 120);
        w.longlong(delivery_tag).bit(multiple).bit(false);
        w
    }
}

#[cfg(test)]
mod tests;
