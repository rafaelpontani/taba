//! Stream topics (doc 53): create a stream, publish records (one, a JSON batch, or RecordBatch v2 bytes with an
//! idempotent producer), read a partition by offset, read as a member of a consumer group and commit, move a group,
//! and list the partitions. Nothing here changes the queue and distributor calls: these are new calls next to them.

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{bad_response, segment, BatchResult, Call, Client, Error, Topic, LONG_POLL_SLACK};
use crate::base64;
use crate::json::{self, Fields};

/// The media type of RecordBatch v2 bytes, in a publication and in a read.
pub const BATCH_MEDIA_TYPE: &str = "application/vnd.taba.batch";

/// The record header that keeps a content type other than JSON (names starting with `taba.` are reserved).
pub const CONTENT_TYPE_HEADER: &str = "taba.content-type";

/// `POST /topics` with `type: "stream"`: only what was filled in is sent.
#[derive(Debug, Clone, Default)]
pub struct StreamRequest {
    pub name: String,
    /// 1 to 1000; `None` is the server's `stream.partitions.default` (1).
    pub partitions: Option<u32>,
    /// Seconds a record is kept.
    pub ttl: Option<u64>,
    /// The size kept per partition.
    pub max_bytes: Option<u64>,
    pub max_message_bytes: Option<u64>,
    pub tags: Vec<(String, String)>,
}

impl StreamRequest {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    pub fn to_json(&self) -> String {
        let mut fields = vec![format!("\"name\":{}", json::quote(&self.name))];
        self.push_fields(&mut fields);
        format!("{{{}}}", fields.join(","))
    }

    /// The body of `PUT /topics/{topic}`: the same fields without `name` (it goes in the path).
    pub fn to_put_json(&self) -> String {
        let mut fields = Vec::new();
        self.push_fields(&mut fields);
        format!("{{{}}}", fields.join(","))
    }

    fn push_fields(&self, fields: &mut Vec<String>) {
        fields.push("\"type\":\"stream\"".to_owned());
        if let Some(v) = self.partitions {
            fields.push(format!("\"partitions\":{v}"));
        }
        if let Some(v) = self.ttl {
            fields.push(format!("\"ttl\":{v}"));
        }
        if let Some(v) = self.max_bytes {
            fields.push(format!("\"maxBytes\":{v}"));
        }
        if let Some(v) = self.max_message_bytes {
            fields.push(format!("\"maxMessageBytes\":{v}"));
        }
        if !self.tags.is_empty() {
            fields.push(format!("\"tags\":{}", super::json_map(&self.tags)));
        }
    }
}

/// How long a publication waits (D299).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Acks {
    /// `write.quorum` owners have the batch (the server default).
    #[default]
    Quorum,
    /// The primary wrote it.
    Leader,
    /// The answer comes before writing; no offsets.
    None,
}

impl Acks {
    pub fn as_str(self) -> &'static str {
        match self {
            Acks::Quorum => "quorum",
            Acks::Leader => "leader",
            Acks::None => "none",
        }
    }
}

/// A record to publish: the body, its key (`group_id`, which chooses the partition), its headers and, optionally, the
/// partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub body: Vec<u8>,
    /// `None`: `application/json`.
    pub content_type: Option<String>,
    /// The key: records of one key keep their order inside their partition.
    pub group_id: Option<String>,
    pub headers: Vec<(String, String)>,
    /// Overrides the partition of the key.
    pub partition: Option<u32>,
}

impl Record {
    pub fn new(body: impl Into<Vec<u8>>) -> Self {
        Self {
            body: body.into(),
            content_type: None,
            group_id: None,
            headers: Vec::new(),
            partition: None,
        }
    }

    /// A text (`text/plain; charset=utf-8`).
    pub fn text(text: &str) -> Self {
        Self::new(text.as_bytes()).content_type("text/plain; charset=utf-8")
    }

    pub fn content_type(mut self, content_type: &str) -> Self {
        self.content_type = Some(content_type.to_owned());
        self
    }

