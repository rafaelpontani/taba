//! The stream engine (doc 53): the partitions of the stream topics this node holds, as primary or as replica, each a
//! [`PartitionLog`] with the state that lives only in memory (the confirmed end, the replicas' progress, the
//! idempotent producers (which the log keeps) and, in `groups`, the leases and offsets of the consumer groups).
//!
//! - **Where a partition lives** is the ring's answer for the position `<topicId>:p:<n>` ([`Placement`]): the first
//!   owner is the primary, the next ones replicate. The engine never asks the network itself: a partition whose
//!   primary is another node goes through [`Remote`] (the cluster), the same call for a client publication, a batch
//!   and a distributor copy.
//! - **Publishing** ([`Streams::publish`]) appends on the primary, which gives the offsets and the leader epoch, and
//!   answers as `acks` asks: `quorum` waits until `write.quorum` owners (primary included) have the batch, `leader`
//!   only for the local write, `none` not even for that.
//! - **Reading** ([`Streams::read`]) only returns what the quorum confirmed (the *high watermark*), and can wait for it
//!   (long polling).
//! - The replicas **fetch** from the primary ([`Streams::serve_fetch`], [`Streams::apply_fetch`]); the offset a replica
//!   asks for is its confirmation and moves the confirmed end.

mod calls;
mod consume;
pub mod coordinated;
mod fetcher;
pub mod groups;
mod internal;
pub mod murmur;
mod takeover;
mod tier;
mod transactional;

pub use calls::{StreamCall, StreamReply};
pub use consume::{
    GroupReadReply, GroupReadRequest, OffsetMove, PartitionInfo, Reset, parse_receipt_token,
    receipt_token,
};
pub use groups::{Committed, GroupOffset, OffsetsVersion};
pub(crate) use internal::not_yet;
pub use internal::{INTERNAL_PARTITIONS, INTERNAL_TOPIC, internal_definition};
pub use tier::Tier;
pub use transactional::{Isolation, Marker};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::Duration;

use futures_util::future::BoxFuture;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::config::Config;
use crate::core::clock::Clock;
use crate::core::error::{ErrorCode, TabaError};
use crate::core::id;
use crate::core::ring;
use crate::core::topic::TopicDefinition;
use crate::storage::log::batch::{self, BatchHeader, Batches, NewRecord, Records};
use crate::storage::log::producers::{Aborted, ONCE, ProducerCheck, is_once};
use crate::storage::log::{CompactRules, LogConfig, LogError, PartitionLog};

use self::groups::Groups;

/// The reserved prefix of the record headers Taba writes itself (D292).
pub const RESERVED_HEADER_PREFIX: &str = "taba.";
/// The header that keeps a record's `contentType` when it is not the default.
pub const CONTENT_TYPE_HEADER: &str = "taba.content-type";
/// The default `contentType` of a record, the same as a queue message.
pub const DEFAULT_CONTENT_TYPE: &str = crate::core::content::DEFAULT_CONTENT_TYPE;
/// The media type of a body that is RecordBatch v2 bytes (STR-03).
pub const BATCH_MEDIA_TYPE: &str = "application/vnd.taba.batch";

/// The position of a partition on the ring (D306).
pub fn partition_position(topic_id: &str, partition: u32) -> u64 {
    ring::position(format!("{topic_id}:p:{partition}").as_bytes())
}

/// Who holds each partition: the ring of the member table.
pub trait Placement: Send + Sync + 'static {
    /// The owners of the position, primary first; empty while the node has no table.
    fn owners(&self, position: u64) -> Vec<String>;
    /// The epoch of the ring (the member table's version): a new primary starts its epoch with it.
    fn epoch(&self) -> u64;
    /// `write.quorum`.
    fn quorum(&self) -> usize;
    /// Every member of the table (a takeover asks them all where the partition is).
    fn members(&self) -> Vec<String>;
}

/// A node that is alone: it owns every partition.
pub struct LocalPlacement {
    pub node_id: String,
}

impl Placement for LocalPlacement {
    fn owners(&self, _position: u64) -> Vec<String> {
        vec![self.node_id.clone()]
    }

    fn epoch(&self) -> u64 {
        1
    }

    fn quorum(&self) -> usize {
        1
    }

    fn members(&self) -> Vec<String> {
        vec![self.node_id.clone()]
    }
}

/// The calls to another node's stream engine (the cluster port): the node runs [`Streams::handle`] with the call.
pub trait Remote: Send + Sync + 'static {
    fn call(&self, node: String, call: StreamCall)
    -> BoxFuture<'_, Result<StreamReply, TabaError>>;
    /// A replica's fetch to the primary `node` ([`Streams::serve_fetch_request`] there).
    fn fetch(
        &self,
        node: String,
        request: FetchRequest,
    ) -> BoxFuture<'_, Result<FetchReply, TabaError>>;
}

/// How long a publication waits for the replicas (`acks`, D299).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Acks {
    /// `write.quorum` owners have the batch (the default).
    #[default]
    Quorum,
    /// The primary wrote it.
    Leader,
    /// The node accepted it.
    None,
}

impl Acks {
    pub fn parse(value: Option<&str>) -> Result<Self, TabaError> {
        match value {
            None | Some("quorum") => Ok(Acks::Quorum),
            Some("leader") => Ok(Acks::Leader),
            Some("none") => Ok(Acks::None),
            Some(_) => Err(TabaError::new(
                ErrorCode::ValidationFailed,
                "Use `quorum`, `leader` or `none`.",
            )
            .with_detail(
                "query.acks",
                ErrorCode::ValidationFailed,
                "Use `quorum`, `leader` or `none`.",
            )),
        }
    }
}

/// A publication on one partition, as the primary receives it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProduceRequest {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    /// RecordBatch v2 bytes, one or more batches.
    #[serde(with = "serde_bytes_base64")]
    pub batches: Vec<u8>,
    pub acks: Acks,
    /// The stream is compacted: every record needs a key (D327).
    #[serde(default)]
    pub require_key: bool,
    /// The transaction of the batches that say they are of one (doc 55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transactional_id: Option<String>,
    /// The batch of a producer that writes only one may already be in the log, from this instant (ms) on: it is looked
    /// for before it is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub find_from_ms: Option<i64>,
}

/// Where the records went.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Produced {
    pub partition: u32,
    /// First and last offset of every batch, in order; empty with `acks=none`.
    pub offsets: Vec<(u64, u64)>,
    /// Timestamp (ms) of each batch's first record, in order.
    pub timestamps: Vec<i64>,
    /// The batch repeated one already written by the same producer (D298): the offsets are the original ones.
    pub duplicate: bool,
}

/// Where to start reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum Position {
    Offset(u64),
    Earliest,
    Latest,
    /// The first record at or after this instant (ms).
    Time(i64),
}

/// A read of one partition.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadRequest {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    pub position: Position,
    pub max_records: usize,
    pub max_bytes: usize,
    /// How long to wait for a record when there is none yet (ms).
    pub wait_ms: u64,
    #[serde(default)]
    pub isolation: Isolation,
    /// The batches as they are on disk, for a client that knows the transactions: with the markers and the aborted
    /// ones, which [`ReadReply::aborted`] lists.
    #[serde(default)]
    pub raw: bool,
}

/// What a read returned: whole batches as on disk (the records before the asked offset are skipped by whoever
/// decodes) and the limits of the log.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadReply {
    pub partition: u32,
    /// The first offset the reader wants (records below it in the first batch are not its).
    pub from: u64,
    #[serde(with = "serde_bytes_base64")]
    pub batches: Vec<u8>,
    /// The offset to read next.
    pub next_offset: u64,
    /// The first offset in the log.
    pub start_offset: u64,
    /// The confirmed end or, for a reader of committed records only, where the first open transaction begins.
    pub end_offset: u64,
    /// Only of a raw read: where the first open transaction begins, and the aborted ones among the batches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aborted: Vec<Aborted>,
}

impl ReadReply {
    /// The records of the reply from `from` on, up to `max` of them.
    pub fn records(&self, max: usize) -> Result<Vec<StreamRecord>, TabaError> {
        decode_records(self.partition, &self.batches, self.from, max)
    }
}

