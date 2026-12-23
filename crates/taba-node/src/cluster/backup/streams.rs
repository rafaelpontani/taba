//! The streams in the bucket (doc 53, "S3 backup and tiered storage", D300).
//!
//! The **primary** of a partition is its only writer: it sends pieces of its log, as on disk, from where the bucket
//! ends to the confirmed end, closed by `backup.segment.max-bytes` or `backup.segment.max-age` (the most a total loss
//! takes). The name of each object says what it covers ([`keys::stream_segment`]), so any node learns what the bucket
//! has from a listing. The committed offsets of the partition's groups go to one object per partition, every
//! `backup.meta.interval`. Retention deletes the oldest objects (the newest always stays: it says where the bucket
//! ends).
//!
//! The same objects serve the **reads before the disk's first offset** (tiered storage, or a disk that was full) and
//! bring a partition back: before a node leads one, it looks at the bucket and downloads what it does not have
//! ([`Tier::prepare`]). Nothing here is on the publication path, and with S3 down a partition is led with what the
//! cluster has.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use futures_util::future::BoxFuture;

use super::{Backup, lock};
use crate::core::error::{ErrorCode, TabaError};
use crate::core::topic::{StreamSpec, TopicDefinition};
use crate::engine::log::{Committed, Isolation, Partition, PartitionKey, Tier};
use crate::storage::backup::keys::{self, StreamSegment};
use crate::storage::backup::{ObjectInfo, StoreError};
use crate::storage::log::LogRead;
use crate::storage::log::batch::{self, Batches, Records};

/// How long a node about to lead a partition waits for the listing of the bucket.
const LIST_WAIT: Duration = Duration::from_secs(5);
/// How long the upload waits after S3 failed, before trying again.
const RETRY_AFTER: Duration = Duration::from_secs(2);
/// The objects kept in memory for the readers: one reading through an object does not download it again.
const CACHED_OBJECTS: usize = 4;

/// One object of a partition in the bucket.
#[derive(Debug, Clone)]
struct RemoteSegment {
    key: String,
    name: StreamSegment,
    bytes: u64,
}

/// What is known of one partition in the bucket.
#[derive(Debug, Default)]
struct RemoteLog {
    /// Oldest first.
    segments: Vec<RemoteSegment>,
    /// Since when confirmed records wait to be sent.
    waiting_since: Option<Instant>,
    /// The groups' offsets as last written.
    offsets: BTreeMap<String, Committed>,
}

impl RemoteLog {
    fn end(&self) -> u64 {
        self.segments.last().map_or(0, |s| s.name.last + 1)
    }
}

/// What the backup keeps about the streams.
#[derive(Default)]
pub(crate) struct StreamState {
    logs: Mutex<HashMap<PartitionKey, RemoteLog>>,
    cache: Mutex<VecDeque<(String, Arc<Vec<u8>>)>>,
    /// One upload pass at a time (the background, the flush, the drain).
    pass: tokio::sync::Mutex<()>,
    retry_at: Mutex<Option<Instant>>,
}

fn unavailable() -> TabaError {
    TabaError::new(
        ErrorCode::StreamRemoteUnavailable,
        "These records are only in the S3 backup, which did not answer.",
    )
    .with_retry_after(5)
}

fn not_back_yet() -> TabaError {
    TabaError::new(
        ErrorCode::StreamPrimaryUnavailable,
        "The partition is coming back from the S3 backup.",
    )
    .with_retry_after(1)
}

/// The segments of a listing, oldest first. Two primaries may have sent the same records: an object that adds nothing
/// is left out.
fn segments_listed(listed: Vec<ObjectInfo>) -> Vec<RemoteSegment> {
    let mut segments: Vec<RemoteSegment> = listed
        .into_iter()
        .filter_map(|o| {
            keys::parse_stream_segment(&o.key).map(|name| RemoteSegment {
                key: o.key,
                name,
                bytes: o.size,
            })
        })
        .collect();
    segments.sort_by_key(|s| (s.name.first, s.name.last, s.name.epoch));
    let mut end = 0;
    segments.retain(|s| {
        let adds = s.name.last >= end;
        if adds {
            end = s.name.last + 1;
        }
        adds
    });
    segments
}