    pub fn group_id(mut self, key: &str) -> Self {
        self.group_id = Some(key.to_owned());
        self
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn partition(mut self, partition: u32) -> Self {
        self.partition = Some(partition);
        self
    }

    fn headers_json(&self) -> String {
        super::json_map(&self.headers)
    }

    pub(super) fn to_json(&self) -> String {
        let mut out = format!(
            "{{\"body\":\"{}\",\"bodyEncoding\":\"base64\"",
            base64::encode(&self.body)
        );
        if let Some(ct) = &self.content_type {
            out.push_str(&format!(",\"contentType\":{}", json::quote(ct)));
        }
        if let Some(key) = &self.group_id {
            out.push_str(&format!(",\"groupId\":{}", json::quote(key)));
        }
        if !self.headers.is_empty() {
            out.push_str(&format!(",\"headers\":{}", self.headers_json()));
        }
        if let Some(p) = self.partition {
            out.push_str(&format!(",\"partition\":{p}"));
        }
        out.push('}');
        out
    }
}

/// The answer of a publication to a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Produced {
    /// `201` written, `200` a batch an idempotent producer had already sent, `202` with `Acks::None`.
    pub status: u16,
    pub partition: u32,
    /// One record of the JSON API: its id.
    pub id: Option<String>,
    /// One record of the JSON API: its offset.
    pub offset: Option<u64>,
    /// RecordBatch bytes: the first and last offset of each batch.
    pub offsets: Vec<(u64, u64)>,
    pub duplicate: bool,
    pub raw: String,
}

impl Produced {
    fn parse(status: u16, raw: &str) -> Result<Self, Error> {
        let f = Fields::parse(raw).map_err(|e| bad_response("publication", e))?;
        let mut offsets = Vec::new();
        if let Some(list) = f.raw("offsets") {
            for item in json::array_items(list).map_err(|e| bad_response("offsets", e))? {
                let o = Fields::parse(item).map_err(|e| bad_response("offsets", e))?;
                offsets.push((
                    o.unsigned("base").unwrap_or(0),
                    o.unsigned("last").unwrap_or(0),
                ));
            }
        }
        Ok(Self {
            status,
            partition: f
                .unsigned("partition")
                .and_then(|p| u32::try_from(p).ok())
                .unwrap_or(0),
            id: f.string("id"),
            offset: f.unsigned("offset"),
            offsets,
            duplicate: f.boolean("duplicate").unwrap_or(false),
            raw: raw.to_owned(),
        })
    }
}

/// A record as a read delivers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamMessage {
    pub id: String,
    pub body: Vec<u8>,
    pub content_type: String,
    pub partition: u32,
    pub offset: u64,
    pub group_id: Option<String>,
    pub headers: Vec<(String, Option<String>)>,
    pub published_at: String,
    /// Only when read by a consumer group: commits this record and every one before it in its partition.
    pub receipt_token: Option<String>,
    pub raw: String,
}

impl StreamMessage {
    pub fn parse(raw: &str) -> Result<Self, Error> {
        let message = super::Message::parse(raw)?;
        let f = Fields::parse(raw).map_err(|e| bad_response("record", e))?;
        let mut headers = Vec::new();
        if let Some(map) = f.raw("headers") {
            for (name, value) in json::object_fields(map).map_err(|e| bad_response("headers", e))? {
                let value = if value == "null" {
                    None
                } else {
                    Some(json::decode_string(value).map_err(|e| bad_response("headers", e))?)
                };
                headers.push((name, value));
            }
        }
        Ok(Self {
            id: message.id,
            body: message.body,
            content_type: message.content_type,
            partition: f
                .unsigned("partition")
                .and_then(|p| u32::try_from(p).ok())
                .unwrap_or(0),
            offset: f.unsigned("offset").unwrap_or(0),
            group_id: message.group_id,
            headers,
            published_at: message.published_at,
            receipt_token: f.string("receiptToken"),
            raw: raw.to_owned(),
        })
    }

    /// The value of a header, if the record has it.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.as_deref())
    }
}

/// Where a read starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartAt {
    Offset(u64),
    Earliest,
    Latest,
    /// An RFC 3339 instant: the first record published at it or after.
    Time(String),
}

/// `GET /topics/{topic}/messages?partition=&offset=`: a plain read, which moves nothing.
#[derive(Debug, Clone, Default)]
pub struct ReadOptions {
    /// Required when the stream has more than one partition.
    pub partition: Option<u32>,
    /// `None`: the server's default (`latest`).
    pub start: Option<StartAt>,
    pub max_messages: Option<u32>,
    pub wait_time: Option<u32>,
}

/// One page of a plain read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamPage {
    pub messages: Vec<StreamMessage>,
    pub partition: u32,
    /// Where the next read of this partition starts.
    pub next_offset: u64,
    pub raw: String,
}

