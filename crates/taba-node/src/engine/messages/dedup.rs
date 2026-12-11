//! The FIFO queue's deduplication map in memory, with a ceiling (`fifo.dedup.index.max-entries`, D89): above it a
//! new key is not kept in memory, and until the window of the last key left out passes, a key the map does not have
//! is looked up in the topic's messages (memory and the database), which hold the same keys. Nothing is refused and
//! nothing is forgotten: only the cost of the lookup changes (doc 17, section 16.7).

use std::collections::HashMap;

/// `(group, deduplicationId)`.
pub(super) type DedupKey = (String, String);

/// `(group, deduplicationId)` → `(id of the original, instant of the id)`, up to a ceiling.
#[derive(Debug, Default)]
pub(super) struct DedupMap {
    keys: HashMap<DedupKey, (String, u64)>,
    /// The instant (ms) until which a key left out of memory may still be inside the window: until then a miss is
    /// looked up in the topic's messages.
    left_out_until: u64,
}

impl DedupMap {
    pub(super) fn get(&self, key: &DedupKey) -> Option<&(String, u64)> {
        self.keys.get(key)
    }

    pub(super) fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether a key the map does not have may still be inside the window (some key was left out of memory).
    pub(super) fn has_left_out(&self, now: u64) -> bool {
        self.left_out_until > now
    }

    /// Room for one more key; without it, records that a key with the instant `at` was left out.
    fn room(&mut self, key: &DedupKey, at: u64, max: usize, window: u64) -> bool {
        if self.keys.len() < max || self.keys.contains_key(key) {
            return true;
        }
        self.left_out_until = self.left_out_until.max(at.saturating_add(window));
        false
    }

    /// Keeps the key with this original, replacing the one there.
    pub(super) fn insert(&mut self, key: DedupKey, value: (String, u64), max: usize, window: u64) {
        if self.room(&key, value.1, max, window) {
            self.keys.insert(key, value);
        }
    }

    /// Keeps the key only if the map does not have it yet.
    pub(super) fn insert_first(
        &mut self,
        key: DedupKey,
        value: (String, u64),
        max: usize,
        window: u64,
    ) {
        if self.room(&key, value.1, max, window) {
            self.keys.entry(key).or_insert(value);
        }
    }

    /// Forgets the keys whose window passed at `now`.
    pub(super) fn retain_window(&mut self, now: u64, window: u64) {
        self.keys
            .retain(|_, (_, at)| at.saturating_add(window) > now);
    }
}