/// One record, decoded for the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamRecord {
    pub partition: u32,
    pub offset: u64,
    pub timestamp: i64,
    pub key: Option<Vec<u8>>,
    pub value: Vec<u8>,
    pub content_type: String,
    /// The record has no value: on a compacted stream it removes its key (D328).
    pub tombstone: bool,
    /// The headers without the reserved ones.
    pub headers: Vec<(String, Option<String>)>,
}

impl StreamRecord {
    /// The record's `id` (D291): derived, never stored.
    pub fn id(&self) -> String {
        id::record_id(
            u64::try_from(self.timestamp).unwrap_or(0),
            self.partition,
            self.offset,
        )
    }
}

/// Decodes the records of `bytes` (whole batches, without markers) from offset `from`, at most `max`.
pub fn decode_records(
    partition: u32,
    bytes: &[u8],
    from: u64,
    max: usize,
) -> Result<Vec<StreamRecord>, TabaError> {
    let mut out = Vec::new();
    for item in Batches::new(bytes) {
        let (header, bytes) = item.map_err(corrupt)?;
        for record in Records::of_batch(bytes) {
            let record = record.map_err(corrupt)?;
            let offset = header.base_offset as u64 + record.offset_delta as u64;
            if offset < from {
                continue;
            }
            if out.len() >= max {
                return Ok(out);
            }
            let mut content_type = DEFAULT_CONTENT_TYPE.to_owned();
            let mut headers = Vec::with_capacity(record.headers.len());
            for h in &record.headers {
                let key = String::from_utf8_lossy(h.key);
                if key == CONTENT_TYPE_HEADER {
                    if let Some(v) = h.value {
                        content_type = String::from_utf8_lossy(v).into_owned();
                    }
                    continue;
                }
                headers.push((
                    key.into_owned(),
                    h.value.map(|v| String::from_utf8_lossy(v).into_owned()),
                ));
            }
            out.push(StreamRecord {
                partition,
                offset,
                timestamp: header.record_timestamp(record.timestamp_delta),
                key: record.key.map(<[u8]>::to_vec),
                tombstone: record.value.is_none(),
                value: record.value.map(<[u8]>::to_vec).unwrap_or_default(),
                content_type,
                headers,
            });
        }
    }
    Ok(out)
}

fn corrupt(e: impl std::fmt::Display) -> TabaError {
    tracing::error!(error = %e, "a stored batch does not decode");
    TabaError::internal()
}

/// A record to publish from the JSON API (or a distributor copy).
#[derive(Debug, Clone, Default)]
pub struct JsonRecord {
    pub body: Vec<u8>,
    pub content_type: Option<String>,
    pub group_id: Option<String>,
    pub headers: Vec<(String, String)>,
    /// A record with no value, which removes its key from a compacted stream.
    pub tombstone: bool,
}

/// A record header as bytes: the name and the value (`None`: a header with no value).
type OwnedHeader = (Vec<u8>, Option<Vec<u8>>);

/// Encodes records of the JSON API into one batch: the key is the `groupId`, the value the body, the headers the
/// given ones plus the `contentType` when it is not the default.
pub fn encode_json_records(records: &[JsonRecord], timestamp: i64) -> Vec<u8> {
    encode_records(records, timestamp, None)
}

/// [`encode_json_records`] as the first batch of the idempotent producer `producer_id`: a partition writes it once.
pub fn encode_json_records_from(
    records: &[JsonRecord],
    timestamp: i64,
    producer_id: i64,
) -> Vec<u8> {
    let producer = batch::Producer {
        id: producer_id,
        epoch: 0,
        base_sequence: 0,
    };
    encode_records(records, timestamp, Some(producer))
}

fn encode_records(
    records: &[JsonRecord],
    timestamp: i64,
    producer: Option<batch::Producer>,
) -> Vec<u8> {
    let mut owned_headers: Vec<Vec<OwnedHeader>> = Vec::with_capacity(records.len());
    for r in records {
        let mut headers: Vec<OwnedHeader> = r
            .headers
            .iter()
            .map(|(k, v)| (k.as_bytes().to_vec(), Some(v.as_bytes().to_vec())))
            .collect();
        if let Some(ct) = &r.content_type
            && ct != DEFAULT_CONTENT_TYPE
        {
            headers.push((
                CONTENT_TYPE_HEADER.as_bytes().to_vec(),
                Some(ct.as_bytes().to_vec()),
            ));
        }
        owned_headers.push(headers);
    }
    let new: Vec<NewRecord<'_>> = records
        .iter()
        .zip(&owned_headers)
        .map(|(r, headers)| NewRecord {
            timestamp,
            key: r.group_id.as_deref().map(str::as_bytes),
            value: (!r.tombstone).then_some(r.body.as_slice()),
            headers: headers
                .iter()
                .map(|(k, v)| (k.as_slice(), v.as_deref()))
                .collect(),
        })
        .collect();
    batch::encode(&new, producer)
}

/// The record's checks shared with a queue message: the body against its `contentType`, the `groupId` and the size.
pub fn check_record(record: &JsonRecord, limit: u64) -> Result<(), TabaError> {
    let content_type = crate::core::content::ContentType::parse(
        record
            .content_type
            .as_deref()
            .unwrap_or(crate::core::content::DEFAULT_CONTENT_TYPE),
    )?;
    content_type.validate_body(&record.body)?;
    if let Some(group) = &record.group_id {
        crate::core::validation::message_key("groupId", group)?;
    }
    if record.body.len() as u64 > limit {
        return Err(TabaError::new(
            ErrorCode::MessageTooLarge,
            format!("The body exceeds the topic's limit of {limit} bytes."),
        ));
    }
    Ok(())
}

pub fn check_header_names<'a>(
    names: impl IntoIterator<Item = &'a String>,
) -> Result<(), TabaError> {
    for name in names {
        if name.is_empty() || name.starts_with(RESERVED_HEADER_PREFIX) {
            return Err(TabaError::new(
                ErrorCode::ValidationFailed,
                format!("A header name may not be empty or start with `{RESERVED_HEADER_PREFIX}`."),
            )
            .with_detail(
                "headers",
                ErrorCode::ValidationFailed,
                "Reserved or empty header name.",
            ));
        }
    }
    Ok(())
}

/// The engine's settings (the `stream.*` keys and the limits it shares with the queues).
#[derive(Debug, Clone)]
pub struct StreamRules {
    pub log: LogConfig,
    pub fetch_max_bytes: usize,
    pub fetch_wait: Duration,
    pub replica_lag_max: Duration,
    pub commit_timeout: Duration,
    pub retention_interval: Duration,
    pub flush_interval: Option<Duration>,
    pub lease_timeout: Duration,
    pub commit_interval: Duration,
    pub group_retention: Duration,
    /// `message.max-bytes` and `retention.ttl.default`: the defaults of `maxMessageBytes` and `ttl`.
    pub max_message_bytes_default: u64,
    pub ttl_default_secs: u64,
    /// `api.batch.max-bytes`: the largest batch body.
    pub max_batch_bytes: usize,
    /// `stream.compaction.interval` and what a pass is given.
    pub compaction_interval: Duration,
    pub compaction: CompactRules,
}

impl StreamRules {
    pub fn from_config(config: &Config) -> Self {
        let max_batch_bytes = usize::try_from(config.batch.max_bytes).unwrap_or(usize::MAX);
        Self {
            log: LogConfig {
                segment_max_bytes: config.stream.segment_max_bytes,
                segment_max_age_ms: u64::try_from(config.stream.segment_max_age.as_millis())
                    .unwrap_or(u64::MAX),
                index_interval_bytes: config.stream.index_interval_bytes,
                max_batch_bytes,
            },
            fetch_max_bytes: usize::try_from(config.stream.fetch_max_bytes).unwrap_or(usize::MAX),
            fetch_wait: config.stream.fetch_wait,
            replica_lag_max: config.stream.replica_lag_max,
            commit_timeout: config.write.commit_timeout,
            retention_interval: config.stream.retention_interval,
            flush_interval: config.stream.flush_interval,
            lease_timeout: config.stream.lease_timeout,
            commit_interval: config.stream.commit_interval,
            group_retention: config.stream.group_retention,
            max_message_bytes_default: config.messages.max_bytes,
            ttl_default_secs: config.retention.ttl_default.as_secs(),
            max_batch_bytes,
            compaction_interval: config.stream.compaction_interval,
            compaction: CompactRules {
                tombstone_retention_ms: u64::try_from(
                    config.stream.tombstone_retention.as_millis(),
                )
                .unwrap_or(u64::MAX),
                ..CompactRules::default()
            },
        }
    }
}

