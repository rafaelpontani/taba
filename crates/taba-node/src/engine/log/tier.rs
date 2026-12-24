//! What the bucket holds of the partitions (doc 53, "S3 backup and tiered storage", D300). The engine asks it for the
//! records the disk no longer has and, before leading a partition, to bring back what the cluster lost. The backup
//! implements it (`cluster/backup/streams.rs`); a node without a bucket has none, and nothing here changes.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use futures_util::future::BoxFuture;

use super::{Committed, Isolation, Partition, PartitionKey, Streams, out_of_range};
use crate::core::error::TabaError;
use crate::storage::log::{LogError, LogRead};

/// How the batches of a partition go to who reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// As they are on disk.
    Raw,
    /// As plain records, without the markers.
    Settled(Isolation),
}

pub trait Tier: Send + Sync + 'static {
    /// Called on the node that is about to lead the partition: looks at what the bucket has of it and brings back
    /// what this node lost. An error keeps the partition from being led; the client tries again.
    fn prepare<'a>(&'a self, partition: &'a Arc<Partition>)
    -> BoxFuture<'a, Result<(), TabaError>>;

    /// The first offset the bucket holds, as last seen; `None` when it holds nothing or has not been looked at.
    fn first_offset(&self, key: &PartitionKey) -> Option<u64>;

    /// The offset after the last record the bucket holds, as last seen.
    fn uploaded(&self, key: &PartitionKey) -> Option<u64>;

    /// Whole batches from the one that holds `offset` (or the first after it), about `max_bytes` of them.
    fn read<'a>(
        &'a self,
        key: &'a PartitionKey,
        offset: u64,
        max_bytes: usize,
    ) -> BoxFuture<'a, Result<LogRead, TabaError>>;

    /// The offset of the first record in the bucket at or after `timestamp`; `None` when every one is older.
    fn offset_for_time<'a>(
        &'a self,
        key: &'a PartitionKey,
        timestamp: i64,
    ) -> BoxFuture<'a, Result<Option<u64>, TabaError>>;
}

impl Streams {
    /// The partition, taken over, when this node is its primary; `None` when it is another node's.
    pub async fn lead(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<Option<Arc<Partition>>, TabaError> {
        if self.primary_of(topic_id, partition).as_deref() != Some(self.node_id().as_str()) {
            return Ok(None);
        }
        let led = self.open(topic, topic_id, partition)?;
        self.ensure_ready(&led).await?;
        Ok(Some(led))
    }

    /// The partitions this node leads and has taken over.
    pub fn leading(&self) -> Vec<Arc<Partition>> {
        self.local_partitions()
            .into_iter()
            .filter(|p| {
                let state = p.lock();
                state.leader_epoch.is_some() && state.ready
            })
            .filter(|p| {
                self.primary_of(&p.key.topic_id, p.key.partition).as_deref()
                    == Some(self.node_id().as_str())
            })
            .collect()
    }

    /// The groups' committed offsets of a partition.
    pub fn group_offsets(&self, partition: &Partition) -> Vec<(String, Committed)> {
        partition.lock().groups.committed_all()
    }

    /// Empties the log of a partition being brought back and starts it at `offset`: what comes before is not in the
    /// bucket, or stays only there.
    pub fn restore_from(&self, partition: &Partition, offset: u64) -> Result<(), TabaError> {
        partition.log.reset(offset).map_err(|e| self.io_failed(&e))
    }

    /// Appends records read back from the bucket, which only gets confirmed ones: they are confirmed again.
    pub fn restore_batches(&self, partition: &Partition, bytes: &[u8]) -> Result<(), TabaError> {
        let end = partition
            .log
            .append_replicated(bytes, self.clock.now_millis())
            .map_err(|e| self.io_failed(&e))?;
        partition.advance_committed(end);
        Ok(())
    }

    /// The groups' offsets read back from the bucket: with `forward`, they also move the groups already known here.
    pub fn restore_offsets(
        &self,
        partition: &Partition,
        offsets: &[(String, Committed)],
        forward: bool,
    ) {
        let mut state = partition.lock();
        state
            .groups
            .restore(offsets, forward, self.clock.now_millis());
        state
            .groups
            .save_if_dirty(&self.partition_dir(&partition.topic, partition.key.partition));
    }

    /// Puts the bucket behind the partitions (the node's S3 backup).
    pub fn set_tier(&self, tier: Arc<dyn Tier>) {
        *self.tier.write().unwrap_or_else(|e| e.into_inner()) = Some(tier);
    }

    pub(super) fn tier(&self) -> Option<Arc<dyn Tier>> {
        self.tier.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The first offset a reader can ask for: the disk's, or the bucket's when it goes further back.
    pub fn first_offset(&self, partition: &Partition) -> u64 {
        let local = partition.log.start_offset();
        self.tier()
            .and_then(|t| t.first_offset(&partition.key))
            .map_or(local, |remote| remote.min(local))
    }

    /// The offset after the last record the bucket has, 0 when nothing is known: the primary asks the backup, a
    /// replica repeats what its primary's fetch said.
    pub fn uploaded(&self, partition: &Partition) -> u64 {
        if partition.lock().leader_epoch.is_some() {
            return self
                .tier()
                .and_then(|t| t.uploaded(&partition.key))
                .unwrap_or(0);
        }
        partition.uploaded.load(Ordering::Acquire)
    }

    /// Whole batches from `offset` and before `upto`: from the disk or, before the disk's first offset, from the bucket
    /// (which has only what was committed, as plain records).
    pub(super) async fn read_batches(
        &self,
        partition: &Partition,
        offset: u64,
        max_bytes: usize,
        upto: u64,
        view: View,
    ) -> Result<LogRead, TabaError> {
        let local = partition.log.start_offset();
        if offset < local
            && let Some(tier) = self.tier()
        {
            let mut read = tier.read(&partition.key, offset, max_bytes).await?;
            if read.bytes.is_empty() {
                // The bucket ends (or has a hole) before the disk begins: the reader goes on from the disk.
                read.next_offset = local;
            }
            return Ok(read);
        }
        match view {
            View::Raw => partition.log.read(offset, max_bytes, upto),
            View::Settled(isolation) => {
                let with_aborted = isolation == Isolation::Uncommitted;
                partition
                    .log
                    .read_settled(offset, max_bytes, upto, with_aborted)
            }
        }
        .map_err(|e| match e {
            LogError::OutOfRange { offset, start, end } => {
                out_of_range(offset, start, end.min(upto))
            }
            other => self.io_failed(&other),
        })
    }

    /// The offset of the first record at or after `timestamp`, in the bucket or on the disk; the confirmed end when
    /// every record is older.
    pub(super) async fn offset_at(
        &self,
        partition: &Partition,
        timestamp: i64,
    ) -> Result<u64, TabaError> {
        let local = partition.log.start_offset();
        if self.first_offset(partition) < local
            && let Some(tier) = self.tier()
            && let Some(found) = tier.offset_for_time(&partition.key, timestamp).await?
            && found < local
        {
            return Ok(found);
        }
        Ok(partition
            .log
            .offset_for_time(timestamp)
            .map_err(|e| self.io_failed(&e))?
            .unwrap_or_else(|| partition.committed()))
    }
}
