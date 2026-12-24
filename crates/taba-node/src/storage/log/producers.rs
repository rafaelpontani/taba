//! The producers of a partition, as its log tells them (D298, doc 55): per `producerId`, the epoch, the last sequence, the
//! offsets of the last [`RECENT`] batches and the transaction it has open. From the same batches come where the
//! **undecided** records begin (the *last stable offset*, [`ProducerTable::stable_end`]) and which transactions were
//! **aborted**.
//!
//! Everything here follows from the bytes of the log, so every replica has the same. The table is written next to the
//! segments when one rolls and on a clean stop (`<offset>.producers`); an open or a cut starts from the last one before
//! the end and reads only what comes after it.
//!
//! A producer of a single batch ([`ONCE`]: what the coordinator of a native transaction writes) is not kept in the table,
//! or there would be one for each transaction: the last [`ONCE_KEPT`] are remembered, and an older one is looked for in
//! the log.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::batch::{self, BatchHeader};

/// Batches remembered per producer, as in Kafka.
pub const RECENT: usize = 5;
/// The bit of the `producerId` of a producer that writes one batch and no more.
pub const ONCE: i64 = 1 << 61;
/// How many of them are remembered.
const ONCE_KEPT: usize = 100_000;
/// The extension of a table on disk.
const TABLE_EXT: &str = "producers";
/// The tables kept on disk: the last one, and one more for a log that is cut before it.
const TABLES_KEPT: usize = 2;

/// Whether the producer writes a single batch.
pub fn is_once(producer_id: i64) -> bool {
    producer_id >= 0 && producer_id & ONCE != 0
}

/// A batch a producer wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Written {
    first_sequence: i32,
    last_sequence: i32,
    base: u64,
    last: u64,
}

/// A transaction with records in the partition and no marker yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    first: u64,
    /// The time of its first batch.
    since_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    epoch: i16,
    last_sequence: i32,
    recent: VecDeque<Written>,
    /// When it wrote last.
    at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open: Option<Open>,
    /// Where the marker of its last transaction is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    marker: Option<u64>,
}

/// An aborted transaction: the records of the producer from `first` to the marker in `last` do not count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aborted {
    pub producer_id: i64,
    pub first: u64,
    pub last: u64,
}

impl Aborted {
    /// Whether the batch the producer wrote at `offset` is of this transaction.
    pub fn covers(&self, producer_id: i64, offset: u64) -> bool {
        self.producer_id == producer_id && self.first <= offset && offset < self.last
    }
}

/// What to do with the batches of a producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProducerCheck {
    Append,
    /// Already written: the original offsets of each batch.
    Duplicate(Vec<(u64, u64)>),
    OutOfOrder {
        expected: i32,
        got: i32,
    },
    /// Another instance of the producer took its place, with this epoch.
    Fenced {
        epoch: i16,
    },
    /// A batch outside a transaction, of a producer that has one open.
    InTransaction,
}

/// What the partition knows of a producer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProducerView {
    pub epoch: i16,
    pub last_sequence: i32,
    pub at_ms: u64,
    /// The first offset of its open transaction, and since when.
    pub open: Option<(u64, u64)>,
    pub marker: Option<u64>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProducerTable {
    map: HashMap<i64, Entry>,
    /// The first offset of each transaction whose records the readers may not have yet: open, or ended by the marker
    /// at the offset while the quorum has not confirmed it.
    undecided: BTreeMap<u64, Option<u64>>,
    /// In the order of the markers.
    aborted: VecDeque<Aborted>,
    #[serde(skip)]
    once: HashMap<i64, (u64, u64)>,
    #[serde(skip)]
    once_order: VecDeque<i64>,
}

fn last_sequence(header: &BatchHeader) -> i32 {
    header.base_sequence.wrapping_add(header.last_offset_delta)
}

fn table_path(dir: &Path, offset: u64) -> PathBuf {
    dir.join(super::segment::file_name(offset, TABLE_EXT))
}