impl Default for StreamRules {
    fn default() -> Self {
        Self {
            log: LogConfig::default(),
            fetch_max_bytes: 1 << 20,
            fetch_wait: Duration::from_millis(500),
            replica_lag_max: Duration::from_secs(30),
            commit_timeout: Duration::from_secs(5),
            retention_interval: Duration::from_secs(300),
            flush_interval: None,
            lease_timeout: Duration::from_secs(30),
            commit_interval: Duration::from_secs(1),
            group_retention: Duration::from_secs(7 * 24 * 3600),
            max_message_bytes_default: 5 * 1024 * 1024,
            ttl_default_secs: 14 * 24 * 3600,
            max_batch_bytes: 16 * 1024 * 1024,
            compaction_interval: Duration::from_secs(300),
            compaction: CompactRules::default(),
        }
    }
}

/// A partition this node leads, as the metrics see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedPartition {
    pub topic: String,
    pub partition: u32,
    pub end: u64,
    pub committed: u64,
    pub groups: Vec<(String, u64)>,
}

/// A partition's identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PartitionKey {
    pub topic_id: String,
    pub partition: u32,
}

/// What a replica's fetch said last.
#[derive(Debug, Clone, Copy)]
struct Follower {
    /// The offset it asked for: it has everything before.
    offset: u64,
    /// The version of the groups' offsets it has; `None`: a node of an earlier release, which does not say.
    groups: Option<OffsetsVersion>,
    at: Instant,
}

/// The state of a partition that lives only in memory, under one lock per partition.
#[derive(Debug)]
pub(crate) struct PartitionState {
    /// `Some(epoch)` while this node is the primary.
    pub leader_epoch: Option<u32>,
    /// Counts the times this node started to lead the partition.
    pub term: u64,
    /// The primary has taken the partition over (`takeover.rs`): only then it writes and answers.
    pub ready: bool,
    followers: HashMap<String, Follower>,
    guard: transactional::Guard,
    pub groups: Groups,
}

/// One partition held by this node.
#[derive(Debug)]
pub struct Partition {
    pub topic: String,
    pub key: PartitionKey,
    pub log: PartitionLog,
    /// The confirmed end (*high watermark*): what the quorum has; only it is read.
    committed: watch::Sender<u64>,
    /// The version of the groups' offsets the quorum has.
    groups_confirmed: watch::Sender<OffsetsVersion>,
    state: Mutex<PartitionState>,
    /// One takeover at a time.
    takeover: tokio::sync::Mutex<()>,
    /// On a replica: how far the primary said the bucket goes.
    uploaded: AtomicU64,
    /// When a compaction has a tombstone to remove (ms); 0 when none.
    tombstones_due: AtomicU64,
}

impl Partition {
    pub fn committed(&self) -> u64 {
        *self.committed.borrow()
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, PartitionState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The committed offset of a consumer group in this node's copy.
    pub fn group_offset(&self, group: &str) -> Option<u64> {
        self.lock().groups.committed(group).map(|c| c.offset)
    }

    fn advance_committed(&self, to: u64) {
        self.committed.send_if_modified(|current| {
            if to > *current {
                *current = to;
                true
            } else {
                false
            }
        });
    }

    /// Waits until the quorum has the groups' offsets at `version` or `deadline` comes; returns whether it has.
    async fn wait_groups(&self, version: OffsetsVersion, deadline: Instant) -> bool {
        let mut rx = self.groups_confirmed.subscribe();
        tokio::select! {
            result = rx.wait_for(|confirmed| *confirmed >= version) => result.is_ok(),
            () = tokio::time::sleep_until(deadline) => *self.groups_confirmed.borrow() >= version,
        }
    }

    /// Waits until the confirmed end passes `offset` or `deadline` comes; returns whether it passed.
    pub async fn wait_committed_past(&self, offset: u64, deadline: Instant) -> bool {
        let mut rx = self.committed.subscribe();
        tokio::select! {
            result = rx.wait_for(|end| *end > offset) => result.is_ok(),
            () = tokio::time::sleep_until(deadline) => self.committed() > offset,
        }
    }
}

/// The stream engine of a node.
pub struct Streams {
    node_id: RwLock<String>,
    dir: PathBuf,
    rules: StreamRules,
    clock: Arc<dyn Clock>,
    partitions: RwLock<HashMap<PartitionKey, Arc<Partition>>>,
    /// Serializes opening a partition, so two callers never open the same folder twice.
    opening: Mutex<()>,
    placement: RwLock<Arc<dyn Placement>>,
    remote: RwLock<Option<Arc<dyn Remote>>>,
    round_robin: AtomicU32,
    on_failure: RwLock<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Woken on every append: the replicas waiting in a fetch learn there is something new.
    appended: tokio::sync::Notify,
    /// Woken when the ring changes: the replicas' fetchers look again for whom to follow.
    ring: tokio::sync::Notify,
    /// The bucket behind the partitions, with the S3 backup.
    tier: RwLock<Option<Arc<dyn Tier>>>,
    /// The last share each member of a group got through this node: a change gives back what left it.
    shares: Mutex<HashMap<(String, String, String), Vec<u32>>>,
    /// The groups led by a member that this node keeps (D367).
    coordinated: coordinated::Coordinated,
    /// Every member of the table knows the internal stream (`internal.rs`).
    internal: std::sync::atomic::AtomicBool,
    /// Another member said it uses the internal stream.
    internal_wanted: std::sync::atomic::AtomicBool,
    /// One question to the members at a time.
    probing: tokio::sync::Mutex<()>,
    /// The members of the last question they all answered.
    probed: Mutex<Option<Vec<String>>>,
    /// The coordinator of the transactions of this node.
    transactions: std::sync::OnceLock<std::sync::Weak<crate::engine::txn::Transactions>>,
}

impl Streams {
    pub fn new(
        dir: &Path,
        node_id: String,
        rules: StreamRules,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        let placement: Arc<dyn Placement> = Arc::new(LocalPlacement {
            node_id: node_id.clone(),
        });
        Arc::new(Self {
            node_id: RwLock::new(node_id),
            dir: dir.to_path_buf(),
            rules,
            clock,
            partitions: RwLock::new(HashMap::new()),
            opening: Mutex::new(()),
            placement: RwLock::new(placement),
            remote: RwLock::new(None),
            round_robin: AtomicU32::new(0),
            on_failure: RwLock::new(None),
            appended: tokio::sync::Notify::new(),
            ring: tokio::sync::Notify::new(),
            tier: RwLock::new(None),
            shares: Mutex::new(HashMap::new()),
            coordinated: coordinated::Coordinated::default(),
            internal: std::sync::atomic::AtomicBool::new(false),
            internal_wanted: std::sync::atomic::AtomicBool::new(false),
            probing: tokio::sync::Mutex::new(()),
            probed: Mutex::new(None),
            transactions: std::sync::OnceLock::new(),
        })
    }

    pub(crate) fn set_transactions(&self, transactions: &Arc<crate::engine::txn::Transactions>) {
        let _ = self.transactions.set(Arc::downgrade(transactions));
    }

    fn transactions(&self) -> Option<Arc<crate::engine::txn::Transactions>> {
        self.transactions.get().and_then(std::sync::Weak::upgrade)
    }

    pub(crate) fn coordinated(&self) -> &coordinated::Coordinated {
        &self.coordinated
    }

    pub fn rules(&self) -> &StreamRules {
        &self.rules
    }