/// `GET /topics/{topic}/messages?consumerGroup=&consumerId=`: a read as a member of a consumer group.
#[derive(Debug, Clone, Default)]
pub struct GroupOptions {
    pub consumer_group: String,
    pub consumer_id: String,
    /// Where a group with no committed offset starts: `earliest` or `latest` (the server's default).
    pub auto_offset_reset: Option<String>,
    /// Commits what each read delivered.
    pub auto_commit: bool,
    pub max_messages: Option<u32>,
    pub wait_time: Option<u32>,
}

/// One page of a group read: the records and the partitions this member holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupPage {
    pub messages: Vec<StreamMessage>,
    pub partitions: Vec<u32>,
    pub raw: String,
}

/// A partition of `GET /topics/{topic}/partitions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionInfo {
    pub partition: u32,
    pub primary: Option<String>,
    pub replicas: Vec<String>,
    pub start_offset: Option<u64>,
    pub end_offset: Option<u64>,
    /// Per group: its committed offset and its lag.
    pub groups: Vec<(String, u64, u64)>,
}

/// Where `reset_offsets` moves a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetTo {
    Earliest,
    Latest,
    /// An RFC 3339 instant.
    Time(String),
    /// An offset per partition.
    Offsets(Vec<(u32, u64)>),
}

fn unsigned_list(raw: &str) -> Vec<u32> {
    json::array_items(raw)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.trim().parse().ok())
        .collect()
}

fn string_list(raw: &str) -> Vec<String> {
    json::array_items(raw)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| json::decode_string(v).ok())
        .collect()
}

fn parse_messages(raw: Option<&str>) -> Result<Vec<StreamMessage>, Error> {
    json::array_items(raw.unwrap_or("[]"))
        .map_err(|e| bad_response("messages", e))?
        .into_iter()
        .map(StreamMessage::parse)
        .collect()
}

impl Client {
    /// `POST /topics` with `type: "stream"`. A stream that already exists (after a `503`) is read back.
    pub fn create_stream(&self, request: &StreamRequest) -> Result<Topic, Error> {
        let mut call = Call::new("POST", "/topics").json_body(request.to_json());
        call.recover = vec![(409, "topic.already-exists")];
        let reply = self.call(&call)?;
        if reply.recovered {
            return self.get_topic(&request.name);
        }
        Topic::parse(&reply.text())
    }

    /// `PATCH /topics/{topic}` with `partitions`: the number only goes up.
    pub fn add_partitions(&self, topic: &str, partitions: u32) -> Result<Topic, Error> {
        let call = Call::new("PATCH", format!("/topics/{}", segment(topic)))
            .json_body(format!("{{\"partitions\":{partitions}}}"));
        Topic::parse(&self.call(&call)?.text())
    }

    /// The number of partitions of a stream (`GET /topics/{topic}`).
    pub fn stream_partitions(&self, topic: &str) -> Result<u32, Error> {
        let topic = self.get_topic(topic)?;
        let f = Fields::parse(&topic.raw).map_err(|e| bad_response("topic", e))?;
        f.unsigned("partitions")
            .and_then(|p| u32::try_from(p).ok())
            .ok_or_else(|| Error::client("client.invalid-response", "the topic is not a stream"))
    }

    /// `POST /topics/{topic}/messages`: one record.
    pub fn publish_record(
        &self,
        topic: &str,
        record: &Record,
        acks: Acks,
    ) -> Result<Produced, Error> {
        let mut call = Call::new("POST", format!("/topics/{}/messages", segment(topic)));
        call.body = record.body.clone();
        call.content_type = Some(
            record
                .content_type
                .clone()
                .unwrap_or_else(|| "application/json".to_owned()),
        );
        if let Some(key) = &record.group_id {
            call = call.query("groupId", key);
        }
        if !record.headers.is_empty() {
            call = call.query("headers", record.headers_json());
        }
        if let Some(p) = record.partition {
            call = call.query("partition", p);
        }
        if acks != Acks::Quorum {
            call = call.query("acks", acks.as_str());
        }
        let reply = self.call(&call)?;
        Produced::parse(reply.status, &reply.text())
    }