/// The offsets of the tables in the folder, the newest first.
fn tables(dir: &Path) -> io::Result<Vec<u64>> {
    let mut found: Vec<u64> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == TABLE_EXT)
            && let Some(offset) = path.file_stem().and_then(|s| s.to_str()?.parse().ok())
        {
            found.push(offset);
        }
    }
    found.sort_unstable_by(|a, b| b.cmp(a));
    Ok(found)
}

impl ProducerTable {
    /// Checks the batches of a request (all of the same producer and partition, in order).
    pub fn check(&self, headers: &[BatchHeader]) -> ProducerCheck {
        let Some(first) = headers.first() else {
            return ProducerCheck::Append;
        };
        if first.producer_id < 0 {
            return ProducerCheck::Append;
        }
        if is_once(first.producer_id) {
            return self
                .once
                .get(&first.producer_id)
                .map_or(ProducerCheck::Append, |at| {
                    ProducerCheck::Duplicate(vec![*at])
                });
        }
        let Some(entry) = self.map.get(&first.producer_id) else {
            return ProducerCheck::Append;
        };
        if first.producer_epoch < entry.epoch {
            return ProducerCheck::Fenced { epoch: entry.epoch };
        }
        if first.producer_epoch > entry.epoch {
            return ProducerCheck::Append;
        }
        let duplicates: Vec<(u64, u64)> = headers
            .iter()
            .filter_map(|h| {
                entry
                    .recent
                    .iter()
                    .find(|w| {
                        w.first_sequence == h.base_sequence && w.last_sequence == last_sequence(h)
                    })
                    .map(|w| (w.base, w.last))
            })
            .collect();
        if !duplicates.is_empty() {
            return ProducerCheck::Duplicate(duplicates);
        }
        let expected = entry.last_sequence.wrapping_add(1);
        if first.base_sequence != expected {
            return ProducerCheck::OutOfOrder {
                expected,
                got: first.base_sequence,
            };
        }
        if entry.open.is_some() && !first.is_transactional() {
            return ProducerCheck::InTransaction;
        }
        ProducerCheck::Append
    }

    pub fn view(&self, producer_id: i64) -> Option<ProducerView> {
        self.map.get(&producer_id).map(|e| ProducerView {
            epoch: e.epoch,
            last_sequence: e.last_sequence,
            at_ms: e.at_ms,
            open: e.open.map(|o| (o.first, o.since_ms)),
            marker: e.marker,
        })
    }

    /// Every producer the partition knows.
    pub fn views(&self) -> Vec<(i64, ProducerView)> {
        let mut all: Vec<(i64, ProducerView)> = self
            .map
            .keys()
            .filter_map(|id| Some((*id, self.view(*id)?)))
            .collect();
        all.sort_unstable_by_key(|(id, _)| *id);
        all
    }

    /// A batch that was just written, with its offsets already set; `now_ms` is when.
    pub fn record(&mut self, header: &BatchHeader, bytes: &[u8], now_ms: u64) {
        if header.producer_id < 0 {
            return;
        }
        let (base, last) = (header.base_offset as u64, header.last_offset() as u64);
        if is_once(header.producer_id) {
            self.remember_once(header.producer_id, (base, last));
            return;
        }
        let entry = self.map.entry(header.producer_id).or_insert_with(|| Entry {
            epoch: header.producer_epoch,
            last_sequence: -1,
            recent: VecDeque::new(),
            at_ms: now_ms,
            open: None,
            marker: None,
        });
        entry.at_ms = now_ms;
        if header.producer_epoch > entry.epoch {
            entry.epoch = header.producer_epoch;
            entry.last_sequence = -1;
            entry.recent.clear();
        }
        if header.is_control() {
            entry.marker = Some(base);
            if let Some(open) = entry.open.take() {
                self.undecided.insert(open.first, Some(base));
                if batch::marker_commits(bytes) != Some(true) {
                    self.aborted.push_back(Aborted {
                        producer_id: header.producer_id,
                        first: open.first,
                        last: base,
                    });
                }
            }
            return;
        }
        // What is left of a marker in a log that came back from the bucket.
        if header.base_sequence < 0 {
            return;
        }
        if header.is_transactional() && entry.open.is_none() {
            entry.open = Some(Open {
                first: base,
                since_ms: now_ms,
            });
            self.undecided.insert(base, None);
        }
        entry.last_sequence = last_sequence(header);
        entry.recent.push_back(Written {
            first_sequence: header.base_sequence,
            last_sequence: last_sequence(header),
            base,
            last,
        });
        while entry.recent.len() > RECENT {
            entry.recent.pop_front();
        }
    }