    pub fn node_id(&self) -> String {
        self.node_id
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The cluster: where partitions live and how to reach the other nodes.
    pub fn attach(&self, node_id: String, placement: Arc<dyn Placement>, remote: Arc<dyn Remote>) {
        *self.node_id.write().unwrap_or_else(|e| e.into_inner()) = node_id;
        *self.placement.write().unwrap_or_else(|e| e.into_inner()) = placement;
        *self.remote.write().unwrap_or_else(|e| e.into_inner()) = Some(remote);
    }

    /// Who is told when the disk fails (full disk, corrupt segment): the node goes `failed`.
    pub fn on_failure(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        *self.on_failure.write().unwrap_or_else(|e| e.into_inner()) = Some(hook);
    }

    fn placement(&self) -> Arc<dyn Placement> {
        Arc::clone(&self.placement.read().unwrap_or_else(|e| e.into_inner()))
    }

    fn remote(&self) -> Option<Arc<dyn Remote>> {
        self.remote
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The owners of a partition, primary first.
    pub fn owners(&self, topic_id: &str, partition: u32) -> Vec<String> {
        self.placement()
            .owners(partition_position(topic_id, partition))
    }

    /// The node that is the partition's primary now.
    pub fn primary_of(&self, topic_id: &str, partition: u32) -> Option<String> {
        self.owners(topic_id, partition).into_iter().next()
    }

    fn io_failed(&self, e: &LogError) -> TabaError {
        tracing::error!(error = %e, "stream log failure");
        let fatal = match e {
            LogError::Io(io) => crate::storage::is_fatal(io),
            LogError::Corrupt { .. } => true,
            _ => false,
        };
        if fatal
            && let Some(hook) = self
                .on_failure
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        {
            hook();
        }
        TabaError::internal()
    }

    /// The folder of a partition: `${storage.dir}/<topic>/<partition>/`.
    pub fn partition_dir(&self, topic: &str, partition: u32) -> PathBuf {
        self.dir
            .join(crate::storage::messages::dir_name(topic))
            .join(partition.to_string())
    }

    /// The partitions this node holds now.
    pub fn local_partitions(&self) -> Vec<Arc<Partition>> {
        self.partitions
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect()
    }

    /// The partitions this node leads now, with their ends and the groups' committed offsets (the metrics).
    pub fn led_partitions(&self) -> Vec<LedPartition> {
        let mut out: Vec<LedPartition> = self
            .local_partitions()
            .into_iter()
            .filter(|p| p.topic != INTERNAL_TOPIC)
            .filter_map(|p| {
                let groups = {
                    let state = p.lock();
                    if state.leader_epoch.is_none() || !state.ready {
                        return None;
                    }
                    state.groups.offsets_snapshot()
                };
                Some(LedPartition {
                    topic: p.topic.clone(),
                    partition: p.key.partition,
                    end: p.log.end_offset(),
                    committed: p.committed(),
                    groups,
                })
            })
            .collect();
        out.sort_by(|a, b| (&a.topic, a.partition).cmp(&(&b.topic, b.partition)));
        out
    }

    /// The partition if this node holds it.
    pub fn local(&self, topic_id: &str, partition: u32) -> Option<Arc<Partition>> {
        self.partitions
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&PartitionKey {
                topic_id: topic_id.to_owned(),
                partition,
            })
            .cloned()
    }

    /// Opens (or returns) the partition's log on this node.
    pub fn open(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<Arc<Partition>, TabaError> {
        if let Some(found) = self.local(topic_id, partition) {
            return Ok(found);
        }
        let _opening = self.opening.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = self.local(topic_id, partition) {
            return Ok(found);
        }
        let dir = self.partition_dir(topic, partition);
        // A folder of another topic with the same name (removed and created again) is not this one.
        if let Ok(bytes) = std::fs::read(dir.join(crate::storage::log::META_FILE))
            && let Ok(meta) = serde_json::from_slice::<crate::storage::log::PartitionMeta>(&bytes)
            && meta.topic_id != topic_id
        {
            let _ = std::fs::remove_dir_all(&dir);
        }
        let mut config = self.rules.log.clone();
        if topic_id == INTERNAL_TOPIC {
            config.segment_max_bytes = config
                .segment_max_bytes
                .min(internal::INTERNAL_SEGMENT_BYTES);
        }
        let log = PartitionLog::open(&dir, topic_id, partition, config)
            .map_err(|e| self.io_failed(&e))?;
        let end = log.end_offset();
        let groups = Groups::load(&dir);
        let partition_state = Arc::new(Partition {
            topic: topic.to_owned(),
            key: PartitionKey {
                topic_id: topic_id.to_owned(),
                partition,
            },
            // A log that is reopened only counts as confirmed once the quorum says so again; alone, it is all
            // confirmed (it was the only copy).
            committed: watch::Sender::new(0),
            groups_confirmed: watch::Sender::new(OffsetsVersion::default()),
            log,
            takeover: tokio::sync::Mutex::new(()),
            uploaded: AtomicU64::new(0),
            tombstones_due: AtomicU64::new(0),
            state: Mutex::new(PartitionState {
                ready: false,
                leader_epoch: None,
                term: 0,
                followers: HashMap::new(),
                guard: transactional::Guard::default(),
                groups,
            }),
        });
        // Alone (one owner, or a quorum of one) the log here is all there is: all of it is confirmed.
        let owners = self.owners(topic_id, partition).len().max(1);
        if self.placement().quorum().min(owners) <= 1 {
            partition_state.advance_committed(end);
        }
        self.partitions
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(partition_state.key.clone(), Arc::clone(&partition_state));
        Ok(partition_state)
    }

    /// Forgets every partition of a removed topic and deletes its folders.
    pub fn remove_topic(&self, name: &str) {
        let removed: Vec<Arc<Partition>> = {
            let mut map = self.partitions.write().unwrap_or_else(|e| e.into_inner());
            let keys: Vec<PartitionKey> = map
                .iter()
                .filter(|(_, p)| p.topic == name)
                .map(|(k, _)| k.clone())
                .collect();
            keys.iter().filter_map(|k| map.remove(k)).collect()
        };
        drop(removed);
        let dir = self.dir.join(crate::storage::messages::dir_name(name));
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join(crate::storage::log::META_FILE).exists() {
                    let _ = std::fs::remove_dir_all(&path);
                }
            }
        }
    }

    /// The partition a publication goes to: the explicit one, the key's, or the next in turn.
    pub fn choose_partition(
        &self,
        partitions: u32,
        explicit: Option<u32>,
        key: Option<&[u8]>,
    ) -> Result<u32, TabaError> {
        if let Some(p) = explicit {
            if p >= partitions {
                return Err(TabaError::new(
                    ErrorCode::ValidationOutOfRange,
                    format!("The stream has partitions 0 to {}.", partitions - 1),
                )
                .with_detail(
                    "query.partition",
                    ErrorCode::ValidationOutOfRange,
                    "Outside the stream's partitions.",
                ));
            }
            return Ok(p);
        }
        Ok(match key {
            Some(key) => murmur::partition_of(key, partitions),
            None => self.round_robin.fetch_add(1, Ordering::Relaxed) % partitions.max(1),
        })
    }

    /// Becomes (or stays) the primary of the partition, under its lock: a new epoch starts at the ring's epoch.
    fn ensure_leader(
        &self,
        partition: &Partition,
        state: &mut PartitionState,
    ) -> Result<u32, TabaError> {
        let epoch = u32::try_from(self.placement().epoch())
            .unwrap_or(u32::MAX)
            .max(1);
        let latest = partition.log.latest_epoch().map_or(0, |(e, _)| e);
        let epoch = epoch.max(latest);
        if state.leader_epoch == Some(epoch) {
            return Ok(epoch);
        }
        partition
            .log
            .begin_epoch(epoch)
            .map_err(|e| self.io_failed(&LogError::Io(e)))?;
        state.forget_transactions();
        state.groups.lead(epoch);
        state.leader_epoch = Some(epoch);
        state.term += 1;
        tracing::info!(
            event.name = "stream.partition.leader",
            topic = %partition.topic,
            partition = partition.key.partition,
            epoch,
            offset = partition.log.end_offset(),
            "this node leads the partition"
        );
        Ok(epoch)
    }

