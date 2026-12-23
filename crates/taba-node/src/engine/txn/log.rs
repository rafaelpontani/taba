//! The state the coordinators keep (D376): a table of JSON values by key, stored in the internal compacted stream
//! [`INTERNAL_TOPIC`]. The primary of the partition of a key is the one node that reads and writes it.
//!
//! * **A write is an append with `acks=quorum`**; the value counts only then. A write that got no answer from the quorum
//!   is **undetermined**: it may still be in the log of whoever leads next. The table of the partition is thrown away
//!   and read again from the log once everything in it is confirmed, so what this node answers next is what stayed.
//! * **A new primary reads the whole partition** before it answers, after the strict takeover (every member of the table
//!   says where its log is, [`Streams::take_over`]) and once the quorum has everything it copied.
//! * **One writer per key**: [`StateLog::entry`] holds the key's lock until the [`Entry`] is dropped.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::core::error::{ErrorCode, TabaError};
use crate::engine::log::{INTERNAL_PARTITIONS, Streams, murmur};

/// The partition that keeps `key`.
pub fn partition_of(key: &str) -> u32 {
    murmur::partition_of(key.as_bytes(), INTERNAL_PARTITIONS)
}

#[derive(Default)]
struct Table {
    /// The leadership ([`Streams::internal_term`]) the values were read in; `None`: read them again.
    term: Option<u64>,
    values: BTreeMap<String, Arc<str>>,
    /// When each value has something to be done with it (its `dueMs`), the earliest first.
    due: BTreeSet<(u64, String)>,
    due_of: HashMap<String, u64>,
}

/// What every value may carry: when the coordinator has to look at it again.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Due {
    #[serde(default)]
    due_ms: Option<u64>,
}

impl Table {
    fn set(&mut self, key: &str, value: Option<Arc<str>>) {
        if let Some(at) = self.due_of.remove(key) {
            self.due.remove(&(at, key.to_owned()));
        }
        let Some(value) = value else {
            self.values.remove(key);
            return;
        };
        if let Ok(Due { due_ms: Some(at) }) = serde_json::from_str(&value) {
            self.due_of.insert(key.to_owned(), at);
            self.due.insert((at, key.to_owned()));
        }
        self.values.insert(key.to_owned(), value);
    }
}

#[derive(Default)]
struct Part {
    table: Mutex<Table>,
    /// Held shared by the writes and alone by the reading of the whole partition.
    reading: tokio::sync::RwLock<()>,
    locks: Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The state of the keys this node coordinates.
pub struct StateLog {
    streams: Arc<Streams>,
    parts: Vec<Part>,
}

/// One key, locked for its reader.
pub struct Entry<'a> {
    log: &'a StateLog,
    key: String,
    _one: tokio::sync::OwnedMutexGuard<()>,
}

impl StateLog {
    pub fn new(streams: Arc<Streams>) -> Self {
        Self {
            streams,
            parts: (0..INTERNAL_PARTITIONS).map(|_| Part::default()).collect(),
        }
    }

    fn part(&self, partition: u32) -> &Part {
        &self.parts[partition as usize]
    }

    fn mutex(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = lock(&self.part(partition_of(key)).locks);
        if locks.len() > 1024 {
            locks.retain(|_, l| l.strong_count() > 0);
        }
        if let Some(found) = locks.get(key).and_then(Weak::upgrade) {
            return found;
        }
        let fresh = Arc::new(tokio::sync::Mutex::new(()));
        locks.insert(key.to_owned(), Arc::downgrade(&fresh));
        fresh
    }

