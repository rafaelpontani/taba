//! The compaction of a compacted stream (doc 53, "Compaction", D327): the closed segments are rewritten keeping, of
//! each key, only its newest record. Offsets never move and every batch keeps its place (a batch left without records
//! stays as a bare header), so each replica compacts its own log and a fetch between two of them still lines up.
//!
//! A pass looks at the keys of what was written since the last one (`compacted` in `partition.meta`) and removes, from
//! there back to the start, the records that a newer one of the same key replaced. A record with a null value (a
//! tombstone) replaces the older ones like any other and goes itself on a later pass, once it is older than the
//! tombstone retention.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use sha2::{Digest, Sha256};

use super::batch::{self, Batches, Records};
use super::producers::Aborted;
use super::segment::{self, Segment, SegmentWriter};
use super::{LogError, PartitionLog};

/// The extension of the file a segment is rewritten into before it replaces the segment.
const REWRITE_EXT: &str = "compacting";

/// The settings of a pass.
#[derive(Debug, Clone, Copy)]
pub struct CompactRules {
    /// How long a tombstone stays after the pass that applied it (`stream.compaction.tombstone-retention`).
    pub tombstone_retention_ms: u64,
    /// The most distinct keys one pass remembers: a log with more is compacted in several passes.
    pub max_keys: usize,
}

impl Default for CompactRules {
    fn default() -> Self {
        Self {
            tombstone_retention_ms: 24 * 3600 * 1000,
            max_keys: 1_000_000,
        }
    }
}

/// What a pass did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Compaction {
    /// Records removed.
    pub removed: u64,
    /// Segments rewritten.
    pub segments: usize,
    /// When the oldest tombstone still kept may go (ms); `None` when there is none.
    pub tombstones_due: Option<u64>,
}

/// A key as the pass remembers it: 128 bits of its SHA-256.
type KeyHash = [u8; 16];