/// Of `segments[start..]`, the first one a tiered stream's disk would still keep (the newest always counts).
fn first_kept_on_disk(
    spec: &StreamSpec,
    segments: &[RemoteSegment],
    mut start: usize,
    now_ms: u64,
) -> usize {
    if let Some(ttl) = spec.local_ttl {
        let ttl_ms = ttl.saturating_mul(1000);
        while start + 1 < segments.len()
            && segments[start].name.newest.saturating_add(ttl_ms) < now_ms
        {
            start += 1;
        }
    }
    if let Some(max) = spec.local_max_bytes {
        let mut total: u64 = segments.iter().skip(start).map(|s| s.bytes).sum();
        while start + 1 < segments.len() && total - segments[start].bytes >= max {
            total -= segments[start].bytes;
            start += 1;
        }
    }
    start
}

/// The backup as the stream engine sees it. Weak: the engine does not keep the backup alive.
pub(super) struct StreamTier(pub Weak<Backup>);

impl Tier for StreamTier {
    fn prepare<'a>(
        &'a self,
        partition: &'a Arc<Partition>,
    ) -> BoxFuture<'a, Result<(), TabaError>> {
        Box::pin(async move {
            match self.0.upgrade() {
                Some(backup) => backup.prepare_partition(partition).await,
                None => Ok(()),
            }
        })
    }

    fn first_offset(&self, key: &PartitionKey) -> Option<u64> {
        let backup = self.0.upgrade()?;
        let logs = lock(&backup.stream_state.logs);
        logs.get(key)?.segments.first().map(|s| s.name.first)
    }

    fn uploaded(&self, key: &PartitionKey) -> Option<u64> {
        let backup = self.0.upgrade()?;
        let logs = lock(&backup.stream_state.logs);
        logs.get(key).map(RemoteLog::end)
    }

    fn read<'a>(
        &'a self,
        key: &'a PartitionKey,
        offset: u64,
        max_bytes: usize,
    ) -> BoxFuture<'a, Result<LogRead, TabaError>> {
        Box::pin(async move {
            let backup = self.0.upgrade().ok_or_else(unavailable)?;
            backup.read_remote(key, offset, max_bytes).await
        })
    }

    fn offset_for_time<'a>(
        &'a self,
        key: &'a PartitionKey,
        timestamp: i64,
    ) -> BoxFuture<'a, Result<Option<u64>, TabaError>> {
        Box::pin(async move {
            let backup = self.0.upgrade().ok_or_else(unavailable)?;
            backup.remote_offset_for_time(key, timestamp).await
        })
    }
}

impl Backup {
    /// The streams' own background loop, apart from the queues' one: a long upload does not delay the heartbeat.
    pub(super) async fn run_streams(self: Arc<Self>) {
        let mut upload = tokio::time::interval(Duration::from_millis(500));
        let mut meta = tokio::time::interval(self.rules.meta_interval);
        let mut retention = tokio::time::interval(self.rules.reconcile_interval);
        for ticker in [&mut upload, &mut meta, &mut retention] {
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        }
        meta.reset();
        retention.reset();
        loop {
            tokio::select! {
                () = self.cancel.cancelled() => return,
                _ = upload.tick() => { self.stream_upload_pass(false).await; }
                _ = meta.tick() => { self.stream_offsets_pass().await; }
                _ = retention.tick() => { self.stream_retention_pass().await; }
            }
        }
    }

    /// Lists what the bucket has of the partition and remembers it.
    async fn load_remote(&self, partition: &Partition) -> Result<(), ()> {
        let key = &partition.key;
        let prefix = keys::partition_prefix(&partition.topic, &key.topic_id, key.partition);
        let listed = match tokio::time::timeout(LIST_WAIT, self.store.list(&prefix)).await {
            Ok(listed) => listed,
            Err(_) => Err(StoreError::Unavailable("the listing took too long".into())),
        };
        self.note("LIST of a stream partition", &listed);
        let segments = segments_listed(listed.map_err(|_| ())?);
        lock(&self.stream_state.logs).insert(
            key.clone(),
            RemoteLog {
                segments,
                ..RemoteLog::default()
            },
        );
        Ok(())
    }