    pub fn remember_once(&mut self, producer_id: i64, at: (u64, u64)) {
        if self.once.insert(producer_id, at).is_none() {
            self.once_order.push_back(producer_id);
        }
        while self.once_order.len() > ONCE_KEPT {
            if let Some(oldest) = self.once_order.pop_front() {
                self.once.remove(&oldest);
            }
        }
    }

    /// The end of what a reader of decided records may have, when the quorum has confirmed up to `committed`.
    pub fn stable_end(&mut self, committed: u64) -> u64 {
        while let Some(first) = self.undecided.first_entry() {
            if first.get().is_some_and(|marker| marker < committed) {
                first.remove();
                continue;
            }
            return committed.min(*first.key());
        }
        committed
    }

    /// Whether the readers may have to wait for a decision.
    pub fn has_undecided(&self) -> bool {
        !self.undecided.is_empty()
    }

    /// The aborted transactions with something between the offsets.
    pub fn aborted_between(&self, from: u64, upto: u64) -> Vec<Aborted> {
        let start = self.aborted.partition_point(|a| a.last < from);
        self.aborted
            .range(start..)
            .filter(|a| a.first < upto)
            .copied()
            .collect()
    }

    /// Forgets the aborted transactions that ended before `offset`: their records are gone.
    pub fn forget_aborted_before(&mut self, offset: u64) {
        while self.aborted.front().is_some_and(|a| a.last < offset) {
            self.aborted.pop_front();
        }
    }

    /// Forgets the producers that have not written for `after_ms` and have nothing open.
    pub fn expire(&mut self, now_ms: u64, after_ms: u64) {
        self.map
            .retain(|_, e| e.open.is_some() || e.at_ms.saturating_add(after_ms) > now_ms);
    }

    /// Writes the table of the log up to `offset`, and removes the ones no longer needed.
    pub fn save(&self, dir: &Path, offset: u64) -> io::Result<()> {
        let empty = self.map.is_empty() && self.undecided.is_empty() && self.aborted.is_empty();
        let known = tables(dir)?;
        // Without producers there is nothing to say, unless an older table says something else.
        if !(empty && known.is_empty()) {
            let path = table_path(dir, offset);
            let temp = path.with_extension(format!("{TABLE_EXT}.tmp"));
            let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;
            {
                let mut file = fs::File::create(&temp)?;
                io::Write::write_all(&mut file, &bytes)?;
                file.sync_all()?;
            }
            fs::rename(&temp, &path)?;
        }
        for old in known
            .into_iter()
            .filter(|known| *known != offset)
            .skip(TABLES_KEPT - 1)
        {
            fs::remove_file(table_path(dir, old))?;
        }
        Ok(())
    }

    /// The last table at or before `end`, and its offset; the ones after it are removed.
    pub fn load(dir: &Path, end: u64) -> io::Result<Option<(u64, Self)>> {
        for offset in tables(dir)? {
            let path = table_path(dir, offset);
            if offset <= end
                && let Ok(table) = serde_json::from_slice(&fs::read(&path)?)
            {
                return Ok(Some((offset, table)));
            }
            fs::remove_file(path)?;
        }
        Ok(None)
    }

    pub fn remove_all(dir: &Path) -> io::Result<()> {
        for offset in tables(dir)? {
            fs::remove_file(table_path(dir, offset))?;
        }
        Ok(())
    }
}