    /// Recomputes the confirmed end from the primary's log and the replicas' last fetches.
    fn recompute_committed(
        &self,
        partition: &Partition,
        state: &PartitionState,
        owners: &[String],
    ) {
        let placement = self.placement();
        let quorum = placement.quorum().clamp(1, owners.len().max(1));
        let now = Instant::now();
        let mut ends: Vec<u64> = vec![partition.log.end_offset()];
        let mine = state.groups.version();
        let mut groups: Vec<OffsetsVersion> = vec![mine];
        for owner in owners.iter().skip(1) {
            if let Some(f) = state.followers.get(owner)
                && now.duration_since(f.at) <= self.rules.replica_lag_max
            {
                ends.push(f.offset.min(partition.log.end_offset()));
                groups.push(f.groups.map_or(mine, |v| v.min(mine)));
            }
        }
        if ends.len() < quorum {
            return;
        }
        ends.sort_unstable_by(|a, b| b.cmp(a));
        partition.advance_committed(ends[quorum - 1]);
        groups.sort_unstable_by(|a, b| b.cmp(a));
        let confirmed = groups[quorum - 1];
        partition.groups_confirmed.send_if_modified(|current| {
            let moved = confirmed > *current;
            if moved {
                *current = confirmed;
            }
            moved
        });
    }

    /// Waits until `write.quorum` owners have the last move of the group's offset on this partition, which this node
    /// leads: only then the move is answered, so no change of primary takes it back.
    async fn wait_group_offset(&self, partition: &Partition, group: &str) -> Result<(), TabaError> {
        let owners = self.owners(&partition.key.topic_id, partition.key.partition);
        let version = {
            let state = partition.lock();
            self.recompute_committed(partition, &state, &owners);
            let Some(entry) = state.groups.committed(group) else {
                return Ok(());
            };
            entry.version
        };
        self.appended.notify_waiters();
        let deadline = Instant::now() + self.rules.commit_timeout;
        if partition.wait_groups(version, deadline).await {
            Ok(())
        } else {
            Err(TabaError::new(
                ErrorCode::ClusterQuorumUnavailable,
                "The replicas of the partition did not confirm the group's offset in time.",
            )
            .with_retry_after(1))
        }
    }

    /// Publishes on one partition: here if this node is its primary, on the primary otherwise.
    pub async fn produce(&self, request: ProduceRequest) -> Result<Produced, TabaError> {
        let owners = self.owners(&request.topic_id, request.partition);
        let Some(primary) = owners.first().cloned() else {
            return Err(no_table());
        };
        if primary != self.node_id() {
            return match self
                .call_node(primary, StreamCall::Produce(request))
                .await?
            {
                StreamReply::Produced(produced) => Ok(produced),
                _ => Err(unexpected_reply()),
            };
        }
        self.produce_local(request, &owners).await
    }

    /// The primary's side of a publication.
    pub async fn produce_local(
        &self,
        request: ProduceRequest,
        owners: &[String],
    ) -> Result<Produced, TabaError> {
        let owners = if owners.is_empty() {
            self.owners(&request.topic_id, request.partition)
        } else {
            owners.to_vec()
        };
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return Err(primary_unavailable());
        }
        let partition = self.open(&request.topic, &request.topic_id, request.partition)?;
        self.ensure_ready(&partition).await?;
        let mut batches = Vec::new();
        let mut headers: Vec<BatchHeader> = Vec::new();
        let mut rest = request.batches.as_slice();
        while !rest.is_empty() {
            let size = match batch::batch_size(rest) {
                Some(Ok(size)) if size <= rest.len() => size,
                Some(Err(e)) => return Err(invalid_batch(&e)),
                _ => return Err(invalid_batch(&batch::BatchError::Truncated)),
            };
            // A compressed batch is stored with its records written out (D349): the same header, offsets and
            // producer, so the disk, the reads and the replicas never see a codec.
            let bytes = match crate::storage::log::compression::decompress(
                &rest[..size],
                self.rules.max_batch_bytes,
            )
            .map_err(|e| invalid_batch(&e))?
            {
                Some(plain) => plain,
                None => rest[..size].to_vec(),
            };
            let header = batch::validate(&bytes, self.rules.max_batch_bytes)
                .map_err(|e| invalid_batch(&e))?;
            headers.push(header);
            batches.push(bytes);
            rest = &rest[size..];
        }
        if batches.is_empty() {
            return Err(TabaError::new(
                ErrorCode::ValidationInvalidBody,
                "The request has no record.",
            ));
        }
        if request.require_key {
            for bytes in &batches {
                for record in Records::of_batch(bytes) {
                    if record.map_err(|e| invalid_batch(&e))?.key.is_none() {
                        return Err(key_required());
                    }
                }
            }
        }
        let idempotent = headers.iter().any(|h| h.producer_id >= 0);
        let transactional = headers.iter().find(|h| h.is_transactional());
        if transactional.is_some() && request.transactional_id.is_none() {
            return Err(invalid_batch(&batch::BatchError::Transactional));
        }
        if idempotent && request.acks != Acks::Quorum {
            return Err(TabaError::new(
                ErrorCode::ValidationNotApplicable,
                "An idempotent producer needs acks=quorum.",
            )
            .with_detail(
                "query.acks",
                ErrorCode::ValidationNotApplicable,
                "Use acks=quorum with a producerId.",
            ));
        }
        if let (Some(from_ms), Some(first)) = (request.find_from_ms, headers.first())
            && is_once(first.producer_id)
        {
            self.find_once(&partition, first.producer_id, from_ms)?;
        }
        let now = self.clock.now_millis();
        let appended = loop {
            // The first batch of a transaction here: its coordinator says whether it can be.
            let verified = match (transactional, &request.transactional_id) {
                (Some(h), Some(id))
                    if partition.log.check_producer(&headers) == ProducerCheck::Append =>
                {
                    self.verify(&partition, id, h.producer_id, h.producer_epoch)
                        .await?
                }
                _ => None,
            };
            let mut state = partition.lock();
            let epoch = self.ensure_leader(&partition, &mut state)?;
            let mut duplicate = None;
            if idempotent {
                match partition.log.check_producer(&headers) {
                    ProducerCheck::Fenced { epoch } => return Err(transactional::fenced(epoch)),
                    ProducerCheck::InTransaction => {
                        return Err(transactional::invalid_state(
                            "The producer has a transaction open and the batch is not part of it.",
                        ));
                    }
                    ProducerCheck::Append => {}
                    ProducerCheck::Duplicate(offsets) => duplicate = Some(offsets),
                    ProducerCheck::OutOfOrder { expected, got } => {
                        return Err(TabaError::new(
                            ErrorCode::StreamOutOfOrderSequence,
                            format!(
                                "The producer's next sequence on this partition is {expected}; the batch has {got}."
                            ),
                        ));
                    }
                }
            }
            if let Some(h) = transactional
                && duplicate.is_none()
            {
                let holds = match verified {
                    Some(verified) => state.admit(h.producer_id, verified),
                    None => partition
                        .log
                        .producer(h.producer_id)
                        .is_some_and(|p| p.open.is_some() && p.epoch == h.producer_epoch),
                };
                if !holds {
                    continue;
                }
            }
            break if let Some(offsets) = duplicate {
                Err(offsets)
            } else {
                let appended =
                    partition
                        .log
                        .append(&mut batches, epoch, now)
                        .map_err(|e| match e {
                            LogError::InvalidBatch(b) => invalid_batch(&b),
                            other => self.io_failed(&other),
                        })?;
                self.recompute_committed(&partition, &state, &owners);
                Ok(appended)
            };
        };
        let appended = match appended {
            Ok(appended) => appended,
            Err(offsets) => {
                // Already written (the producer sent the batch again): the same offsets, once they are committed.
                let last = offsets.last().map_or(0, |(_, last)| *last);
                if request.acks == Acks::Quorum {
                    self.wait_quorum(&partition, last).await?;
                }
                return Ok(Produced {
                    partition: request.partition,
                    timestamps: headers.iter().map(|h| h.base_timestamp).collect(),
                    offsets,
                    duplicate: true,
                });
            }
        };
        self.appended.notify_waiters();
        let offsets: Vec<(u64, u64)> = appended
            .iter()
            .map(|a| (a.base_offset, a.last_offset))
            .collect();
        if request.acks == Acks::Quorum {
            let last = offsets.last().map_or(0, |(_, last)| *last);
            self.wait_quorum(&partition, last).await?;
        }
        Ok(Produced {
            partition: request.partition,
            offsets: if request.acks == Acks::None {
                Vec::new()
            } else {
                offsets
            },
            timestamps: headers.iter().map(|h| h.base_timestamp).collect(),
            duplicate: false,
        })
    }

