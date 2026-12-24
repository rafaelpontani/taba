//! The log of a stream partition (STR-02, doc 53): segments of RecordBatch v2 on disk, in the folder
//! `${storage.dir}/<topic>/<partition>/`.
//!
//! - **One writer per partition** ([`PartitionLog::append`]): the primary validates each batch, writes its base offset
//!   and leader epoch into the header and appends it to the active segment; a replica appends the batches it fetched,
//!   offsets already set ([`PartitionLog::append_replicated`]). Several batches go in one write (group commit, D192).
//! - **Reads take no lock held across I/O** ([`PartitionLog::read`]): a snapshot of the segment list and positional
//!   reads on a shared handle. The bytes come back as they are on disk, whole batches, ready to send.
//! - **No `fsync` on the append path**: the page cache holds the bytes and the replicas give the durability. A segment
//!   is synced when it rolls and on [`PartitionLog::flush`] (drain, `stream.flush.*`), which also moves the **recovery
//!   point** in `partition.meta`. On open, every batch after the recovery point has its CRC checked and the log is cut
//!   at the first bad one; a bad batch before it is corruption, and the open fails (the node goes `failed`).
//! - **Leader epochs**: `partition.meta` keeps the epoch history (epoch → first offset), which a returning replica uses
//!   to know where to cut its log ([`PartitionLog::end_offset_for_epoch`], [`PartitionLog::truncate`]).
//! - **Retention** removes whole closed segments past the `ttl` or above `maxBytes`
//!   ([`PartitionLog::enforce_retention`]); a tiered stream also removes what is already in the bucket
//!   ([`PartitionLog::drop_oldest`]).
//! - **Producers** (`producers.rs`): the sequences, the open transactions and the aborted ones, all of them read from the
//!   batches; [`PartitionLog::stable_end`] is where the records of an open transaction begin.
//! - **Compaction** rewrites the closed segments of a compacted stream, keeping the newest record of each key
//!   ([`PartitionLog::compact`], `compact.rs`).

pub mod batch;
mod compact;
pub mod compression;
pub mod producers;
mod segment;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use serde::{Deserialize, Serialize};

use self::batch::{BatchError, BatchHeader, Batches};
pub use self::compact::{CompactRules, Compaction};
use self::producers::{Aborted, ProducerCheck, ProducerTable, ProducerView};
use self::segment::{Scan, ScanOptions, Segment, SegmentIndex, SegmentWriter};

/// The metadata file of a partition folder.
pub const META_FILE: &str = "partition.meta";
/// Version of the on-disk format of a partition folder.
pub const FORMAT_VERSION: u32 = 1;
/// Largest segment: the index keeps byte positions in 32 bits.
pub const MAX_SEGMENT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// How much of the log is read at a time to find its producers, and in all when nothing says who they are.
const PRODUCERS_BYTES: usize = 8 * 1024 * 1024;

/// How a partition log behaves (the `stream.*` keys).
#[derive(Debug, Clone)]
pub struct LogConfig {
    /// A segment rolls when the next batch would take it past this (`stream.segment.max-bytes`).
    pub segment_max_bytes: u64,
    /// A segment rolls when its first batch is older than this (`stream.segment.max-age`); 0 is never.
    pub segment_max_age_ms: u64,
    /// One offset-index entry every this many bytes (`stream.index.interval-bytes`).
    pub index_interval_bytes: u64,
    /// Largest batch accepted.
    pub max_batch_bytes: usize,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            segment_max_bytes: 256 * 1024 * 1024,
            segment_max_age_ms: 7 * 24 * 3600 * 1000,
            index_interval_bytes: 4096,
            max_batch_bytes: 16 * 1024 * 1024,
        }
    }
}

/// Errors of the log.
#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("{0}")]
    InvalidBatch(#[from] BatchError),
    #[error("offset {offset} is out of range (log from {start} to {end})")]
    OutOfRange { offset: u64, start: u64, end: u64 },
    #[error("replicated batch starts at {got}, the log ends at {expected}")]
    NotContiguous { expected: u64, got: u64 },
    #[error("corrupt log in {path}: {why}")]
    Corrupt { path: PathBuf, why: String },
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// `partition.meta`: the format, who the folder belongs to, the epoch history and the recovery point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartitionMeta {
    pub format: u32,
    pub topic_id: String,
    pub partition: u32,
    /// (epoch, first offset written in it), increasing.
    #[serde(default)]
    pub epochs: Vec<(u32, u64)>,
    /// Every batch before this offset is on disk (`fsync`); the open trusts it without checking the CRC.
    #[serde(default)]
    pub recovery_point: u64,
    /// A compacted stream: the records before this offset already went through a compaction pass.
    #[serde(default)]
    pub compacted: u64,
    /// The log has (or had) records of transactions.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transactions: bool,
}