    /// Before this node leads the partition: looks at the bucket and, when it goes further than the log here (what
    /// every node that had it lost), brings the difference back. The groups' offsets of the bucket are read too: the
    /// replication of an offset may not have reached this node before the leadership did.
    async fn prepare_partition(&self, partition: &Arc<Partition>) -> Result<(), TabaError> {
        let restoring = self.restoring.load(Ordering::SeqCst);
        // What an earlier leadership saw may be old.
        lock(&self.stream_state.logs).remove(&partition.key);
        let s3_down = {
            let runtime = lock(&self.runtime);
            !runtime.s3_ok && runtime.last_error.is_some()
        };
        // With S3 down the partition is led with what the cluster has: the backup never holds a publication. Only a
        // restore insists, because there the bucket is all there is.
        if s3_down && !restoring {
            return Ok(());
        }
        if self.load_remote(partition).await.is_err() {
            return if restoring {
                Err(not_back_yet())
            } else {
                Ok(())
            };
        }
        let segments = lock(&self.stream_state.logs)
            .get(&partition.key)
            .map(|log| log.segments.clone())
            .unwrap_or_default();
        if segments.is_empty() {
            return Ok(());
        }
        let end = partition.log.end_offset();
        let behind = segments.last().is_some_and(|s| s.name.last >= end);
        if behind {
            self.bring_back(partition, &segments).await?;
        }
        match self.read_offsets(partition, behind).await {
            Err(()) if restoring || behind => Err(not_back_yet()),
            _ => Ok(()),
        }
    }

    /// The groups' offsets of the bucket: all of them move forward on a partition that was behind the bucket; else
    /// only the groups this node does not know come.
    async fn read_offsets(&self, partition: &Partition, behind: bool) -> Result<(), ()> {
        let key = &partition.key;
        let object = self
            .store
            .get(&keys::stream_offsets(
                &partition.topic,
                &key.topic_id,
                key.partition,
            ))
            .await;
        self.note("GET of the groups' offsets", &object);
        let Some(object) = object.map_err(|_| ())? else {
            return Ok(());
        };
        let Ok(offsets) = serde_json::from_slice::<BTreeMap<String, Committed>>(&object.body)
        else {
            tracing::warn!(topic = %partition.topic, partition = key.partition, "backup: the groups' offsets in S3 cannot be read");
            return Ok(());
        };
        let list: Vec<(String, Committed)> = offsets.iter().map(|(g, c)| (g.clone(), *c)).collect();
        self.streams.restore_offsets(partition, &list, behind);
        if let Some(log) = lock(&self.stream_state.logs).get_mut(key) {
            log.offsets = offsets;
        }
        Ok(())
    }

    /// Downloads into the log what the bucket has after its end. A tiered stream only brings back what its disk would
    /// keep.
    async fn bring_back(
        &self,
        partition: &Arc<Partition>,
        segments: &[RemoteSegment],
    ) -> Result<(), TabaError> {
        let topic = partition.topic.clone();
        let from = partition.log.end_offset();
        let mut start = segments.partition_point(|s| s.name.last < from);
        let definition = self.topics.definition(&topic);
        if let Some(spec) = definition.as_ref().and_then(TopicDefinition::stream) {
            start = first_kept_on_disk(spec, segments, start, self.clock.now_millis());
        }
        for segment in &segments[start..] {
            let object = self.store.get(&segment.key).await;
            self.note("GET of a stream segment", &object);
            let Some(object) = object.map_err(|_| not_back_yet())? else {
                continue;
            };
            // The batches the log already has are skipped: objects may overlap.
            let end = partition.log.end_offset();
            let mut skip = 0;
            let mut first = None;
            for item in Batches::new(&object.body) {
                let Ok((header, _)) = item else {
                    break;
                };
                if (header.base_offset as u64) < end {
                    skip += header.size;
                } else {
                    first = Some(header.base_offset as u64);
                    break;
                }
            }
            let Some(first) = first else {
                continue;
            };
            // What is missing before this object is not coming (or stays only in the bucket).
            if first > end {
                self.streams.restore_from(partition, first)?;
            }
            self.streams
                .restore_batches(partition, &object.body[skip..])?;
        }
        let key = &partition.key;
        let records = partition.log.end_offset().saturating_sub(from);
        self.counters
            .stream_records_restored
            .fetch_add(records, Ordering::Relaxed);
        tracing::warn!(
            event.name = "stream.partition.restored",
            topic = %topic,
            partition = key.partition,
            from,
            to = partition.log.end_offset(),
            "backup: the partition came back from S3"
        );
        Ok(())
    }

