//! What a partition does for the transactions (doc 55): the check of the first batch of one with its coordinator, the
//! markers that end it, and the search for the ones nobody will end.
//!
//! * A batch opens a transaction in the partition only after the coordinator says that it is open and has the partition.
//!   A marker that arrives between the question and the append makes the primary ask again, so no batch lands after the
//!   end of its transaction.
//! * A marker is idempotent: with no transaction open the partition already has it. The number of the transaction, which
//!   the primary remembers while it leads, keeps a late marker away from the next one of the same producer.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::{Partition, PartitionState, StreamCall, StreamReply, Streams, unexpected_reply};
use crate::core::error::{ErrorCode, TabaError};
use crate::storage::log::LogError;

/// What a reader gets of the transactions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Isolation {
    /// Only what was committed, up to where the first open transaction begins.
    #[default]
    Committed,
    /// Everything the quorum has, the open and the aborted ones included.
    Uncommitted,
}

/// The end of a producer's transaction in a partition.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    pub producer_id: i64,
    pub epoch: i16,
    pub commit: bool,
    /// The number of the transaction, which its coordinator counts.
    pub number: u64,
}

/// What the primary remembers of the transactions while it leads the partition.
#[derive(Debug, Default)]
pub(super) struct Guard {
    /// How many markers arrived.
    markers: u64,
    /// The number of the last transaction each producer opened here.
    numbers: HashMap<i64, u64>,
}

/// Which transaction of the producer a marker ends.
#[derive(Debug, Clone, Copy)]
pub(super) enum Which {
    /// The one its coordinator counted.
    Number(u64),
    /// The one that begins at the offset.
    First(u64),
}

/// The question to the coordinator about a producer's first batch, and when it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Verified {
    term: u64,
    markers: u64,
    number: u64,
}

pub(super) fn fenced(epoch: i16) -> TabaError {
    TabaError::new(
        ErrorCode::StreamProducerFenced,
        format!("Another instance of the producer took its place, with epoch {epoch}."),
    )
}

/// A batch that is not where its producer's transaction says it can be.
pub(super) fn invalid_state(message: &str) -> TabaError {
    TabaError::new(ErrorCode::TransactionInvalidState, message.to_owned())
}

impl PartitionState {
    /// Whether the answer of the coordinator still holds; it is the number of the transaction from then on.
    pub(super) fn admit(&mut self, producer_id: i64, verified: Verified) -> bool {
        let holds = verified.term == self.term && verified.markers == self.guard.markers;
        if holds {
            self.guard.numbers.insert(producer_id, verified.number);
        }
        holds
    }

    pub(super) fn forget_transactions(&mut self) {
        self.guard = Guard::default();
    }
}

impl Streams {
    /// Asks the coordinator about the transaction a batch belongs to; `None` when the partition already has records of
    /// it.
    pub(super) async fn verify(
        &self,
        partition: &Partition,
        transactional_id: &str,
        producer_id: i64,
        epoch: i16,
    ) -> Result<Option<Verified>, TabaError> {
        let (term, markers) = {
            let state = partition.lock();
            let open = partition
                .log
                .producer(producer_id)
                .is_some_and(|p| p.open.is_some() && p.epoch == epoch);
            if open {
                return Ok(None);
            }
            (state.term, state.guard.markers)
        };
        let transactions = self.transactions().ok_or_else(super::not_yet)?;
        let number =
            Box::pin(transactions.verify(transactional_id, producer_id, epoch, &partition.key))
                .await?;
        Ok(Some(Verified {
            term,
            markers,
            number,
        }))
    }

    /// Ends a producer's transaction in a partition, on its primary, and waits for the quorum.
    pub async fn mark(&self, marker: Marker) -> Result<(), TabaError> {
        let (topic_id, partition) = (marker.topic_id.clone(), marker.partition);
        match self
            .call_primary(&topic_id, partition, StreamCall::Mark(marker))
            .await?
        {
            StreamReply::Done => Ok(()),
            _ => Err(unexpected_reply()),
        }
    }

    /// The primary's side of [`Self::mark`].
    pub(super) async fn mark_local(&self, marker: &Marker) -> Result<(), TabaError> {
        let p = self.primary_partition(&marker.topic, &marker.topic_id, marker.partition)?;
        self.ensure_ready(&p).await?;
        self.end_transaction(
            &p,
            marker.producer_id,
            marker.epoch,
            marker.commit,
            Which::Number(marker.number),
        )
        .await
    }