impl PartitionMeta {
    fn read(dir: &Path) -> io::Result<Option<Self>> {
        match fs::read(dir.join(META_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Atomic replace: a temporary file, `fsync`, rename.
    fn write(&self, dir: &Path) -> io::Result<()> {
        let tmp = dir.join(format!("{META_FILE}.tmp"));
        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;
        {
            let mut file = fs::File::create(&tmp)?;
            io::Write::write_all(&mut file, &bytes)?;
            file.sync_all()?;
        }
        fs::rename(&tmp, dir.join(META_FILE))
    }
}

/// Where an appended batch went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Appended {
    pub base_offset: u64,
    pub last_offset: u64,
    /// Largest record timestamp of the batch.
    pub max_timestamp: i64,
}

/// What a read returned: whole batches as they are on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogRead {
    pub bytes: Vec<u8>,
    /// The offset to ask for next (after the last batch returned); the asked offset when nothing came.
    pub next_offset: u64,
}

impl LogRead {
    pub fn batches(&self) -> Batches<'_> {
        Batches::new(&self.bytes)
    }
}

/// The write side, under the partition's one lock.
#[derive(Debug)]
struct Writer {
    active: Arc<Segment>,
    files: SegmentWriter,
    meta: PartitionMeta,
    producers: ProducerTable,
}

/// The log of one partition.
#[derive(Debug)]
pub struct PartitionLog {
    dir: PathBuf,
    config: LogConfig,
    writer: Mutex<Writer>,
    /// Snapshot of the segments, oldest first; the last is the active one. Replaced, never changed in place.
    segments: RwLock<Arc<Vec<Arc<Segment>>>>,
    /// The offset the next batch gets (the log end).
    end: AtomicU64,
    /// Bytes of every segment.
    bytes: AtomicU64,
    /// One compaction pass at a time.
    compacting: Mutex<()>,
    /// There may be records of transactions that did not end ([`PartitionLog::stable_end`]).
    undecided: AtomicBool,
}