    async fn wait_quorum(&self, partition: &Partition, last: u64) -> Result<(), TabaError> {
        let deadline = Instant::now() + self.rules.commit_timeout;
        if partition.wait_committed_past(last, deadline).await {
            Ok(())
        } else {
            Err(TabaError::new(
                ErrorCode::ClusterQuorumUnavailable,
                "The replicas of the partition did not confirm the records in time.",
            )
            .with_retry_after(1))
        }
    }

    /// Reads one partition: here if this node is its primary, on the primary otherwise.
    pub async fn read(&self, request: ReadRequest) -> Result<ReadReply, TabaError> {
        let Some(primary) = self.primary_of(&request.topic_id, request.partition) else {
            return Err(no_table());
        };
        if primary != self.node_id() {
            return match self.call_node(primary, StreamCall::Read(request)).await? {
                StreamReply::Read(reply) => Ok(reply),
                _ => Err(unexpected_reply()),
            };
        }
        self.read_local(request).await
    }

    /// The primary's side of a read: from the position, only what is confirmed (and committed, when the reader wants no
    /// more), waiting up to `wait_ms` for a record.
    pub async fn read_local(&self, request: ReadRequest) -> Result<ReadReply, TabaError> {
        let partition = self.open(&request.topic, &request.topic_id, request.partition)?;
        self.ensure_ready(&partition).await?;
        let mut from = match request.position {
            Position::Offset(o) => o,
            Position::Earliest => self.first_offset(&partition),
            Position::Latest => partition.readable_end(request.isolation),
            Position::Time(t) => self.offset_at(&partition, t).await?,
        };
        let deadline = Instant::now() + Duration::from_millis(request.wait_ms);
        loop {
            let committed = partition.committed();
            let start = self.first_offset(&partition);
            if from < start || from > committed {
                return Err(out_of_range(from, start, committed));
            }
            // Never past `committed`: a marker the quorum has not confirmed decides nothing yet.
            let stable = partition.log.stable_end(committed);
            let end = match request.isolation {
                Isolation::Committed => stable,
                Isolation::Uncommitted => committed,
            };
            let reply = ReadReply {
                partition: request.partition,
                from,
                batches: Vec::new(),
                next_offset: from,
                start_offset: start,
                end_offset: if request.raw { committed } else { end },
                stable_offset: request.raw.then_some(stable),
                aborted: Vec::new(),
            };
            if from < end {
                let max_bytes = request.max_bytes.min(self.rules.fetch_max_bytes).max(1);
                // Before the bytes: a compaction may forget them once their records are gone.
                let aborted = if request.raw {
                    partition.log.aborted_between(from, end)
                } else {
                    Vec::new()
                };
                let view = if request.raw {
                    tier::View::Raw
                } else {
                    tier::View::Settled(request.isolation)
                };
                let read = self
                    .read_batches(&partition, from, max_bytes, end, view)
                    .await?;
                // Only batches a compaction emptied: there is nothing to answer yet.
                if !has_records(&read.bytes) && read.next_offset > from {
                    from = read.next_offset;
                    continue;
                }
                return Ok(ReadReply {
                    batches: read.bytes,
                    next_offset: read.next_offset,
                    aborted: aborted
                        .into_iter()
                        .filter(|a| a.first < read.next_offset)
                        .collect(),
                    ..reply
                });
            }
            if request.wait_ms == 0 || Instant::now() >= deadline {
                return Ok(reply);
            }
            partition
                .wait_readable_past(from, request.isolation, deadline)
                .await;
        }
    }

    /// A new idempotent producer id (D298): the instant in the high bits and random low bits, positive and unique in
    /// the cluster without asking anyone.
    pub fn new_producer_id(&self) -> i64 {
        let ms = self.clock.now_millis() & ((1 << 41) - 1);
        let random = rand::random::<u32>() & ((1 << 20) - 1);
        ((ms << 20) | u64::from(random)) as i64
    }

    /// The id of a producer that will write a single batch. All of it is random: many are born in the same millisecond, and
    /// the batch of one that repeats another's id would be taken for the other's, already written.
    pub fn new_once_producer_id(&self) -> i64 {
        (rand::random::<i64>() & (ONCE - 1)) | ONCE
    }

    /// The periodic work of every partition here: the groups' offsets to disk (always), the retention (`retention`)
    /// and the `fsync` (`flush`). `topics` gives a topic's definition.
    pub fn maintain(
        &self,
        topics: &dyn Fn(&str) -> Option<Arc<TopicDefinition>>,
        now_ms: u64,
        retention: bool,
        flush: bool,
    ) {
        for partition in self.local_partitions() {
            let Some(definition) = definition_of(topics, &partition.topic) else {
                continue;
            };
            let Some(spec) = definition.stream() else {
                continue;
            };
            let ttl_ms = spec
                .ttl
                .unwrap_or(self.rules.ttl_default_secs)
                .saturating_mul(1000);
            if retention
                && spec.cleanup.deletes()
                && let Err(e) =
                    partition
                        .log
                        .enforce_retention(now_ms, Some(ttl_ms), spec.max_bytes)
            {
                self.io_failed(&LogError::Io(e));
            }
            // Tiered storage: what the bucket already has leaves the disk earlier (D300).
            if retention && (spec.local_ttl.is_some() || spec.local_max_bytes.is_some()) {
                let below = self.uploaded(&partition);
                if let Err(e) = partition.log.enforce_local_retention(
                    now_ms,
                    spec.local_ttl.map(|s| s.saturating_mul(1000)),
                    spec.local_max_bytes,
                    below,
                ) {
                    self.io_failed(&LogError::Io(e));
                }
            }
            if flush && let Err(e) = partition.log.flush() {
                self.io_failed(&LogError::Io(e));
            }
            if retention && let Some(transactions) = self.transactions() {
                partition
                    .log
                    .expire_producers(now_ms, transactions.producer_expiration_ms());
            }
            let mut state = partition.lock();
            state
                .groups
                .expire(Instant::now(), now_ms, self.rules.group_retention);
            state
                .groups
                .save_if_dirty(&self.partition_dir(&partition.topic, partition.key.partition));
        }
    }

    /// One compaction pass over the compacted streams here (D327): each node compacts its own log, up to where the
    /// first open transaction begins. A partition with nothing new and no tombstone due is left alone.
    pub fn compact(&self, topics: &dyn Fn(&str) -> Option<Arc<TopicDefinition>>, now_ms: u64) {
        for partition in self.local_partitions() {
            let compacts = definition_of(topics, &partition.topic)
                .is_some_and(|d| d.stream().is_some_and(|s| s.cleanup.compacts()));
            if !compacts {
                continue;
            }
            let committed = partition.readable_end(Isolation::Committed);
            let due = partition.tombstones_due.load(Ordering::Acquire);
            if partition.log.compactable_end(committed) <= partition.log.compacted()
                && (due == 0 || due > now_ms)
            {
                continue;
            }
            match partition
                .log
                .compact(committed, now_ms, self.rules.compaction)
            {
                Ok(done) => {
                    partition
                        .tombstones_due
                        .store(done.tombstones_due.unwrap_or(0), Ordering::Release);
                    if done.segments > 0 {
                        tracing::info!(
                            event.name = "stream.partition.compacted",
                            topic = %partition.topic,
                            partition = partition.key.partition,
                            removed = done.removed,
                            segments = done.segments,
                            "the partition was compacted"
                        );
                    }
                }
                Err(e) => {
                    self.io_failed(&e);
                }
            }
        }
    }