    /// `POST /topics/{topic}/messages/batch`: many records in one request; the server groups them per partition.
    /// Each item is answered on its own (`partition` and `offset` are in `BatchResult::raw`).
    pub fn publish_records(
        &self,
        topic: &str,
        records: &[Record],
        acks: Acks,
    ) -> Result<Vec<BatchResult>, Error> {
        let items: Vec<String> = records.iter().map(Record::to_json).collect();
        let mut call = Call::new("POST", format!("/topics/{}/messages/batch", segment(topic)))
            .json_body(format!("{{\"messages\":[{}]}}", items.join(",")));
        if acks != Acks::Quorum {
            call = call.query("acks", acks.as_str());
        }
        BatchResult::parse_all(&self.call(&call)?.text())
    }

    /// `POST /topics/{topic}/messages` with RecordBatch v2 bytes (`application/vnd.taba.batch`), the fast path. The
    /// records go in one batch, to `partition` (else the partition of the first record's key). A retry of a batch with
    /// a producer is safe; without one, a network failure is not retried (it could duplicate).
    pub fn publish_batch_bytes(
        &self,
        topic: &str,
        partition: Option<u32>,
        bytes: Vec<u8>,
        acks: Acks,
        idempotent: bool,
    ) -> Result<Produced, Error> {
        let mut call = Call::new("POST", format!("/topics/{}/messages", segment(topic)));
        call.body = bytes;
        call.content_type = Some(BATCH_MEDIA_TYPE.to_owned());
        if let Some(p) = partition {
            call = call.query("partition", p);
        }
        if acks != Acks::Quorum {
            call = call.query("acks", acks.as_str());
        }
        call.retry_gateway = idempotent;
        let reply = self.call(&call)?;
        Produced::parse(reply.status, &reply.text())
    }

    /// `POST /topics/{topic}/producers`, then a producer that numbers its batches per partition (D298).
    pub fn idempotent_producer(&self, topic: &str) -> Result<IdempotentProducer, Error> {
        let partitions = self.stream_partitions(topic)?;
        let call = Call::new("POST", format!("/topics/{}/producers", segment(topic)));
        let raw = self.call(&call)?.text();
        let f = Fields::parse(&raw).map_err(|e| bad_response("producer", e))?;
        let id = f
            .raw("producerId")
            .and_then(|v| v.trim().parse::<i64>().ok())
            .ok_or_else(|| Error::client("client.invalid-response", "no producerId"))?;
        let epoch = f
            .raw("producerEpoch")
            .and_then(|v| v.trim().parse::<i16>().ok())
            .unwrap_or(0);
        Ok(IdempotentProducer {
            topic: topic.to_owned(),
            id,
            epoch,
            partitions,
            sequences: HashMap::new(),
            next: 0,
        })
    }

    /// A plain read of one partition: moves nothing.
    pub fn read_partition(&self, topic: &str, options: &ReadOptions) -> Result<StreamPage, Error> {
        let mut call = Call::new("GET", format!("/topics/{}/messages", segment(topic)));
        if let Some(p) = options.partition {
            call = call.query("partition", p);
        }
        match &options.start {
            None => {}
            Some(StartAt::Offset(o)) => call = call.query("offset", o),
            Some(StartAt::Earliest) => call = call.query("from", "earliest"),
            Some(StartAt::Latest) => call = call.query("from", "latest"),
            Some(StartAt::Time(t)) => call = call.query("from", t),
        }
        if let Some(v) = options.max_messages {
            call = call.query("maxMessages", v);
        }
        if let Some(v) = options.wait_time {
            call = call.query("waitTime", v);
        }
        call.timeout =
            Some(Duration::from_secs(u64::from(options.wait_time.unwrap_or(0))) + LONG_POLL_SLACK);
        let raw = self.call(&call)?.text();
        let f = Fields::parse(&raw).map_err(|e| bad_response("read", e))?;
        Ok(StreamPage {
            messages: parse_messages(f.raw("messages"))?,
            partition: f
                .unsigned("partition")
                .and_then(|p| u32::try_from(p).ok())
                .unwrap_or(0),
            next_offset: f.unsigned("nextOffset").unwrap_or(0),
            raw,
        })
    }