    /// Writes the marker if the producer has the transaction open here and waits for the quorum to have it.
    pub(super) async fn end_transaction(
        &self,
        partition: &Partition,
        producer_id: i64,
        epoch: i16,
        commit: bool,
        which: Which,
    ) -> Result<(), TabaError> {
        let owners = self.owners(&partition.key.topic_id, partition.key.partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return Err(super::primary_unavailable());
        }
        let offset = {
            let mut state = partition.lock();
            let leader_epoch = self.ensure_leader(partition, &mut state)?;
            state.guard.markers += 1;
            let later = match which {
                Which::Number(number) => state
                    .guard
                    .numbers
                    .get(&producer_id)
                    .is_some_and(|last| *last > number),
                Which::First(_) => false,
            };
            if later {
                return Ok(());
            }
            let known = partition.log.producer(producer_id);
            let open = known
                .filter(|p| p.epoch <= epoch)
                .and_then(|p| p.open)
                .filter(|(at, _)| match which {
                    Which::Number(_) => true,
                    Which::First(first) => first == *at,
                });
            if open.is_some() {
                let offset = partition
                    .log
                    .append_marker(
                        producer_id,
                        epoch,
                        commit,
                        leader_epoch,
                        self.clock.now_millis(),
                    )
                    .map_err(|e| self.io_failed(&e))?;
                self.recompute_committed(partition, &state, &owners);
                Some(offset)
            } else {
                known.and_then(|p| p.marker)
            }
        };
        let Some(offset) = offset else {
            return Ok(());
        };
        self.appended.notify_waiters();
        self.wait_quorum(partition, offset).await
    }

    /// Aborts the transactions open for longer than `older_than_ms` in the partitions this node leads, when no
    /// coordinator knows them: it was lost with its state, or the partition came back from a backup.
    pub async fn end_abandoned(&self, older_than_ms: u64) {
        let now = self.clock.now_millis();
        for partition in self.local_partitions() {
            if !partition.lock().ready || partition.log.stable_end(u64::MAX) == u64::MAX {
                continue;
            }
            for (producer_id, producer) in partition.log.producers() {
                let Some((first, since)) = producer.open else {
                    continue;
                };
                if since.saturating_add(older_than_ms) > now {
                    continue;
                }
                let Some(transactions) = self.transactions() else {
                    return;
                };
                // An answer that is missing leaves it for the next round.
                if !matches!(transactions.knows_producer(producer_id).await, Ok(false)) {
                    continue;
                }
                let ended = self
                    .end_transaction(
                        &partition,
                        producer_id,
                        producer.epoch,
                        false,
                        Which::First(first),
                    )
                    .await;
                tracing::warn!(
                    event.name = "taba.transaction.abandoned",
                    topic = %partition.topic,
                    partition = partition.key.partition,
                    producer = producer_id,
                    offset = first,
                    done = ended.is_ok(),
                    "an open transaction no coordinator knows was aborted in the partition"
                );
            }
        }
    }

    /// Whether the batch of a one-batch producer is already in the partition, as far as the log goes back to `from_ms`.
    pub(super) fn find_once(
        &self,
        partition: &Partition,
        producer_id: i64,
        from_ms: i64,
    ) -> Result<(), TabaError> {
        partition
            .log
            .find_once(producer_id, from_ms)
            .map(|_| ())
            .map_err(|e: LogError| self.io_failed(&e))
    }
}

impl Partition {
    /// The end of what a reader may have.
    pub fn readable_end(&self, isolation: Isolation) -> u64 {
        let committed = self.committed();
        match isolation {
            Isolation::Committed => self.log.stable_end(committed),
            Isolation::Uncommitted => committed,
        }
    }

    /// Waits until there is something to read at `offset` or `deadline` comes.
    pub(super) async fn wait_readable_past(
        &self,
        offset: u64,
        isolation: Isolation,
        deadline: Instant,
    ) {
        // The marker that ends a transaction also moves the confirmed end.
        let mut rx = self.committed.subscribe();
        let moved = async {
            loop {
                rx.borrow_and_update();
                if self.readable_end(isolation) > offset || rx.changed().await.is_err() {
                    return;
                }
            }
        };
        tokio::select! {
            () = moved => {}
            () = tokio::time::sleep_until(deadline) => {}
        }
    }
}