    /// A full disk: takes from each partition here the oldest segment whose records the bucket already has. A
    /// compacted stream keeps its disk: the bucket has the versions compaction removed. Returns the bytes freed.
    pub fn evict_uploaded(&self, topics: &dyn Fn(&str) -> Option<Arc<TopicDefinition>>) -> u64 {
        let mut freed = 0;
        for partition in self.local_partitions() {
            let keeps = topics(&partition.topic)
                .is_none_or(|d| d.stream().is_none_or(|s| s.cleanup.compacts()));
            if keeps {
                continue;
            }
            match partition.log.drop_oldest(self.uploaded(&partition)) {
                Ok(bytes) => freed += bytes,
                Err(e) => {
                    self.io_failed(&LogError::Io(e));
                }
            }
        }
        freed
    }

    /// `fsync` of every partition and the groups' offsets, then lets go of the files (the node stops: a node started
    /// on the same disk in the same process, the tests, opens them again).
    pub fn close(&self) {
        self.flush_all();
        self.partitions
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// `fsync` of every partition (the drain).
    pub fn flush_all(&self) {
        for partition in self.local_partitions() {
            if let Err(e) = partition.log.checkpoint() {
                self.io_failed(&LogError::Io(e));
            }
            partition
                .lock()
                .groups
                .save(&self.partition_dir(&partition.topic, partition.key.partition));
        }
    }

    // ---- Replication (the primary's side of a replica's fetch) ----

    /// A replica asks for the partition from `offset` (it has everything before) in `epoch`: records the confirmation,
    /// moves the confirmed end and returns what comes after, up to `max_bytes`. A replica whose epoch the primary does
    /// not know gets where its epoch ends, to cut its log there first.
    pub fn serve_fetch(&self, follower: &str, item: &FetchItem, max_bytes: usize) -> FetchedItem {
        let mut out = FetchedItem {
            topic_id: item.topic_id.clone(),
            partition: item.partition,
            ..FetchedItem::default()
        };
        let owners = self.owners(&item.topic_id, item.partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            out.error = Some("not-primary".into());
            return out;
        }
        // The primary of a partition nobody published on yet opens it for the replica.
        let Ok(partition) = self.open(&item.topic, &item.topic_id, item.partition) else {
            out.error = Some("io".into());
            return out;
        };
        {
            let mut state = partition.lock();
            if !state.ready {
                // Still taking the partition over: the replica asks again.
                out.error = Some("not-ready".into());
                return out;
            }
            let Ok(epoch) = self.ensure_leader(&partition, &mut state) else {
                out.error = Some("io".into());
                return out;
            };
            out.leader_epoch = epoch;
            if let Some(their) = item.epoch
                && let Some((found, end)) = partition.log.end_offset_for_epoch(their)
                && (found != their || end < item.offset)
            {
                // The replica wrote past where its epoch ended here: it cuts first.
                out.truncate_to = Some(end);
                out.committed = partition.committed();
                return out;
            }
            state.followers.insert(
                follower.to_owned(),
                Follower {
                    offset: item.offset,
                    groups: item.groups_version,
                    at: Instant::now(),
                },
            );
            self.recompute_committed(&partition, &state, &owners);
            match item.groups_version {
                None => out.groups = state.groups.offsets_snapshot(),
                Some(theirs) if theirs != state.groups.version() => {
                    out.groups_version = Some(state.groups.version());
                    out.offsets = state.groups.versioned();
                }
                Some(_) => {}
            }
        }
        out.committed = partition.committed();
        out.start_offset = partition.log.start_offset();
        out.uploaded = self.uploaded(&partition);
        let end = partition.log.end_offset();
        if item.offset < out.start_offset {
            out.truncate_to = None;
            out.reset_to = Some(out.start_offset);
            return out;
        }
        if item.offset < end {
            match partition.log.read(item.offset, max_bytes, u64::MAX) {
                Ok(read) => out.batches = read.bytes,
                Err(LogError::OutOfRange { start, .. }) => out.reset_to = Some(start),
                Err(e) => {
                    self.io_failed(&e);
                    out.error = Some("io".into());
                }
            }
        }
        out
    }

    /// Records the offset a replica asks from (it has everything before) and moves the confirmed end, when this node
    /// leads the partition and the replica's epoch agrees with the log here.
    pub(crate) fn note_follower(&self, follower: &str, item: &FetchItem) {
        let Some(partition) = self.local(&item.topic_id, item.partition) else {
            return;
        };
        let owners = self.owners(&item.topic_id, item.partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return;
        }
        let mut state = partition.lock();
        if state.leader_epoch.is_none() {
            return;
        }
        if let Some(their) = item.epoch
            && let Some((found, end)) = partition.log.end_offset_for_epoch(their)
            && (found != their || end < item.offset)
        {
            return;
        }
        state.followers.insert(
            follower.to_owned(),
            Follower {
                offset: item.offset,
                groups: item.groups_version,
                at: Instant::now(),
            },
        );
        self.recompute_committed(&partition, &state, &owners);
    }

    /// A new primary's catch-up read (`takeover.rs`): what this node has of the partition after the offset, whoever
    /// leads it; cut first when the reader's epoch ended earlier here.
    pub(crate) fn serve_catch_up(&self, item: &FetchItem, max_bytes: usize) -> FetchedItem {
        let mut out = FetchedItem {
            topic_id: item.topic_id.clone(),
            partition: item.partition,
            ..FetchedItem::default()
        };
        let Ok(position) = self.position_local(&item.topic, &item.topic_id, item.partition) else {
            out.error = Some("io".into());
            return out;
        };
        let Some(partition) = self
            .local(&item.topic_id, item.partition)
            .filter(|_| position.present)
        else {
            out.error = Some("absent".into());
            return out;
        };
        out.leader_epoch = position.epoch.unwrap_or(0);
        out.committed = partition.committed();
        out.start_offset = partition.log.start_offset();
        if item.groups_version.is_some() {
            out.offsets = partition.lock().groups.versioned();
        } else {
            out.groups = partition.lock().groups.offsets_snapshot();
        }
        if let Some(their) = item.epoch
            && let Some((found, end)) = partition.log.end_offset_for_epoch(their)
            && (found != their || end < item.offset)
        {
            out.truncate_to = Some(end);
            return out;
        }
        if item.offset < out.start_offset {
            out.reset_to = Some(out.start_offset);
            return out;
        }
        if item.offset < partition.log.end_offset() {
            match partition.log.read(item.offset, max_bytes, u64::MAX) {
                Ok(read) => out.batches = read.bytes,
                Err(LogError::OutOfRange { start, .. }) => out.reset_to = Some(start),
                Err(e) => {
                    self.io_failed(&e);
                    out.error = Some("io".into());
                }
            }
        }
        out
    }

    /// Whether any partition in the fetch has something new for the replica (records after its offset, a confirmed end
    /// or a move of a group's offset it has not seen), so the primary answers at once instead of waiting.
    pub fn fetch_ready(&self, items: &[FetchItem]) -> bool {
        items.iter().any(|item| {
            self.local(&item.topic_id, item.partition).is_some_and(|p| {
                p.log.end_offset() > item.offset
                    || p.committed() > item.committed
                    || item
                        .groups_version
                        .is_some_and(|theirs| p.lock().groups.version() > theirs)
            })
        })
    }

    /// Waits until any of the partitions has something for the replica ([`Self::fetch_ready`]) or `deadline` comes.
    pub async fn wait_fetch(&self, items: &[FetchItem], deadline: Instant) {
        loop {
            let appended = self.appended.notified();
            tokio::pin!(appended);
            appended.as_mut().enable();
            let mut receivers: Vec<watch::Receiver<u64>> = items
                .iter()
                .filter_map(|item| self.local(&item.topic_id, item.partition))
                .map(|p| p.committed.subscribe())
                .collect();
            if self.fetch_ready(items) || Instant::now() >= deadline {
                return;
            }
            if receivers.is_empty() {
                tokio::select! {
                    () = appended => {}
                    () = tokio::time::sleep_until(deadline) => return,
                }
                continue;
            }
            let changed = futures_util::future::select_all(
                receivers.iter_mut().map(|rx| Box::pin(rx.changed())),
            );
            tokio::select! {
                _ = changed => {}
                () = appended => {}
                () = tokio::time::sleep_until(deadline) => return,
            }
        }
    }

    // ---- Replication (the replica's side) ----

    /// Applies what the primary returned for one partition: cuts the log where told, appends the records and moves
    /// the confirmed end and the groups' offsets. Returns the offset to ask next.
    pub fn apply_fetch(&self, topic: &str, fetched: &FetchedItem) -> Result<u64, TabaError> {
        let partition = self.open(topic, &fetched.topic_id, fetched.partition)?;
        partition
            .uploaded
            .store(fetched.uploaded, Ordering::Release);
        {
            let mut state = partition.lock();
            state.leader_epoch = None;
            state.ready = false;
            state.followers.clear();
        }
        if let Some(to) = fetched.truncate_to {
            partition
                .log
                .cut_diverged(to)
                .map_err(|e| self.io_failed(&e))?;
        }
        if let Some(start) = fetched.reset_to {
            // The primary no longer has what this replica would ask: start over at its first offset.
            tracing::warn!(
                topic,
                partition = fetched.partition,
                start,
                "the replica is behind the primary's retention: it skips to the primary's first offset"
            );
            partition.log.reset(start).map_err(|e| self.io_failed(&e))?;
            return Ok(start);
        }
        if !fetched.batches.is_empty() {
            partition
                .log
                .append_replicated(&fetched.batches, self.clock.now_millis())
                .map_err(|e| self.io_failed(&e))?;
        }
        let end = partition.log.end_offset();
        partition.advance_committed(fetched.committed.min(end));
        let now_ms = self.clock.now_millis();
        if let Some(version) = fetched.groups_version {
            partition
                .lock()
                .groups
                .adopt(&fetched.offsets, version, now_ms);
        } else if !fetched.offsets.is_empty() {
            partition
                .lock()
                .groups
                .merge_versioned(&fetched.offsets, now_ms);
        } else if !fetched.groups.is_empty() {
            partition
                .lock()
                .groups
                .merge_offsets(&fetched.groups, now_ms);
        }
        Ok(end)
    }

    /// A stream was created or grew: the fetchers look again for whom to follow.
    pub fn topics_changed(&self) {
        self.ring.notify_one();
    }

    fn forget(&self, key: &PartitionKey) {
        self.partitions
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
    }

    /// The member table changed: the partitions this node no longer leads stop, and the fetchers look again.
    pub fn ring_changed(&self) {
        self.reconcile();
        self.ring.notify_one();
    }

    /// The epoch of the partition's log here (what a replica sends in its fetch).
    pub fn latest_epoch(&self, topic_id: &str, partition: u32) -> Option<u32> {
        self.local(topic_id, partition)
            .and_then(|p| p.log.latest_epoch())
            .map(|(e, _)| e)
    }

    /// Stops leading the partitions this node is no longer the primary of (a ring change) and drops those it no
    /// longer owns at all (their folders stay until the cluster is healthy, then [`Self::delete_unowned`]).
    pub fn reconcile(&self) {
        let me = self.node_id();
        for partition in self.local_partitions() {
            let owners = self.owners(&partition.key.topic_id, partition.key.partition);
            let mut state = partition.lock();
            if owners.first().is_none_or(|p| *p != me) && state.leader_epoch.is_some() {
                state.leader_epoch = None;
                state.ready = false;
                state.followers.clear();
                tracing::info!(
                    event.name = "stream.partition.follower",
                    topic = %partition.topic,
                    partition = partition.key.partition,
                    "this node no longer leads the partition"
                );
            }
        }
    }
}

/// A replica's fetch: the partitions it follows on one primary.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchRequest {
    /// The replica's node id (the primary counts its offsets toward the quorum).
    pub follower: String,
    pub items: Vec<FetchItem>,
    /// The bytes per partition.
    pub max_bytes: usize,
    /// How long the primary waits when nothing is new.
    pub wait_ms: u64,
    /// A new primary copying from the node furthest ahead (`takeover.rs`): served by whoever has the partition,
    /// leader or not, and the reader does not count as a replica.
    #[serde(default)]
    pub catch_up: bool,
}