    /// A read as a member of a consumer group: the member's partitions, from the group's position.
    pub fn consume_group(&self, topic: &str, options: &GroupOptions) -> Result<GroupPage, Error> {
        let mut call = Call::new("GET", format!("/topics/{}/messages", segment(topic)))
            .query("consumerGroup", &options.consumer_group)
            .query("consumerId", &options.consumer_id);
        if let Some(v) = &options.auto_offset_reset {
            call = call.query("autoOffsetReset", v);
        }
        if options.auto_commit {
            call = call.query("autoCommit", true);
        }
        if let Some(v) = options.max_messages {
            call = call.query("maxMessages", v);
        }
        if let Some(v) = options.wait_time {
            call = call.query("waitTime", v);
        }
        call.timeout =
            Some(Duration::from_secs(u64::from(options.wait_time.unwrap_or(0))) + LONG_POLL_SLACK);
        let raw = self.call(&call)?.text();
        let f = Fields::parse(&raw).map_err(|e| bad_response("read", e))?;
        Ok(GroupPage {
            messages: parse_messages(f.raw("messages"))?,
            partitions: f.raw("partitions").map(unsigned_list).unwrap_or_default(),
            raw,
        })
    }

    /// Commits the record and every one before it in its partition (the ack route of a queue, D309). A lease that
    /// ended answers `409 message.stale-receipt`.
    pub fn commit(&self, topic: &str, message: &StreamMessage) -> Result<(), Error> {
        let token = message.receipt_token.as_deref().ok_or_else(|| {
            Error::client(
                "client.invalid-argument",
                "the record was not read by a consumer group",
            )
        })?;
        self.ack(topic, &message.id, token)
    }

    /// Commits many records in one request (`POST /topics/{topic}/messages/ack`); each item is answered on its own.
    pub fn commit_batch(
        &self,
        topic: &str,
        messages: &[StreamMessage],
    ) -> Result<Vec<BatchResult>, Error> {
        let items: Vec<String> = messages
            .iter()
            .map(|m| {
                format!(
                    "{{\"id\":{},\"receiptToken\":{}}}",
                    json::quote(&m.id),
                    json::quote(m.receipt_token.as_deref().unwrap_or_default())
                )
            })
            .collect();
        let call = Call::new("POST", format!("/topics/{}/messages/ack", segment(topic)))
            .json_body(format!("{{\"messages\":[{}]}}", items.join(",")));
        BatchResult::parse_all(&self.call(&call)?.text())
    }

    /// `PUT /topics/{topic}/offsets` (`manage`): moves a group, also backwards, and ends its leases. Answers the new
    /// offset of each partition.
    pub fn reset_offsets(
        &self,
        topic: &str,
        consumer_group: &str,
        to: &ResetTo,
    ) -> Result<Vec<(u32, u64)>, Error> {
        let target = match to {
            ResetTo::Earliest => "\"to\":\"earliest\"".to_owned(),
            ResetTo::Latest => "\"to\":\"latest\"".to_owned(),
            ResetTo::Time(t) => format!("\"to\":{}", json::quote(t)),
            ResetTo::Offsets(list) => {
                let items: Vec<String> = list.iter().map(|(p, o)| format!("\"{p}\":{o}")).collect();
                format!("\"offsets\":{{{}}}", items.join(","))
            }
        };
        let call =
            Call::new("PUT", format!("/topics/{}/offsets", segment(topic))).json_body(format!(
                "{{\"consumerGroup\":{},{target}}}",
                json::quote(consumer_group)
            ));
        let raw = self.call(&call)?.text();
        let f = Fields::parse(&raw).map_err(|e| bad_response("offsets", e))?;
        let mut out = Vec::new();
        for (p, o) in json::object_fields(f.raw("offsets").unwrap_or("{}"))
            .map_err(|e| bad_response("offsets", e))?
        {
            if let (Ok(p), Ok(o)) = (p.parse::<u32>(), o.trim().parse::<u64>()) {
                out.push((p, o));
            }
        }
        Ok(out)
    }

    /// `DELETE /topics/{topic}/leases/{consumerId}`: the member leaves its group at once.
    pub fn leave_group(
        &self,
        topic: &str,
        consumer_group: &str,
        consumer_id: &str,
    ) -> Result<(), Error> {
        let call = Call::new(
            "DELETE",
            format!("/topics/{}/leases/{}", segment(topic), segment(consumer_id)),
        )
        .query("consumerGroup", consumer_group);
        self.call(&call).map(|_| ())
    }