impl PartitionLog {
    /// Opens the partition folder `dir`, creating it empty if it does not exist, and recovers the log after a crash.
    pub fn open(
        dir: &Path,
        topic_id: &str,
        partition: u32,
        config: LogConfig,
    ) -> Result<Self, LogError> {
        let config = LogConfig {
            segment_max_bytes: config.segment_max_bytes.clamp(4096, MAX_SEGMENT_BYTES),
            ..config
        };
        fs::create_dir_all(dir)?;
        let meta = match PartitionMeta::read(dir)? {
            Some(meta) => {
                if meta.format > FORMAT_VERSION {
                    return Err(LogError::Corrupt {
                        path: dir.join(META_FILE),
                        why: format!(
                            "format {} is newer than this node knows ({FORMAT_VERSION})",
                            meta.format
                        ),
                    });
                }
                meta
            }
            None => {
                let meta = PartitionMeta {
                    format: FORMAT_VERSION,
                    topic_id: topic_id.to_owned(),
                    partition,
                    epochs: Vec::new(),
                    recovery_point: 0,
                    compacted: 0,
                    transactions: false,
                };
                meta.write(dir)?;
                meta
            }
        };
        compact::remove_leftovers(dir)?;
        let mut bases = segment::list_bases(dir)?;
        if bases.is_empty() {
            bases.push(0);
        }
        let mut segments = Vec::with_capacity(bases.len());
        let mut active_scan: Option<Scan> = None;
        let mut cut_at: Option<usize> = None;
        let last = bases.len() - 1;
        for (i, &base) in bases.iter().enumerate() {
            let next_base = bases.get(i + 1).copied();
            let after_recovery = next_base.is_none_or(|next| next > meta.recovery_point);
            // A closed segment without its time index (a compaction cut by a crash) is read again.
            let indexed = (i < last && !after_recovery)
                .then(|| last_time_entry(dir, base))
                .flatten();
            if let Some(max_timestamp) = indexed {
                // Closed and before the recovery point: trusted; indexes loaded on the first read.
                let size =
                    fs::metadata(dir.join(segment::file_name(base, segment::LOG_EXT)))?.len();
                let end = next_base.unwrap_or(base);
                segments.push(Arc::new(Segment::open(
                    dir,
                    base,
                    size,
                    end,
                    max_timestamp,
                    None,
                )?));
                continue;
            }
            let log_path = dir.join(segment::file_name(base, segment::LOG_EXT));
            if !log_path.exists() {
                fs::File::create(&log_path)?;
            }
            let scan = segment::scan(
                dir,
                base,
                u64::MAX,
                &ScanOptions {
                    check_crc: true,
                    index_interval: config.index_interval_bytes,
                },
            )?;
            if let Some((position, why)) = &scan.invalid
                && scan.end < meta.recovery_point
            {
                return Err(LogError::Corrupt {
                    path: log_path,
                    why: format!("bad batch at byte {position} before the recovery point: {why}"),
                });
            }
            let invalid = scan.invalid.is_some();
            if i == last || invalid {
                if invalid {
                    tracing::warn!(
                        event.name = "stream.log.truncated",
                        dir = %dir.display(),
                        segment = base,
                        offset = scan.end,
                        "cutting an incomplete batch at the end of the log"
                    );
                    cut_at = Some(i);
                }
                segments.push(Arc::new(Segment::open(
                    dir,
                    base,
                    scan.valid_bytes,
                    scan.end,
                    scan.max_timestamp,
                    Some(scan.index.clone()),
                )?));
                active_scan = Some(scan);
                break;
            }
            let size = scan.valid_bytes;
            segments.push(Arc::new(Segment::open(
                dir,
                base,
                size,
                scan.end,
                scan.max_timestamp,
                Some(scan.index),
            )?));
        }
        if cut_at.is_some() {
            // Segments after a cut hold bytes written after the lost ones: they go too.
            for &base in &bases[segments.len()..] {
                segment::delete_files(dir, base)?;
            }
        }
        let scan = active_scan.expect("the last segment is always scanned");
        let active = Arc::clone(segments.last().expect("at least one segment"));
        let files = SegmentWriter::open(
            dir,
            active.base,
            scan.valid_bytes,
            &scan.index,
            scan.max_timestamp,
        )?;
        let end = active.end();
        let bytes = segments.iter().map(|s| s.size()).sum();
        let mut meta = meta;
        meta.epochs.retain(|(_, start)| *start <= end);
        let log = Self {
            dir: dir.to_path_buf(),
            config,
            writer: Mutex::new(Writer {
                active,
                files,
                meta,
                producers: ProducerTable::default(),
            }),
            segments: RwLock::new(Arc::new(segments)),
            end: AtomicU64::new(end),
            bytes: AtomicU64::new(bytes),
            compacting: Mutex::new(()),
            undecided: AtomicBool::new(false),
        };
        log.read_producers(&mut log.lock())?;
        Ok(log)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The offset the next batch gets (the log end).
    pub fn end_offset(&self) -> u64 {
        self.end.load(Ordering::Acquire)
    }

    /// The first offset still in the log.
    pub fn start_offset(&self) -> u64 {
        self.snapshot().first().map_or(0, |s| s.base)
    }

    /// Bytes of every segment.
    pub fn size_bytes(&self) -> u64 {
        self.bytes.load(Ordering::Acquire)
    }

    /// Number of segment files.
    pub fn segment_count(&self) -> usize {
        self.snapshot().len()
    }

    fn snapshot(&self) -> Arc<Vec<Arc<Segment>>> {
        Arc::clone(&self.segments.read().unwrap_or_else(|e| e.into_inner()))
    }

    fn lock(&self) -> MutexGuard<'_, Writer> {
        self.writer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The current metadata (epochs and recovery point).
    pub fn meta(&self) -> PartitionMeta {
        self.lock().meta.clone()
    }

    /// The latest epoch and its first offset.
    pub fn latest_epoch(&self) -> Option<(u32, u64)> {
        self.lock().meta.epochs.last().copied()
    }

    /// Starts `epoch` at the current end (a new primary). Ignored if it is not above the latest.
    pub fn begin_epoch(&self, epoch: u32) -> io::Result<()> {
        let mut writer = self.lock();
        if writer.meta.epochs.last().is_some_and(|(e, _)| *e >= epoch) {
            return Ok(());
        }
        let end = self.end_offset();
        writer.meta.epochs.push((epoch, end));
        writer.meta.write(&self.dir)
    }

    /// Where `epoch` ends in this log: the first offset of the next epoch, or the log end when `epoch` is the latest.
    /// `None` when this log has no epoch at or before `epoch` (Kafka's `OffsetsForLeaderEpoch`).
    pub fn end_offset_for_epoch(&self, epoch: u32) -> Option<(u32, u64)> {
        let writer = self.lock();
        let epochs = &writer.meta.epochs;
        let i = epochs.partition_point(|(e, _)| *e <= epoch);
        if i == 0 {
            return None;
        }
        let found = epochs[i - 1].0;
        let end = epochs
            .get(i)
            .map_or_else(|| self.end_offset(), |(_, start)| *start);
        Some((found, end))
    }

    /// Appends batches sent by a client: each is validated, gets the next offsets and `epoch`, and they all go in one
    /// write. Returns where each went, in order. A batch that fails validation fails the whole call before any write.
    pub fn append(
        &self,
        batches: &mut [Vec<u8>],
        epoch: u32,
        now_ms: u64,
    ) -> Result<Vec<Appended>, LogError> {
        let mut headers = Vec::with_capacity(batches.len());
        for bytes in batches.iter() {
            headers.push(batch::validate(bytes, self.config.max_batch_bytes)?);
        }
        let mut writer = self.lock();
        let mut next = self.end_offset();
        let mut out = Vec::with_capacity(batches.len());
        for (bytes, header) in batches.iter_mut().zip(&mut headers) {
            batch::set_base_offset(bytes, next as i64);
            batch::set_leader_epoch(bytes, epoch as i32);
            header.base_offset = next as i64;
            header.leader_epoch = epoch as i32;
            out.push(Appended {
                base_offset: next,
                last_offset: header.last_offset() as u64,
                max_timestamp: header.max_timestamp,
            });
            next = header.last_offset() as u64 + 1;
        }
        let slices: Vec<&[u8]> = batches.iter().map(Vec::as_slice).collect();
        self.write_batches(&mut writer, &slices, &headers, now_ms)?;
        Ok(out)
    }

    /// Appends the marker of the end of a producer's transaction and returns its offset.
    pub fn append_marker(
        &self,
        producer_id: i64,
        producer_epoch: i16,
        commit: bool,
        epoch: u32,
        now_ms: u64,
    ) -> Result<u64, LogError> {
        let timestamp = i64::try_from(now_ms).unwrap_or(i64::MAX);
        let mut bytes = batch::marker(producer_id, producer_epoch, commit, timestamp);
        let mut writer = self.lock();
        let offset = self.end_offset();
        batch::set_base_offset(&mut bytes, offset as i64);
        batch::set_leader_epoch(&mut bytes, epoch as i32);
        let header = batch::parse_header(&bytes)?;
        self.write_batches(&mut writer, &[&bytes], &[header], now_ms)?;
        Ok(offset)
    }

    /// Appends bytes fetched from the primary: whole batches with offsets already set, starting at this log's end.
    /// Returns the new end.
    pub fn append_replicated(&self, bytes: &[u8], now_ms: u64) -> Result<u64, LogError> {
        let mut writer = self.lock();
        let mut expected = self.end_offset();
        let mut headers = Vec::new();
        let mut slices = Vec::new();
        let mut batches = Batches::new(bytes);
        for item in batches.by_ref() {
            let (header, slice) = item?;
            batch::validate_stored(slice, &header)?;
            if header.base_offset as u64 != expected {
                return Err(LogError::NotContiguous {
                    expected,
                    got: header.base_offset as u64,
                });
            }
            expected = header.last_offset() as u64 + 1;
            headers.push(header);
            slices.push(slice);
        }
        if !batches.remaining().is_empty() {
            return Err(BatchError::Truncated.into());
        }
        if let Some(first) = headers.first() {
            let epoch = u32::try_from(first.leader_epoch).unwrap_or(0);
            if writer.meta.epochs.last().is_none_or(|(e, _)| *e < epoch) {
                writer.meta.epochs.push((epoch, first.base_offset as u64));
                writer.meta.write(&self.dir)?;
            }
            for pair in headers.windows(2) {
                let epoch = u32::try_from(pair[1].leader_epoch).unwrap_or(0);
                if pair[1].leader_epoch > pair[0].leader_epoch
                    && writer.meta.epochs.last().is_none_or(|(e, _)| *e < epoch)
                {
                    writer.meta.epochs.push((epoch, pair[1].base_offset as u64));
                    writer.meta.write(&self.dir)?;
                }
            }
        }
        self.write_batches(&mut writer, &slices, &headers, now_ms)?;
        Ok(self.end_offset())
    }

    fn write_batches(
        &self,
        writer: &mut Writer,
        slices: &[&[u8]],
        headers: &[BatchHeader],
        now_ms: u64,
    ) -> Result<(), LogError> {
        let transactional = headers.iter().any(|h| h.is_transactional());
        if transactional && !writer.meta.transactions {
            writer.meta.transactions = true;
            writer.meta.write(&self.dir)?;
        }
        let mut start = 0;
        while start < slices.len() {
            if self.should_roll(writer, slices[start].len() as u64, now_ms) {
                self.roll(writer, headers[start].base_offset as u64)?;
            }
            // As many batches as fit in the active segment go in one write.
            let mut size = writer.files.size;
            let mut stop = start;
            while stop < slices.len()
                && (stop == start
                    || size + slices[stop].len() as u64 <= self.config.segment_max_bytes)
            {
                size += slices[stop].len() as u64;
                stop += 1;
            }
            let written_before = writer.files.size;
            if stop - start == 1 {
                writer.files.write(slices[start])?;
            } else {
                let joined = slices[start..stop].concat();
                writer.files.write(&joined)?;
            }
            let base = writer.active.base;
            let mut position = written_before;
            for header in &headers[start..stop] {
                let relative = (header.base_offset as u64 - base) as u32;
                let offset_entry = (writer.files.since_index >= self.config.index_interval_bytes)
                    .then_some((relative, position as u32));
                if offset_entry.is_some() {
                    writer.files.since_index = 0;
                }
                let time_entry = (header.max_timestamp > writer.files.max_timestamp)
                    .then_some((header.max_timestamp, relative));
                if let Some(t) = time_entry {
                    writer.files.max_timestamp = t.0;
                }
                if let Some(entry) = offset_entry {
                    writer.files.append_offset_entry(entry)?;
                }
                if let Some(entry) = time_entry {
                    writer.files.append_time_entry(entry)?;
                }
                writer.active.push_index(offset_entry, time_entry);
                writer.files.since_index += header.size as u64;
                position += header.size as u64;
            }
            for (header, bytes) in headers[start..stop].iter().zip(&slices[start..stop]) {
                writer.producers.record(header, bytes, now_ms);
            }
            // Before the end moves: a reader that sees the records also sees that they are not decided.
            if transactional {
                self.undecided
                    .store(writer.producers.has_undecided(), Ordering::Release);
            }
            writer.files.first_append_ms.get_or_insert(now_ms);
            let last = headers[stop - 1].last_offset() as u64 + 1;
            writer
                .active
                .published(writer.files.size, last, writer.files.max_timestamp);
            self.bytes
                .fetch_add(writer.files.size - written_before, Ordering::AcqRel);
            self.end.store(last, Ordering::Release);
            start = stop;
        }
        Ok(())
    }

    fn should_roll(&self, writer: &Writer, next_len: u64, now_ms: u64) -> bool {
        if writer.files.size == 0 {
            return false;
        }
        writer.files.size + next_len > self.config.segment_max_bytes
            || (self.config.segment_max_age_ms > 0
                && writer.files.first_append_ms.is_some_and(|first| {
                    now_ms.saturating_sub(first) >= self.config.segment_max_age_ms
                }))
    }

    /// Closes the active segment (`fsync`) and opens a new one at `base`.
    fn roll(&self, writer: &mut Writer, base: u64) -> Result<(), LogError> {
        writer.files.sync()?;
        writer.producers.forget_aborted_before(self.start_offset());
        writer.producers.save(&self.dir, base)?;
        let files = SegmentWriter::open(&self.dir, base, 0, &SegmentIndex::default(), i64::MIN)?;
        let segment = Arc::new(Segment::open(
            &self.dir,
            base,
            0,
            base,
            i64::MIN,
            Some(SegmentIndex::default()),
        )?);
        writer.files = files;
        writer.active = Arc::clone(&segment);
        writer.meta.recovery_point = writer.meta.recovery_point.max(base);
        writer.meta.write(&self.dir)?;
        let mut slot = self.segments.write().unwrap_or_else(|e| e.into_inner());
        let mut list = Vec::clone(&slot);
        list.push(segment);
        *slot = Arc::new(list);
        Ok(())
    }

    /// `fsync` of the active segment and a new recovery point at the log end (drain, `stream.flush.*`).
    pub fn flush(&self) -> io::Result<()> {
        let mut writer = self.lock();
        writer.files.sync()?;
        let end = self.end_offset();
        if writer.meta.recovery_point != end {
            writer.meta.recovery_point = end;
            writer.meta.write(&self.dir)?;
        }
        Ok(())
    }

    /// [`Self::flush`] and the table of the producers: a log closed like this opens without being read.
    pub fn checkpoint(&self) -> io::Result<()> {
        self.flush()?;
        self.lock().producers.save(&self.dir, self.end_offset())
    }

    /// Builds the table of the producers: the last one on disk and what the log has after it. The caller changed the log
    /// and has its lock.
    fn read_producers(&self, writer: &mut Writer) -> Result<(), LogError> {
        let (start, end) = (self.start_offset(), self.end_offset());
        let (mut offset, mut table) = match ProducerTable::load(&self.dir, end)? {
            Some((offset, table)) => (offset.max(start), table),
            None if writer.meta.transactions => (start, ProducerTable::default()),
            // A log of an earlier release: only the last batches of the producers matter.
            None => (self.near_end(PRODUCERS_BYTES), ProducerTable::default()),
        };
        while offset < end {
            let read = self.read(offset, PRODUCERS_BYTES, end)?;
            if read.bytes.is_empty() {
                break;
            }
            for item in read.batches() {
                let (header, bytes) = item?;
                if header.base_offset as u64 >= offset {
                    let at = u64::try_from(header.max_timestamp).unwrap_or(0);
                    table.record(&header, bytes, at);
                }
            }
            offset = read.next_offset;
        }
        self.undecided
            .store(table.has_undecided(), Ordering::Release);
        writer.producers = table;
        Ok(())
    }

    /// An offset about `bytes` before the end, by the average size of a record.
    fn near_end(&self, bytes: usize) -> u64 {
        let (start, end) = (self.start_offset(), self.end_offset());
        let size = self.size_bytes();
        if size <= bytes as u64 {
            return start;
        }
        let kept = bytes as f64 / size as f64;
        start + ((end - start) as f64 * (1.0 - kept)) as u64
    }

    /// Checks the batches of a producer ([`ProducerTable::check`]).
    pub fn check_producer(&self, headers: &[BatchHeader]) -> ProducerCheck {
        self.lock().producers.check(headers)
    }

    pub fn producer(&self, producer_id: i64) -> Option<ProducerView> {
        self.lock().producers.view(producer_id)
    }

    pub fn producers(&self) -> Vec<(i64, ProducerView)> {
        self.lock().producers.views()
    }

    pub fn expire_producers(&self, now_ms: u64, after_ms: u64) {
        self.lock().producers.expire(now_ms, after_ms);
    }

    /// Where the batch of a producer that writes only one is, looked for from `from_ms` on, and remembered.
    pub fn find_once(
        &self,
        producer_id: i64,
        from_ms: i64,
    ) -> Result<Option<(u64, u64)>, LogError> {
        let Some(mut offset) = self.offset_for_time(from_ms)? else {
            return Ok(None);
        };
        let end = self.end_offset();
        while offset < end {
            let read = self.read(offset, PRODUCERS_BYTES, end)?;
            if read.bytes.is_empty() {
                break;
            }
            for item in read.batches() {
                let (header, _) = item?;
                if header.producer_id == producer_id {
                    let at = (header.base_offset as u64, header.last_offset() as u64);
                    self.lock().producers.remember_once(producer_id, at);
                    return Ok(Some(at));
                }
            }
            offset = read.next_offset;
        }
        Ok(None)
    }

    /// The end of the records whose transactions all ended, of the ones before `committed` (Kafka's *last stable
    /// offset*); `committed` when no transaction is open.
    pub fn stable_end(&self, committed: u64) -> u64 {
        if !self.undecided.load(Ordering::Acquire) {
            return committed;
        }
        let mut writer = self.lock();
        let stable = writer.producers.stable_end(committed);
        self.undecided
            .store(writer.producers.has_undecided(), Ordering::Release);
        stable
    }

    /// The aborted transactions with records between the offsets.
    pub fn aborted_between(&self, from: u64, upto: u64) -> Vec<Aborted> {
        self.lock().producers.aborted_between(from, upto)
    }

    /// [`Self::read`] for who knows nothing about transactions: no markers, and no aborted records unless
    /// `with_aborted`. The batches left without records are bare headers.
    pub fn read_settled(
        &self,
        offset: u64,
        max_bytes: usize,
        upto: u64,
        with_aborted: bool,
    ) -> Result<LogRead, LogError> {
        // Before the bytes: a compaction may forget them once their records are gone.
        let aborted = if with_aborted {
            Vec::new()
        } else {
            self.aborted_between(offset, upto)
        };
        let mut read = self.read(offset, max_bytes, upto)?;
        read.bytes = batch::settle(read.bytes, |h| {
            aborted
                .iter()
                .any(|a| a.covers(h.producer_id, h.base_offset as u64))
        })?;
        Ok(read)
    }

    /// Reads whole batches from the one that holds `offset`, up to about `max_bytes` (at least one batch) and never a
    /// batch at or after `upto` (the confirmed end). `offset` equal to the end returns nothing; outside the log is
    /// [`LogError::OutOfRange`].
    pub fn read(&self, offset: u64, max_bytes: usize, upto: u64) -> Result<LogRead, LogError> {
        let segments = self.snapshot();
        let start = segments.first().map_or(0, |s| s.base);
        let end = self.end_offset();
        if offset < start || offset > end {
            return Err(LogError::OutOfRange { offset, start, end });
        }
        let upto = upto.min(end);
        let mut out = LogRead {
            bytes: Vec::new(),
            next_offset: offset,
        };
        if offset >= upto {
            return Ok(out);
        }
        let mut i = segments
            .partition_point(|s| s.base <= offset)
            .saturating_sub(1);
        while i < segments.len() {
            let segment = &segments[i];
            if let Some((position, _)) = segment.locate(offset)? {
                self.read_segment(segment, position, max_bytes, upto, &mut out)?;
                if !out.bytes.is_empty() {
                    return Ok(out);
                }
            }
            i += 1;
        }
        Ok(out)
    }

    fn read_segment(
        &self,
        segment: &Segment,
        position: u64,
        max_bytes: usize,
        upto: u64,
        out: &mut LogRead,
    ) -> Result<(), LogError> {
        let size = segment.size();
        let mut want = max_bytes.max(batch::HEADER_LEN);
        loop {
            let len = (size.saturating_sub(position)).min(want as u64) as usize;
            if len < batch::HEADER_LEN {
                return Ok(());
            }
            let mut buf = vec![0u8; len];
            let n = segment.read_at(&mut buf, position)?;
            buf.truncate(n);
            let mut keep = 0usize;
            let mut next = out.next_offset;
            let mut first_size = None;
            for item in Batches::new(&buf) {
                let (header, _) = item?;
                if header.base_offset as u64 >= upto {
                    break;
                }
                first_size.get_or_insert(header.size);
                if keep > 0 && keep + header.size > max_bytes {
                    break;
                }
                keep += header.size;
                next = header.last_offset() as u64 + 1;
            }
            if keep == 0 {
                match first_size {
                    // The first batch did not fit in what was read: read exactly it.
                    None => match batch::batch_size(&buf) {
                        Some(Ok(size)) if size > buf.len() && want < size => {
                            want = size;
                            continue;
                        }
                        _ => return Ok(()),
                    },
                    Some(_) => return Ok(()),
                }
            }
            buf.truncate(keep);
            out.bytes = buf;
            out.next_offset = next;
            return Ok(());
        }
    }

    /// The offset of the first record whose timestamp is at or after `timestamp`; `None` when every record is older
    /// (the caller uses the end).
    pub fn offset_for_time(&self, timestamp: i64) -> Result<Option<u64>, LogError> {
        let segments = self.snapshot();
        let Some(segment) = segments
            .iter()
            .find(|s| s.max_timestamp() >= timestamp && s.size() > 0)
        else {
            return Ok(None);
        };
        let relative = segment.with_index(|i| i.offset_before_time(timestamp))?;
        let mut offset = segment.base + u64::from(relative);
        let upto = segment.end();
        while offset < upto {
            let read = self.read(offset, 1 << 20, upto)?;
            if read.bytes.is_empty() {
                break;
            }
            for item in read.batches() {
                let (header, bytes) = item?;
                if header.max_timestamp < timestamp {
                    continue;
                }
                for record in batch::Records::of_batch(bytes) {
                    let record = record?;
                    if header.record_timestamp(record.timestamp_delta) >= timestamp {
                        return Ok(Some(header.base_offset as u64 + record.offset_delta as u64));
                    }
                }
            }
            offset = read.next_offset;
        }
        Ok(None)
    }

    /// Cuts what the primary says this log does not share with it: `to` is where, there, the last epoch both may have
    /// ends. When that is not before the end of this log, the primary never had the latest epoch here, so all of it
    /// goes, even with no records: otherwise the replica would ask with the same epoch, and get the same answer, forever.
    pub fn cut_diverged(&self, to: u64) -> Result<(), LogError> {
        if to < self.end_offset() {
            return self.truncate(to);
        }
        let Some((epoch, first)) = self.latest_epoch() else {
            return Ok(());
        };
        self.truncate(first)?;
        let mut writer = self.lock();
        let before = writer.meta.epochs.len();
        writer.meta.epochs.retain(|(e, _)| *e < epoch);
        if writer.meta.epochs.len() != before {
            writer.meta.write(&self.dir)?;
        }
        Ok(())
    }

    /// Cuts the log so it ends at `offset` (a batch boundary at or before it: the batch that holds `offset` goes too).
    /// The epochs that start at or after the new end are forgotten. Used by a replica that comes back and by a primary
    /// that lost its place.
    pub fn truncate(&self, offset: u64) -> Result<(), LogError> {
        let mut writer = self.lock();
        if offset >= self.end_offset() {
            return Ok(());
        }
        let segments = self.snapshot();
        let start = segments.first().map_or(0, |s| s.base);
        let offset = offset.max(start);
        let keep_count = segments.partition_point(|s| s.base <= offset).max(1);
        let mut kept: Vec<Arc<Segment>> = segments[..keep_count].to_vec();
        for segment in &segments[keep_count..] {
            segment::delete_files(&self.dir, segment.base)?;
        }
        let target = Arc::clone(kept.last().expect("at least one segment"));
        // The batch that holds `offset` goes whole: the log ends at its base.
        let position = target
            .locate(offset)?
            .map_or_else(|| target.size(), |(position, _)| position);
        let scan = segment::scan(
            &self.dir,
            target.base,
            position,
            &ScanOptions {
                check_crc: false,
                index_interval: self.config.index_interval_bytes,
            },
        )?;
        let mut files = SegmentWriter::open(
            &self.dir,
            target.base,
            scan.valid_bytes,
            &scan.index,
            scan.max_timestamp,
        )?;
        files.truncate(scan.valid_bytes)?;
        target.cut(scan.valid_bytes, scan.end);
        target.set_index(scan.index);
        let new_end = scan.end;
        writer.files = files;
        writer.active = Arc::clone(&target);
        writer.meta.epochs.retain(|(_, start)| *start < new_end);
        writer.meta.recovery_point = writer.meta.recovery_point.min(new_end);
        writer.meta.compacted = writer.meta.compacted.min(new_end);
        writer.meta.write(&self.dir)?;
        kept.truncate(keep_count);
        let bytes = kept.iter().map(|s| s.size()).sum();
        *self.segments.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(kept);
        self.bytes.store(bytes, Ordering::Release);
        self.end.store(new_end, Ordering::Release);
        self.read_producers(&mut writer)?;
        tracing::info!(
            event.name = "stream.log.truncated",
            dir = %self.dir.display(),
            offset = new_end,
            "log cut back"
        );
        Ok(())
    }

    /// Empties the log and starts it again at `start` (a replica behind the primary's retention: what it would ask
    /// for no longer exists, so it begins where the primary's log begins). The epochs go too.
    pub fn reset(&self, start: u64) -> Result<(), LogError> {
        let mut writer = self.lock();
        for segment in self.snapshot().iter() {
            segment::delete_files(&self.dir, segment.base)?;
        }
        let index = SegmentIndex::default();
        let files = SegmentWriter::open(&self.dir, start, 0, &index, i64::MIN)?;
        let active = Arc::new(Segment::open(
            &self.dir,
            start,
            0,
            start,
            i64::MIN,
            Some(index),
        )?);
        writer.files = files;
        writer.active = Arc::clone(&active);
        ProducerTable::remove_all(&self.dir)?;
        writer.producers = ProducerTable::default();
        self.undecided.store(false, Ordering::Release);
        writer.meta.epochs.clear();
        writer.meta.transactions = false;
        writer.meta.recovery_point = start;
        writer.meta.compacted = start;
        writer.meta.write(&self.dir)?;
        *self.segments.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(vec![active]);
        self.bytes.store(0, Ordering::Release);
        self.end.store(start, Ordering::Release);
        tracing::info!(
            event.name = "stream.log.reset",
            dir = %self.dir.display(),
            offset = start,
            "log emptied to start again"
        );
        Ok(())
    }

    /// Removes closed segments, oldest first, while the newest record of the segment is older than `ttl_ms` or the
    /// log without it is still at or above `max_bytes`. The active segment always stays. Returns the segments removed.
    pub fn enforce_retention(
        &self,
        now_ms: u64,
        ttl_ms: Option<u64>,
        max_bytes: Option<u64>,
    ) -> io::Result<usize> {
        self.remove_oldest(now_ms, ttl_ms, max_bytes, u64::MAX)
    }

    /// The local retention of a tiered stream: as [`Self::enforce_retention`], but only segments whose every record is
    /// before `below` (what the bucket already has) may go.
    pub fn enforce_local_retention(
        &self,
        now_ms: u64,
        ttl_ms: Option<u64>,
        max_bytes: Option<u64>,
        below: u64,
    ) -> io::Result<usize> {
        self.remove_oldest(now_ms, ttl_ms, max_bytes, below)
    }

    fn remove_oldest(
        &self,
        now_ms: u64,
        ttl_ms: Option<u64>,
        max_bytes: Option<u64>,
        below: u64,
    ) -> io::Result<usize> {
        let _writer = self.lock();
        let segments = self.snapshot();
        let mut total = segments.iter().map(|s| s.size()).sum::<u64>();
        let mut removed = 0;
        for segment in &segments[..segments.len().saturating_sub(1)] {
            let expired = ttl_ms.is_some_and(|ttl| {
                segment.max_timestamp() != i64::MIN
                    && (segment.max_timestamp().max(0) as u64).saturating_add(ttl) < now_ms
            });
            let too_big = max_bytes.is_some_and(|max| total - segment.size() >= max);
            if !(expired || too_big) || segment.end() > below {
                break;
            }
            total -= segment.size();
            removed += 1;
        }
        self.cut_front(&segments, removed)?;
        Ok(removed)
    }

    /// Removes the oldest closed segment if every record of it is before `below` (a full disk: what the bucket has can
    /// leave). Returns the bytes freed; 0 when nothing can go.
    pub fn drop_oldest(&self, below: u64) -> io::Result<u64> {
        let _writer = self.lock();
        let segments = self.snapshot();
        match segments.first() {
            Some(first) if segments.len() > 1 && first.end() <= below => {
                let size = first.size();
                self.cut_front(&segments, 1)?;
                Ok(size)
            }
            _ => Ok(0),
        }
    }

    /// Removes the `count` oldest segments of `segments`, the current list; the caller holds the writer lock.
    fn cut_front(&self, segments: &[Arc<Segment>], count: usize) -> io::Result<()> {
        if count == 0 {
            return Ok(());
        }
        let list: Vec<Arc<Segment>> = segments[count..].to_vec();
        let total = list.iter().map(|s| s.size()).sum();
        *self.segments.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(list);
        self.bytes.store(total, Ordering::Release);
        for segment in &segments[..count] {
            segment::delete_files(&self.dir, segment.base)?;
        }
        Ok(())
    }
}

/// The largest timestamp recorded in the time index of a closed segment (its last entry).
fn last_time_entry(dir: &Path, base: u64) -> Option<i64> {
    let bytes = fs::read(dir.join(segment::file_name(base, segment::TIME_INDEX_EXT))).ok()?;
    let entry = bytes.len().checked_sub(12).map(|at| &bytes[at..at + 8])?;
    let mut t = [0u8; 8];
    t.copy_from_slice(entry);
    Some(i64::from_be_bytes(t))
}

#[cfg(test)]
mod tests;