/// The primary's answer to a [`FetchRequest`], one item per partition asked, in the same order.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchReply {
    pub items: Vec<FetchedItem>,
}

/// One partition in a replica's fetch.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchItem {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    /// The replica has everything before this offset.
    pub offset: u64,
    /// The latest epoch in the replica's log.
    pub epoch: Option<u32>,
    /// The confirmed end the replica knows.
    pub committed: u64,
    /// The version of the groups' offsets the replica has; absent from a node of an earlier release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups_version: Option<OffsetsVersion>,
}

/// What the primary returned for one partition of a fetch.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchedItem {
    pub topic_id: String,
    pub partition: u32,
    pub leader_epoch: u32,
    pub committed: u64,
    pub start_offset: u64,
    /// The replica cuts its log here before anything else.
    pub truncate_to: Option<u64>,
    /// The primary no longer has the replica's offset: the replica starts again here.
    pub reset_to: Option<u64>,
    #[serde(with = "serde_bytes_base64")]
    pub batches: Vec<u8>,
    /// The committed offsets of the consumer groups (STR-06), for a replica of an earlier release.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<(String, u64)>,
    /// The version of `offsets`, when it is not the one the replica has: they replace the replica's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups_version: Option<OffsetsVersion>,
    /// The committed offsets with their versions; without `groups_version` (a catch-up) the newest of each group stays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<GroupOffset>,
    /// The offset after the last record the bucket has (the S3 backup); 0 without one.
    #[serde(default)]
    pub uploaded: u64,
    /// `not-primary` or `io`.
    pub error: Option<String>,
}

pub(crate) fn unexpected_reply() -> TabaError {
    tracing::error!("a node answered a stream call with the wrong reply");
    TabaError::internal()
}

/// The definition of a stream here: the internal one is not in the topic registry.
fn definition_of(
    topics: &dyn Fn(&str) -> Option<Arc<TopicDefinition>>,
    name: &str,
) -> Option<Arc<TopicDefinition>> {
    if name == INTERNAL_TOPIC {
        return Some(internal_definition());
    }
    topics(name)
}

pub(crate) fn no_table() -> TabaError {
    TabaError::new(
        ErrorCode::ClusterNodeSyncing,
        "The node does not know the cluster yet.",
    )
    .with_retry_after(1)
}

fn primary_unavailable() -> TabaError {
    TabaError::new(
        ErrorCode::StreamPrimaryUnavailable,
        "The primary of the partition is not available; try again.",
    )
    .with_retry_after(1)
}

fn invalid_batch(e: &batch::BatchError) -> TabaError {
    let code = match e {
        batch::BatchError::Compressed(_)
        | batch::BatchError::Transactional
        | batch::BatchError::Control => ErrorCode::ValidationNotApplicable,
        batch::BatchError::TooLarge => ErrorCode::MessageTooLarge,
        _ => ErrorCode::ValidationInvalidBody,
    };
    TabaError::new(code, format!("Invalid record batch: {e}."))
}

/// `416 stream.offset-out-of-range`, with the limits of the log in the details.
pub(crate) fn key_required() -> TabaError {
    TabaError::new(
        ErrorCode::ValidationRequired,
        "A record of a compacted stream needs a key (groupId).",
    )
    .with_detail("query.groupId", ErrorCode::ValidationRequired, "Required.")
}

/// Whether any of the batches still has a record (a compaction leaves some without).
fn has_records(bytes: &[u8]) -> bool {
    Batches::new(bytes).any(|b| b.map_or(true, |(header, _)| header.record_count > 0))
}

pub fn out_of_range(offset: u64, start: u64, end: u64) -> TabaError {
    TabaError::new(
        ErrorCode::StreamOffsetOutOfRange,
        format!("Offset {offset} is outside the log, which goes from {start} to {end}."),
    )
    .with_detail(
        "earliest",
        ErrorCode::StreamOffsetOutOfRange,
        start.to_string(),
    )
    .with_detail("latest", ErrorCode::StreamOffsetOutOfRange, end.to_string())
}

/// Bytes as base64 in the JSON between nodes.
pub(crate) mod serde_bytes_base64 {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