    /// `GET /topics/{topic}/partitions`.
    pub fn partitions(&self, topic: &str) -> Result<Vec<PartitionInfo>, Error> {
        let raw = self
            .call(&Call::new(
                "GET",
                format!("/topics/{}/partitions", segment(topic)),
            ))?
            .text();
        let f = Fields::parse(&raw).map_err(|e| bad_response("partitions", e))?;
        let mut out = Vec::new();
        for item in json::array_items(f.raw("partitions").unwrap_or("[]"))
            .map_err(|e| bad_response("partitions", e))?
        {
            let p = Fields::parse(item).map_err(|e| bad_response("partitions", e))?;
            let mut groups = Vec::new();
            for (name, lag) in json::object_fields(p.raw("groups").unwrap_or("{}"))
                .map_err(|e| bad_response("groups", e))?
            {
                let g = Fields::parse(lag).map_err(|e| bad_response("groups", e))?;
                groups.push((
                    name,
                    g.unsigned("committed").unwrap_or(0),
                    g.unsigned("lag").unwrap_or(0),
                ));
            }
            out.push(PartitionInfo {
                partition: p
                    .unsigned("partition")
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0),
                primary: p.string("primary"),
                replicas: p.raw("replicas").map(string_list).unwrap_or_default(),
                start_offset: p.unsigned("startOffset"),
                end_offset: p.unsigned("endOffset"),
                groups,
            });
        }
        Ok(out)
    }
}

/// A producer whose batches the stream writes once even when they are sent again (D298). It numbers the records of
/// each partition from 0; it is not shared between threads (one sequence per partition).
#[derive(Debug, Clone)]
pub struct IdempotentProducer {
    topic: String,
    id: i64,
    epoch: i16,
    partitions: u32,
    sequences: HashMap<u32, i32>,
    /// The partition of the next record with no key and no partition (round robin).
    next: u32,
}

impl IdempotentProducer {
    pub fn producer_id(&self) -> i64 {
        self.id
    }

    /// The partition a record goes to: its own, else the one of its key (murmur2, as Kafka's Java client), else the
    /// next in turn.
    pub fn partition_of(&mut self, record: &Record) -> u32 {
        if let Some(p) = record.partition {
            return p;
        }
        if let Some(key) = &record.group_id {
            return partition_of(key.as_bytes(), self.partitions);
        }
        let p = self.next % self.partitions.max(1);
        self.next = self.next.wrapping_add(1);
        p
    }

    /// Publishes the records with `acks=quorum`, one batch per partition, and answers each batch in the order of its
    /// partition's first record. The sequence only moves when the batch was written, so a failed send can be repeated
    /// with the same records.
    pub fn send(&mut self, client: &Client, records: &[Record]) -> Result<Vec<Produced>, Error> {
        let mut order: Vec<u32> = Vec::new();
        let mut by_partition: HashMap<u32, Vec<&Record>> = HashMap::new();
        for record in records {
            let p = self.partition_of(record);
            if !by_partition.contains_key(&p) {
                order.push(p);
            }
            by_partition.entry(p).or_default().push(record);
        }
        let now = now_millis();
        let mut out = Vec::new();
        for p in order {
            let batch = &by_partition[&p];
            let sequence = *self.sequences.get(&p).unwrap_or(&0);
            let bytes = encode_batch(
                batch.iter().copied(),
                now,
                Some(BatchProducer {
                    id: self.id,
                    epoch: self.epoch,
                    base_sequence: sequence,
                }),
            );
            let produced =
                client.publish_batch_bytes(&self.topic, Some(p), bytes, Acks::Quorum, true)?;
            self.sequences.insert(
                p,
                sequence.wrapping_add(i32::try_from(batch.len()).unwrap_or(i32::MAX)),
            );
            out.push(produced);
        }
        Ok(out)
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// RecordBatch v2 and murmur2
// ---------------------------------------------------------------------------------------------

/// The idempotent producer written in a batch header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchProducer {
    pub id: i64,
    pub epoch: i16,
    pub base_sequence: i32,
}

const HEADER_LEN: usize = 61;

/// Encodes records as one Kafka RecordBatch v2 (no compression, base offset 0, leader epoch -1: the server sets both).
/// The key is the `group_id`, the value the body; a content type other than JSON goes in `taba.content-type`.
pub fn encode_batch<'a>(
    records: impl IntoIterator<Item = &'a Record>,
    timestamp: i64,
    producer: Option<BatchProducer>,
) -> Vec<u8> {
    let mut out = vec![0u8; HEADER_LEN];
    let mut record = Vec::new();
    let mut count: i32 = 0;
    for r in records {
        record.clear();
        record.push(0);
        write_varlong(&mut record, 0);
        write_varint(&mut record, count);
        write_bytes(&mut record, r.group_id.as_deref().map(str::as_bytes));
        write_bytes(&mut record, Some(&r.body));
        let content_type = r
            .content_type
            .as_deref()
            .filter(|ct| *ct != "application/json");
        let headers = r.headers.len() + usize::from(content_type.is_some());
        write_varint(&mut record, i32::try_from(headers).unwrap_or(i32::MAX));
        for (name, value) in &r.headers {
            write_bytes(&mut record, Some(name.as_bytes()));
            write_bytes(&mut record, Some(value.as_bytes()));
        }
        if let Some(ct) = content_type {
            write_bytes(&mut record, Some(CONTENT_TYPE_HEADER.as_bytes()));
            write_bytes(&mut record, Some(ct.as_bytes()));
        }
        write_varint(&mut out, i32::try_from(record.len()).unwrap_or(i32::MAX));
        out.extend_from_slice(&record);
        count += 1;
    }
    let producer = producer.unwrap_or(BatchProducer {
        id: -1,
        epoch: -1,
        base_sequence: -1,
    });
    let length = i32::try_from(out.len() - 12).unwrap_or(i32::MAX);
    out[8..12].copy_from_slice(&length.to_be_bytes());
    out[12..16].copy_from_slice(&(-1i32).to_be_bytes());
    out[16] = 2;
    out[21..23].copy_from_slice(&0i16.to_be_bytes());
    out[23..27].copy_from_slice(&(count - 1).max(0).to_be_bytes());
    out[27..35].copy_from_slice(&timestamp.to_be_bytes());
    out[35..43].copy_from_slice(&timestamp.to_be_bytes());
    out[43..51].copy_from_slice(&producer.id.to_be_bytes());
    out[51..53].copy_from_slice(&producer.epoch.to_be_bytes());
    out[53..57].copy_from_slice(&producer.base_sequence.to_be_bytes());
    out[57..61].copy_from_slice(&count.to_be_bytes());
    let crc = crc32c(&out[21..]);
    out[17..21].copy_from_slice(&crc.to_be_bytes());
    out
}

