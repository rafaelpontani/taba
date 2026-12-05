//! The idempotent producers of a partition (D298), kept by its primary: per `producerId`, the epoch, the last sequence
//! and the offsets of the last [`RECENT`] batches. A batch with the next sequence is written; one that repeats a recent
//! batch gets its original offsets back (`duplicate`); a gap is `409 stream.out-of-order-sequence`. A new primary
//! rebuilds the table by reading the end of the log ([`Producers::rebuild`]).

use std::collections::{HashMap, VecDeque};

use crate::storage::log::batch::{BatchHeader, Batches};
use crate::storage::log::{Appended, PartitionLog};

/// Batches remembered per producer, as in Kafka.
pub const RECENT: usize = 5;
/// Bytes at the end of the log a new primary reads to rebuild the table.
const REBUILD_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
struct Entry {
    epoch: i16,
    last_sequence: i32,
    /// (first sequence, last sequence, base offset, last offset).
    recent: VecDeque<(i32, i32, u64, u64)>,
}

/// What to do with a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProducerCheck {
    Append,
    /// Already written: the original offsets of each batch.
    Duplicate(Vec<(u64, u64)>),
    OutOfOrder {
        expected: i32,
        got: i32,
    },
}

#[derive(Debug, Default)]
pub struct Producers {
    map: HashMap<i64, Entry>,
}

fn last_sequence(header: &BatchHeader) -> i32 {
    header.base_sequence.wrapping_add(header.last_offset_delta)
}

impl Producers {
    /// Checks the batches of a request (all of the same producer and partition, in order).
    pub fn check(&self, headers: &[BatchHeader]) -> ProducerCheck {
        let Some(first) = headers.first() else {
            return ProducerCheck::Append;
        };
        if first.producer_id < 0 {
            return ProducerCheck::Append;
        }
        let Some(entry) = self.map.get(&first.producer_id) else {
            return ProducerCheck::Append;
        };
        if first.producer_epoch != entry.epoch {
            // A newer epoch of the producer starts over; an older one is a zombie.
            return if first.producer_epoch > entry.epoch {
                ProducerCheck::Append
            } else {
                ProducerCheck::OutOfOrder {
                    expected: entry.last_sequence.wrapping_add(1),
                    got: first.base_sequence,
                }
            };
        }
        let duplicates: Vec<(u64, u64)> = headers
            .iter()
            .filter_map(|h| {
                entry
                    .recent
                    .iter()
                    .find(|(first_seq, last_seq, _, _)| {
                        *first_seq == h.base_sequence && *last_seq == last_sequence(h)
                    })
                    .map(|(_, _, base, last)| (*base, *last))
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
        ProducerCheck::Append
    }

    /// Records batches just written.
    pub fn record(&mut self, headers: &[BatchHeader], appended: &[Appended]) {
        for (h, a) in headers.iter().zip(appended) {
            self.record_one(h, a.base_offset, a.last_offset);
        }
    }

    fn record_one(&mut self, h: &BatchHeader, base: u64, last: u64) {
        if h.producer_id < 0 {
            return;
        }
        let entry = self.map.entry(h.producer_id).or_insert_with(|| Entry {
            epoch: h.producer_epoch,
            last_sequence: -1,
            recent: VecDeque::new(),
        });
        if h.producer_epoch > entry.epoch {
            entry.epoch = h.producer_epoch;
            entry.recent.clear();
        }
        entry.last_sequence = last_sequence(h);
        entry
            .recent
            .push_back((h.base_sequence, last_sequence(h), base, last));
        while entry.recent.len() > RECENT {
            entry.recent.pop_front();
        }
    }

    /// The table a new primary starts with: the producers of the batches at the end of the log.
    pub fn rebuild(log: &PartitionLog) -> Self {
        let mut out = Self::default();
        let end = log.end_offset();
        let mut offset = log.start_offset();
        // Jump close to the end: the index finds the batch, and only the last bytes are read.
        let size = log.size_bytes();
        if size > REBUILD_BYTES as u64 && end > 0 {
            let fraction = (REBUILD_BYTES as f64 / size as f64).min(1.0);
            let skip = ((end - offset) as f64 * (1.0 - fraction)) as u64;
            offset += skip;
        }
        while offset < end {
            let Ok(read) = log.read(offset, REBUILD_BYTES, end) else {
                break;
            };
            if read.bytes.is_empty() {
                break;
            }
            for (header, _) in Batches::new(&read.bytes).flatten() {
                out.record_one(
                    &header,
                    header.base_offset as u64,
                    header.last_offset() as u64,
                );
            }
            offset = read.next_offset;
        }
        out
    }
}