fn hash(key: &[u8]) -> KeyHash {
    let digest = Sha256::digest(key);
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

/// What one pass knows while it rewrites.
struct Pass {
    /// The newest offset of each key seen from `from` to `to`.
    newest: HashMap<KeyHash, u64>,
    from: u64,
    to: u64,
    now_ms: u64,
    retention_ms: u64,
    removed: u64,
    /// Whether the segment being rewritten changed.
    changed: bool,
    due: Option<u64>,
    aborted: Vec<Aborted>,
}

fn is_aborted(aborted: &[Aborted], header: &batch::BatchHeader) -> bool {
    header.is_transactional()
        && aborted
            .iter()
            .any(|a| a.covers(header.producer_id, header.base_offset as u64))
}

impl Pass {
    fn keep(&mut self, offset: u64, timestamp: i64, record: &batch::Record<'_>) -> bool {
        let Some(key) = record.key else {
            return true;
        };
        if offset >= self.to {
            return true;
        }
        if self
            .newest
            .get(&hash(key))
            .is_some_and(|newest| *newest > offset)
        {
            return false;
        }
        if record.value.is_none() {
            let due = (timestamp.max(0) as u64).saturating_add(self.retention_ms);
            // Only a tombstone an earlier pass already applied goes: a reader has had that long to see it.
            if offset < self.from && due <= self.now_ms {
                return false;
            }
            let due = due.max(self.now_ms);
            self.due = Some(self.due.map_or(due, |d| d.min(due)));
        }
        true
    }
}

/// Deletes the files of a rewrite that did not finish.
pub(super) fn remove_leftovers(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == REWRITE_EXT) {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

impl PartitionLog {
    /// The end of the closed segments whose records are all before `upto`: what a pass may rewrite.
    pub fn compactable_end(&self, upto: u64) -> u64 {
        let segments = self.snapshot();
        segments[..segments.len().saturating_sub(1)]
            .iter()
            .take_while(|s| s.end() <= upto)
            .last()
            .map_or_else(|| self.start_offset(), |s| s.end())
    }

    /// The offset up to which the log went through a compaction pass.
    pub fn compacted(&self) -> u64 {
        self.lock().meta.compacted
    }

    /// One compaction pass over the closed segments whose records are all before `upto` (the end of the decided ones).
    /// Appends and reads go on meanwhile. The records of an aborted transaction go, and the ones of a committed one stop
    /// being of a transaction; the markers stay, for a reader that is between the two.
    pub fn compact(
        &self,
        upto: u64,
        now_ms: u64,
        rules: CompactRules,
    ) -> Result<Compaction, LogError> {
        let _one = self.compacting.lock().unwrap_or_else(|e| e.into_inner());
        let limit = self.compactable_end(upto);
        let start = self.start_offset();
        if limit <= start {
            return Ok(Compaction::default());
        }
        let from = self.compacted().clamp(start, limit);
        let aborted = self.aborted_between(start, limit);
        let (newest, to) = self.newest_offsets(from, limit, rules.max_keys.max(1), &aborted)?;
        let mut pass = Pass {
            newest,
            from,
            to,
            now_ms,
            retention_ms: rules.tombstone_retention_ms,
            removed: 0,
            changed: false,
            due: None,
            aborted,
        };
        let mut rewritten = 0;
        for segment in self.snapshot().iter() {
            if segment.base >= to || segment.end() > limit {
                break;
            }
            if self.rewrite(segment, &mut pass)? {
                rewritten += 1;
            }
        }
        let mut writer = self.lock();
        let compacted = to.min(self.end_offset());
        if writer.meta.compacted != compacted {
            writer.meta.compacted = compacted;
            writer.meta.write(&self.dir)?;
        }
        writer.producers.forget_aborted_before(compacted);
        drop(writer);
        Ok(Compaction {
            removed: pass.removed,
            segments: rewritten,
            tombstones_due: pass.due,
        })
    }

    /// The newest offset of each key from `from` on, and where the reading stopped: `limit`, or earlier when there are
    /// `max_keys` keys.
    fn newest_offsets(
        &self,
        from: u64,
        limit: u64,
        max_keys: usize,
        aborted: &[Aborted],
    ) -> Result<(HashMap<KeyHash, u64>, u64), LogError> {
        let mut newest = HashMap::new();
        let mut offset = from;
        while offset < limit {
            let read = self.read(offset, 1 << 20, limit)?;
            if read.bytes.is_empty() {
                break;
            }
            for item in read.batches() {
                let (header, bytes) = item?;
                if newest.len() >= max_keys {
                    return Ok((newest, header.base_offset as u64));
                }
                if header.is_control() || is_aborted(aborted, &header) {
                    continue;
                }
                for record in Records::of_batch(bytes) {
                    let record = record?;
                    if let Some(key) = record.key {
                        let at = header.base_offset as u64 + record.offset_delta as u64;
                        newest.insert(hash(key), at);
                    }
                }
            }
            offset = read.next_offset;
        }
        Ok((newest, limit))
    }

    /// Writes the segment again without the records the pass drops and puts it in the segment's place. Returns whether
    /// anything changed.
    fn rewrite(&self, segment: &Arc<Segment>, pass: &mut Pass) -> Result<bool, LogError> {
        let size = segment.size();
        let temp: PathBuf = self.dir.join(segment::file_name(segment.base, REWRITE_EXT));
        pass.changed = false;
        {
            let source = File::open(
                self.dir
                    .join(segment::file_name(segment.base, segment::LOG_EXT)),
            )?;
            let mut source = source.take(size);
            let mut out = BufWriter::new(File::create(&temp)?);
            let mut buf: Vec<u8> = Vec::new();
            let mut chunk = vec![0u8; 1 << 20];
            loop {
                let n = source.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                let mut consumed = 0;
                for item in Batches::new(&buf) {
                    let (header, bytes) = item?;
                    consumed += header.size;
                    if header.is_control() {
                        out.write_all(bytes)?;
                        continue;
                    }
                    let decided = header.is_transactional().then(|| {
                        pass.changed = true;
                        let keep = !is_aborted(&pass.aborted, &header);
                        if !keep {
                            pass.removed += u64::try_from(header.record_count).unwrap_or(0);
                        }
                        batch::settled(bytes, &header, keep)
                    });
                    let (header, bytes) = match &decided {
                        Some(plain) => (batch::parse_header(plain)?, plain.as_slice()),
                        None => (header, bytes),
                    };
                    let mut removed = 0u64;
                    let changed = batch::retain(bytes, &header, |record| {
                        let offset = header.base_offset as u64 + record.offset_delta as u64;
                        let timestamp = header.record_timestamp(record.timestamp_delta);
                        pass.keep(offset, timestamp, record)
                    })?;
                    match changed {
                        Some((smaller, count)) => {
                            removed = u64::from(count);
                            out.write_all(&smaller)?;
                        }
                        None => out.write_all(bytes)?,
                    }
                    pass.removed += removed;
                    pass.changed |= removed > 0;
                }
                buf.drain(..consumed);
            }
            let file = out.into_inner().map_err(io::IntoInnerError::into_error)?;
            file.sync_all()?;
        }
        if !pass.changed {
            fs::remove_file(&temp)?;
            return Ok(false);
        }
        self.replace(segment, size, &temp)
    }

    /// Puts the rewritten file in place of the segment, unless the segment changed meanwhile (retention or a cut).
    fn replace(&self, segment: &Arc<Segment>, size: u64, temp: &Path) -> Result<bool, LogError> {
        let writer = self.lock();
        let segments = self.snapshot();
        let at = segments
            .iter()
            .position(|s| Arc::ptr_eq(s, segment))
            .filter(|at| *at + 1 < segments.len() && segment.size() == size);
        let Some(at) = at else {
            fs::remove_file(temp)?;
            return Ok(false);
        };
        // The indexes go first: a crash from here on leaves a segment that is read again on the next open.
        segment::delete_indexes(&self.dir, segment.base)?;
        fs::rename(
            temp,
            self.dir
                .join(segment::file_name(segment.base, segment::LOG_EXT)),
        )?;
        let scan = segment::scan(
            &self.dir,
            segment.base,
            u64::MAX,
            &segment::ScanOptions {
                check_crc: false,
                index_interval: self.config.index_interval_bytes,
            },
        )?;
        SegmentWriter::open(
            &self.dir,
            segment.base,
            scan.valid_bytes,
            &scan.index,
            scan.max_timestamp,
        )?
        .sync()?;
        let fresh = Arc::new(Segment::open(
            &self.dir,
            segment.base,
            scan.valid_bytes,
            segment.end(),
            scan.max_timestamp,
            Some(scan.index),
        )?);
        let mut list: Vec<Arc<Segment>> = segments.to_vec();
        list[at] = fresh;
        let total = list.iter().map(|s| s.size()).sum();
        *self.segments.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(list);
        self.bytes.store(total, Ordering::Release);
        drop(writer);
        Ok(true)
    }
}