fn write_unsigned(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    write_unsigned(out, u64::from(((value << 1) ^ (value >> 31)) as u32));
}

fn write_varlong(out: &mut Vec<u8>, value: i64) {
    write_unsigned(out, ((value << 1) ^ (value >> 63)) as u64);
}

fn write_bytes(out: &mut Vec<u8>, bytes: Option<&[u8]>) {
    match bytes {
        None => write_varint(out, -1),
        Some(b) => {
            write_varint(out, i32::try_from(b.len()).unwrap_or(i32::MAX));
            out.extend_from_slice(b);
        }
    }
}

/// CRC-32C (Castagnoli), the checksum of a RecordBatch v2.
pub fn crc32c(data: &[u8]) -> u32 {
    const fn table() -> [u32; 256] {
        let mut table = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut crc = i as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0x82F6_3B78
                } else {
                    crc >> 1
                };
                bit += 1;
            }
            table[i] = crc;
            i += 1;
        }
        table
    }
    const TABLE: [u32; 256] = table();
    let mut crc = !0u32;
    for byte in data {
        crc = TABLE[((crc ^ u32::from(*byte)) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

/// Kafka's `Utils.murmur2`, the hash of the Java client's default partitioner (D288).
pub fn murmur2(data: &[u8]) -> i32 {
    const SEED: u32 = 0x9747_b28c;
    const M: u32 = 0x5bd1_e995;
    const R: u32 = 24;
    let mut h: u32 = SEED ^ (data.len() as u32);
    let whole = data.len() / 4 * 4;
    for chunk in data[..whole].chunks(4) {
        let mut k = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        k = k.wrapping_mul(M);
        k ^= k >> R;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M);
        h ^= k;
    }
    let tail = &data[whole..];
    if tail.len() >= 3 {
        h ^= u32::from(tail[2]) << 16;
    }
    if tail.len() >= 2 {
        h ^= u32::from(tail[1]) << 8;
    }
    if !tail.is_empty() {
        h ^= u32::from(tail[0]);
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h as i32
}

/// The partition of a key among `partitions`: `murmur2(key) & 0x7fffffff % partitions`, as the server computes it.
pub fn partition_of(key: &[u8], partitions: u32) -> u32 {
    ((murmur2(key) & 0x7fff_ffff) as u32) % partitions.max(1)
}

#[cfg(test)]
mod tests;