    /// Locks `key`, once this node has the state of its partition; an error when it does not lead it.
    pub async fn entry(&self, key: &str) -> Result<Entry<'_>, TabaError> {
        let one = self.mutex(key).lock_owned().await;
        self.ready(partition_of(key)).await?;
        Ok(Entry {
            log: self,
            key: key.to_owned(),
            _one: one,
        })
    }

    /// [`Self::entry`] without waiting: `None` while somebody has the key.
    pub async fn try_entry(&self, key: &str) -> Result<Option<Entry<'_>>, TabaError> {
        let Ok(one) = self.mutex(key).try_lock_owned() else {
            return Ok(None);
        };
        self.ready(partition_of(key)).await?;
        Ok(Some(Entry {
            log: self,
            key: key.to_owned(),
            _one: one,
        }))
    }

    /// The last value written for `key`, without its lock; an error when this node does not lead its partition.
    pub async fn peek<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, TabaError> {
        let partition = partition_of(key);
        self.ready(partition).await?;
        let value = lock(&self.part(partition).table).values.get(key).cloned();
        Ok(value.and_then(|value| decode(&value)))
    }

    /// The keys of `partition` whose `dueMs` passed; an error when this node does not lead it.
    pub async fn due(&self, partition: u32, now_ms: u64) -> Result<Vec<String>, TabaError> {
        self.ready(partition).await?;
        Ok(lock(&self.part(partition).table)
            .due
            .iter()
            .take_while(|(at, _)| *at <= now_ms)
            .map(|(_, key)| key.clone())
            .collect())
    }

    /// Reads the partition if this node leads it and has not in this leadership.
    async fn ready(&self, partition: u32) -> Result<(), TabaError> {
        let part = self.part(partition);
        let term = self.streams.internal_term(partition).await?;
        if lock(&part.table).term == Some(term) {
            return Ok(());
        }
        let _alone = part.reading.write().await;
        let term = self.streams.internal_term(partition).await?;
        if lock(&part.table).term == Some(term) {
            return Ok(());
        }
        let mut table = Table::default();
        self.streams
            .internal_replay(partition, |key, value| {
                table.set(key, value.map(Into::into))
            })
            .await?;
        tracing::debug!(
            event.name = "taba.transaction.state_read",
            partition,
            keys = table.values.len(),
            "read the state of the transactions of a partition"
        );
        table.term = Some(term);
        *lock(&part.table) = table;
        Ok(())
    }

    /// The keys of `partition` that start with `prefix` and whose text has `with`, with their values; an error when this
    /// node does not lead it.
    pub async fn scan<T: DeserializeOwned>(
        &self,
        partition: u32,
        prefix: &str,
        with: &str,
    ) -> Result<Vec<(String, T)>, TabaError> {
        self.ready(partition).await?;
        let found: Vec<(String, Arc<str>)> = lock(&self.part(partition).table)
            .values
            .range(prefix.to_owned()..)
            .take_while(|(key, _)| key.starts_with(prefix))
            .filter(|(_, value)| value.contains(with))
            .map(|(key, value)| (key.clone(), Arc::clone(value)))
            .collect();
        Ok(found
            .into_iter()
            .filter_map(|(key, value)| Some((key, decode(&value)?)))
            .collect())
    }

    /// The last `limit` keys of `partition` that start with `prefix`, in the order of the keys, and the ones whose
    /// `dueMs` passed, however old, with their values; an error when this node does not lead it.
    pub async fn newest<T: DeserializeOwned>(
        &self,
        partition: u32,
        prefix: &str,
        limit: usize,
        now_ms: u64,
    ) -> Result<Vec<(String, T)>, TabaError> {
        self.ready(partition).await?;
        let found: BTreeMap<String, Arc<str>> = {
            let table = lock(&self.part(partition).table);
            // No key has a character above this one after its prefix.
            let end = format!("{prefix}\u{10ffff}");
            let last = table
                .values
                .range(prefix.to_owned()..end)
                .rev()
                .take(limit)
                .map(|(key, value)| (key.clone(), Arc::clone(value)));
            let due = table
                .due
                .iter()
                .take_while(|(at, _)| *at <= now_ms)
                .filter(|(_, key)| key.starts_with(prefix))
                .filter_map(|(_, key)| Some((key.clone(), Arc::clone(table.values.get(key)?))));
            last.chain(due).collect()
        };
        Ok(found
            .into_iter()
            .filter_map(|(key, value)| Some((key, decode(&value)?)))
            .collect())
    }
}

fn decode<T: DeserializeOwned>(value: &str) -> Option<T> {
    serde_json::from_str(value)
        .inspect_err(|e| tracing::error!(error = %e, "a stored transaction state does not decode"))
        .ok()
}

impl Entry<'_> {
    /// Whether the value's `dueMs` passed.
    pub fn is_due(&self, now_ms: u64) -> bool {
        lock(&self.log.part(partition_of(&self.key)).table)
            .due_of
            .get(&self.key)
            .is_some_and(|at| *at <= now_ms)
    }

    pub fn get<T: DeserializeOwned>(&self) -> Option<T> {
        let value = lock(&self.log.part(partition_of(&self.key)).table)
            .values
            .get(&self.key)
            .cloned()?;
        decode(&value)
    }

    /// Writes the value (`None` removes the key). An error means the outcome is **not known**: the caller must not act
    /// as if the value had not been written.
    pub async fn put<T: Serialize>(&self, value: Option<&T>) -> Result<(), TabaError> {
        let partition = partition_of(&self.key);
        let part = self.log.part(partition);
        let text: Option<String> = value
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| TabaError::internal())?;
        let _shared = part.reading.read().await;
        let term = lock(&part.table).term;
        let written = self
            .log
            .streams
            .internal_append(partition, &self.key, text.as_deref(), term)
            .await;
        let mut table = lock(&part.table);
        match written {
            Ok(()) => {
                if table.term == term {
                    table.set(&self.key, text.map(Into::into));
                }
                Ok(())
            }
            Err(e) => {
                table.term = None;
                tracing::debug!(error = %e, key = %self.key, "a transaction state was not confirmed");
                Err(undetermined())
            }
        }
    }
}

/// The quorum did not answer a write: whether it stayed is found out by asking again.
pub fn undetermined() -> TabaError {
    TabaError::new(
        ErrorCode::ClusterQuorumUnavailable,
        "The cluster did not confirm the operation in time and its outcome is not known; repeat it with the same id.",
    )
    .with_retry_after(1)
}