    /// An object's bytes, from the last ones read or from the bucket.
    async fn object(&self, key: &str) -> Result<Arc<Vec<u8>>, TabaError> {
        let cached = lock(&self.stream_state.cache)
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, body)| Arc::clone(body));
        if let Some(body) = cached {
            return Ok(body);
        }
        let object = self.store.get(key).await;
        self.note("GET of a stream segment", &object);
        let Some(object) = object.map_err(|_| unavailable())? else {
            return Err(unavailable());
        };
        for item in Batches::new(&object.body) {
            let intact = item.and_then(|(header, bytes)| batch::validate_stored(bytes, &header));
            if let Err(e) = intact {
                tracing::error!(key, error = %e, "backup: a stream segment in S3 is damaged");
                return Err(TabaError::internal());
            }
        }
        let body = Arc::new(object.body);
        let mut cache = lock(&self.stream_state.cache);
        cache.push_front((key.to_owned(), Arc::clone(&body)));
        cache.truncate(CACHED_OBJECTS);
        Ok(body)
    }

    async fn read_remote(
        &self,
        partition: &PartitionKey,
        offset: u64,
        max_bytes: usize,
    ) -> Result<LogRead, TabaError> {
        let key = {
            let logs = lock(&self.stream_state.logs);
            let log = logs.get(partition).ok_or_else(unavailable)?;
            let at = log.segments.partition_point(|s| s.name.last < offset);
            log.segments.get(at).map(|s| s.key.clone())
        };
        let mut read = LogRead {
            bytes: Vec::new(),
            next_offset: offset,
        };
        let Some(key) = key else {
            return Ok(read);
        };
        let body = self.object(&key).await?;
        for item in Batches::new(&body) {
            let (header, bytes) = item.map_err(|_| TabaError::internal())?;
            if (header.last_offset() as u64) < offset {
                continue;
            }
            if !read.bytes.is_empty() && read.bytes.len() + bytes.len() > max_bytes {
                break;
            }
            read.bytes.extend_from_slice(bytes);
            read.next_offset = header.last_offset() as u64 + 1;
        }
        Ok(read)
    }

    async fn remote_offset_for_time(
        &self,
        partition: &PartitionKey,
        timestamp: i64,
    ) -> Result<Option<u64>, TabaError> {
        let key = {
            let logs = lock(&self.stream_state.logs);
            let log = logs.get(partition).ok_or_else(unavailable)?;
            log.segments
                .iter()
                .find(|s| i64::try_from(s.name.newest).unwrap_or(i64::MAX) >= timestamp)
                .map(|s| s.key.clone())
        };
        let Some(key) = key else {
            return Ok(None);
        };
        let body = self.object(&key).await?;
        for item in Batches::new(&body) {
            let (header, bytes) = item.map_err(|_| TabaError::internal())?;
            if header.max_timestamp < timestamp {
                continue;
            }
            for record in Records::of_batch(bytes) {
                let record = record.map_err(|_| TabaError::internal())?;
                if header.record_timestamp(record.timestamp_delta) >= timestamp {
                    return Ok(Some(header.base_offset as u64 + record.offset_delta as u64));
                }
            }
        }
        Ok(None)
    }

    /// Sends what the partitions this node leads have beyond the bucket: a piece goes up when it is full or old
    /// enough; with `force` (flush, drain), everything confirmed goes now. Returns how many objects went up.
    pub(crate) async fn stream_upload_pass(&self, force: bool) -> u64 {
        let _one = self.stream_state.pass.lock().await;
        if !self.topology.is_active() {
            return 0;
        }
        let retry_at = *lock(&self.stream_state.retry_at);
        if !force && retry_at.is_some_and(|at| Instant::now() < at) {
            return 0;
        }
        *lock(&self.stream_state.retry_at) = None;
        let mut sent = 0;
        for definition in self.topics.streams() {
            let Some(spec) = definition.stream() else {
                continue;
            };
            for number in 0..spec.partitions {
                let led = self
                    .streams
                    .lead(&definition.name, &definition.id, number)
                    .await;
                let Ok(Some(partition)) = led else {
                    continue;
                };
                match self.upload_partition(&partition, force).await {
                    Ok(count) => sent += count,
                    Err(()) => {
                        *lock(&self.stream_state.retry_at) = Some(Instant::now() + RETRY_AFTER);
                        return sent;
                    }
                }
            }
        }
        sent
    }

    async fn upload_partition(&self, partition: &Partition, force: bool) -> Result<u64, ()> {
        let known = lock(&self.stream_state.logs).contains_key(&partition.key);
        if !known {
            self.load_remote(partition).await?;
        }
        let max_bytes = usize::try_from(self.rules.segment_max_bytes).unwrap_or(usize::MAX);
        let mut sent = 0;
        loop {
            // Only what was committed goes, as plain records: the bucket knows nothing of transactions.
            let committed = partition.readable_end(Isolation::Committed);
            let uploaded = lock(&self.stream_state.logs)
                .get(&partition.key)
                .map_or(0, RemoteLog::end);
            // What retention (or an eviction) took before it was sent is not coming back.
            let mut offset = uploaded.max(partition.log.start_offset());
            if offset >= committed {
                self.note_waiting(&partition.key, false);
                return Ok(sent);
            }
            let old = self.note_waiting(&partition.key, true) >= self.rules.segment_max_age;
            let mut piece = Vec::new();
            while offset < committed && piece.len() < max_bytes {
                let read = match partition.log.read_settled(
                    offset,
                    max_bytes - piece.len(),
                    committed,
                    false,
                ) {
                    Ok(read) => read,
                    Err(e) => {
                        tracing::warn!(error = %e, topic = %partition.topic, "backup: could not read a partition to send it");
                        return Ok(sent);
                    }
                };
                if read.bytes.is_empty() {
                    break;
                }
                piece.extend_from_slice(&read.bytes);
                offset = read.next_offset;
            }
            if piece.is_empty() || !(force || old || piece.len() >= max_bytes) {
                return Ok(sent);
            }
            self.send_piece(partition, piece).await?;
            sent += 1;
        }
    }

    /// Since how long the partition has records waiting; `waiting: false` forgets it.
    fn note_waiting(&self, key: &PartitionKey, waiting: bool) -> Duration {
        let mut logs = lock(&self.stream_state.logs);
        let Some(log) = logs.get_mut(key) else {
            return Duration::ZERO;
        };
        if !waiting {
            log.waiting_since = None;
            return Duration::ZERO;
        }
        log.waiting_since.get_or_insert_with(Instant::now).elapsed()
    }

    async fn send_piece(&self, partition: &Partition, piece: Vec<u8>) -> Result<(), ()> {
        let mut name: Option<StreamSegment> = None;
        for item in Batches::new(&piece) {
            let (header, _) = item.map_err(|_| ())?;
            let segment = name.get_or_insert(StreamSegment {
                first: header.base_offset as u64,
                last: 0,
                newest: 0,
                epoch: u32::try_from(header.leader_epoch).unwrap_or(0),
            });
            segment.last = header.last_offset() as u64;
            segment.newest = segment
                .newest
                .max(u64::try_from(header.max_timestamp).unwrap_or(0));
        }
        let name = name.ok_or(())?;
        let key = &partition.key;
        let object = keys::stream_segment(&partition.topic, &key.topic_id, key.partition, name);
        let bytes = piece.len() as u64;
        let put = self.store.put(&object, piece).await;
        self.note("PUT of a stream segment", &put);
        put.map_err(|_| ())?;
        if let Some(log) = lock(&self.stream_state.logs).get_mut(key) {
            log.segments.push(RemoteSegment {
                key: object,
                name,
                bytes,
            });
            log.waiting_since = None;
        }
        self.counters
            .stream_segments_uploaded
            .fetch_add(1, Ordering::Relaxed);
        self.counters
            .bytes_uploaded
            .fetch_add(bytes, Ordering::Relaxed);
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.backup.stream_segment_sent",
            node = %self.node_id(),
            "messaging.destination.name" = %partition.topic,
            "messaging.destination.partition.id" = key.partition,
            last = name.last,
        }, "a stream segment was sent to S3");
        Ok(())
    }

    /// Writes the groups' offsets of the partitions this node leads that changed. Returns whether every write worked.
    pub(crate) async fn stream_offsets_pass(&self) -> bool {
        if !self.topology.is_active() {
            return true;
        }
        let mut ok = true;
        for partition in self.streams.leading() {
            let offsets: BTreeMap<String, Committed> =
                self.streams.group_offsets(&partition).into_iter().collect();
            let changed = lock(&self.stream_state.logs)
                .get(&partition.key)
                .is_some_and(|log| log.offsets != offsets);
            if !changed {
                continue;
            }
            let key = &partition.key;
            let Ok(body) = serde_json::to_vec(&offsets) else {
                continue;
            };
            let object = keys::stream_offsets(&partition.topic, &key.topic_id, key.partition);
            let put = self.store.put(&object, body).await;
            self.note("PUT of the groups' offsets", &put);
            if put.is_err() {
                ok = false;
                continue;
            }
            if let Some(log) = lock(&self.stream_state.logs).get_mut(key) {
                log.offsets = offsets;
            }
        }
        ok
    }

    /// Deletes from the bucket what the retention of each stream this node leads passed.
    pub(crate) async fn stream_retention_pass(&self) {
        if !self.topology.is_active() || self.restoring.load(Ordering::SeqCst) {
            return;
        }
        let now = self.clock.now_millis();
        for partition in self.streams.leading() {
            let Some(definition) = self.topics.definition(&partition.topic) else {
                continue;
            };
            let Some(spec) = definition.stream().filter(|s| s.cleanup.deletes()) else {
                continue;
            };
            let ttl_ms = spec
                .ttl
                .unwrap_or(self.streams.rules().ttl_default_secs)
                .saturating_mul(1000);
            let gone: Vec<String> = {
                let logs = lock(&self.stream_state.logs);
                let Some(log) = logs.get(&partition.key) else {
                    continue;
                };
                let mut total: u64 = log.segments.iter().map(|s| s.bytes).sum();
                log.segments[..log.segments.len().saturating_sub(1)]
                    .iter()
                    .take_while(|s| {
                        let expired = s.name.newest.saturating_add(ttl_ms) < now;
                        let too_big = spec.max_bytes.is_some_and(|max| total - s.bytes >= max);
                        total -= s.bytes;
                        expired || too_big
                    })
                    .map(|s| s.key.clone())
                    .collect()
            };
            for key in gone {
                let deleted = self.store.delete(&key).await;
                self.note("DELETE of an expired stream segment", &deleted);
                if deleted.is_err() {
                    break;
                }
                if let Some(log) = lock(&self.stream_state.logs).get_mut(&partition.key) {
                    log.segments.retain(|s| s.key != key);
                }
                self.counters
                    .segments_deleted
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// The confirmed records of the partitions this node leads that the bucket does not have yet.
    pub(crate) fn stream_pending(&self) -> u64 {
        let leading = self.streams.leading();
        let logs = lock(&self.stream_state.logs);
        leading
            .iter()
            .map(|partition| {
                let uploaded = logs.get(&partition.key).map_or(0, RemoteLog::end);
                partition
                    .committed()
                    .saturating_sub(uploaded.max(partition.log.start_offset()))
            })
            .sum()
    }

    /// A removed stream: nothing of it stays in memory.
    pub(super) fn forget_stream(&self, topic_id: &str) {
        lock(&self.stream_state.logs).retain(|key, _| key.topic_id != topic_id);
    }

    /// Brings back the partitions of the restored streams (taking each over looks in the bucket). Returns the records
    /// read from it.
    pub(super) async fn restore_streams(&self, definitions: &[TopicDefinition]) -> u64 {
        let before = self
            .counters
            .stream_records_restored
            .load(Ordering::Relaxed);
        for definition in definitions {
            let Some(spec) = definition.stream() else {
                continue;
            };
            for number in 0..spec.partitions {
                while !self.cancel.is_cancelled() {
                    let led = self
                        .streams
                        .lead(&definition.name, &definition.id, number)
                        .await;
                    let Err(e) = led else {
                        break;
                    };
                    tracing::warn!(topic = %definition.name, partition = number, error = %e.message, "backup: the partition is not back yet; trying again");
                    tokio::time::sleep(RETRY_AFTER / 4).await;
                }
            }
        }
        self.counters
            .stream_records_restored
            .load(Ordering::Relaxed)
            - before
    }
}
