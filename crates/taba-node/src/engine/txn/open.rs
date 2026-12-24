//! The transactions that stay **open between calls** (doc 55): the ones of a Kafka producer with a `transactional.id`.
//! One key per `transactional.id` in the [state log](super::log) (`k:<id>`), with the producer it stands for (its id and
//! its epoch), the partitions and the consumer groups of the transaction and, already, the offsets to commit.
//!
//! * **The epoch fences**: whoever starts again with the same `transactional.id` gets the next one, and nothing with an
//!   earlier one is accepted any more, here or in the partitions.
//! * **The decision is the record** (`Committing` or `Aborting`) in the quorum. The markers of the partitions and the
//!   offsets of the groups follow it, as many times as it takes: each is idempotent.
//! * **The offsets wait in the record**, not in the partitions. Until they are there, whoever is about to read for the
//!   group is told to wait ([`Transactions::pending_offsets`]).
//! * A transaction open for longer than its timeout is aborted, with the next epoch.

use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};

use super::log::{Entry, partition_of};
use super::{Transactions, TxnCall, TxnReply};
use crate::core::error::{ErrorCode, TabaError};
use crate::engine::log::{Marker, OffsetMove, PartitionKey};

pub(super) const PREFIX: &str = "k:";

/// How long a request waits for another one with the same `transactional.id` before it is told to come back.
const BUSY: Duration = Duration::from_secs(1);
/// The pauses between the attempts of applying a decision.
const AGAIN: (Duration, Duration) = (Duration::from_millis(50), Duration::from_secs(1));

pub(super) fn key(transactional_id: &str) -> String {
    format!("{PREFIX}{transactional_id}")
}

/// A partition of a stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
}

/// Where a group goes on in a partition once the transaction commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupMove {
    pub group: String,
    pub target: Target,
    pub offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The producer is known and has no transaction.
    Empty,
    Open,
    Committing,
    Aborting,
    Committed,
    Aborted,
}

/// Who a producer says it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Producer {
    pub transactional_id: String,
    pub producer_id: i64,
    pub epoch: i16,
}

/// What a `transactional.id` is now.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub producer_id: i64,
    pub epoch: i16,
    /// The epoch the producer had before the last time it started: a repeated request says this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_epoch: Option<i16>,
    pub state: State,
    pub timeout_ms: u64,
    /// Counts the transactions of this `transactional.id`.
    pub number: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partitions: Vec<Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<GroupMove>,
    /// When the transaction began.
    #[serde(default)]
    pub since_ms: u64,
    /// Open: when it is aborted. Decided: at once. Otherwise, when the `transactional.id` is forgotten.
    pub due_ms: u64,
}

impl Record {
    /// The offsets of the group this transaction may still move.
    fn moves(&self, group: &str) -> Pending {
        if !matches!(self.state, State::Open | State::Committing)
            || !self.groups.iter().any(|g| g == group)
        {
            return Pending::default();
        }
        let partitions = moves_of(&self.offsets, group);
        Pending {
            // The group is in the transaction and its offsets are about to come.
            all: partitions.is_empty() && self.state == State::Open,
            partitions,
        }
    }

    fn ended(&self) -> bool {
        matches!(self.state, State::Empty | State::Committed | State::Aborted)
    }
}

/// The partitions whose offset, for a group, a transaction may still move.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    /// Any of them: which ones is not known yet.
    pub all: bool,
    /// The id of the stream and the partition.
    pub partitions: Vec<(String, u32)>,
}

impl Pending {
    pub fn has(&self, topic_id: &str, partition: u32) -> bool {
        self.all
            || self
                .partitions
                .iter()
                .any(|(id, p)| id == topic_id && *p == partition)
    }

    pub(super) fn add(&mut self, other: Self) {
        self.all |= other.all;
        self.partitions.extend(other.partitions);
    }
}

pub(super) fn moves_of(moves: &[GroupMove], group: &str) -> Vec<(String, u32)> {
    moves
        .iter()
        .filter(|m| m.group == group)
        .map(|m| (m.target.topic_id.clone(), m.target.partition))
        .collect()
}

/// What to do with a `transactional.id`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
pub enum Step {
    /// The partitions the producer is about to write to.
    Partitions {
        targets: Vec<Target>,
    },
    /// A consumer group whose offsets the transaction will move.
    Group {
        group: String,
    },
    Offsets {
        group: String,
        moves: Vec<GroupMove>,
    },
    End {
        commit: bool,
    },
}

fn fenced() -> TabaError {
    TabaError::new(
        ErrorCode::StreamProducerFenced,
        "Another instance of the producer started with the same transactional id.",
    )
}

/// The transaction is being ended, or somebody else is on it: come back.
fn in_progress() -> TabaError {
    TabaError::new(
        ErrorCode::TransactionInProgress,
        "The last transaction of the producer is still being ended.",
    )
    .with_retry_after(1)
}

fn invalid_state(message: &str) -> TabaError {
    TabaError::new(ErrorCode::TransactionInvalidState, message.to_owned())
}

fn check(record: &Record, producer: &Producer) -> Result<(), TabaError> {
    if record.producer_id != producer.producer_id {
        return Err(unknown());
    }
    if record.epoch != producer.epoch {
        return Err(fenced());
    }
    Ok(())
}

fn unknown() -> TabaError {
    TabaError::new(
        ErrorCode::TransactionNotFound,
        "The transactional id does not have that producer.",
    )
}

impl Transactions {
    /// The coordinator's lock of a `transactional.id`; an error when it stays busy.
    async fn soon(&self, transactional_id: &str) -> Result<Entry<'_>, TabaError> {
        let key = key(transactional_id);
        tokio::time::timeout(BUSY, self.log.entry(&key))
            .await
            .map_err(|_| in_progress())?
    }

    fn id_due(&self) -> u64 {
        self.clock
            .now_millis()
            .saturating_add(self.group_expiration_ms())
    }

    /// The producer of a `transactional.id`, with the next epoch: whatever another instance had open is aborted.
    /// `last` is the producer the caller already was, when it is recovering.
    pub async fn start_producer(
        &self,
        transactional_id: &str,
        timeout_ms: u64,
        last: Option<(i64, i16)>,
    ) -> Result<(i64, i16), TabaError> {
        let call = TxnCall::Start {
            transactional_id: transactional_id.to_owned(),
            timeout_ms,
            last,
        };
        match self.ask(call).await? {
            TxnReply::Producer { producer_id, epoch } => Ok((producer_id, epoch)),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    pub(super) async fn start_here(
        self: Arc<Self>,
        transactional_id: &str,
        timeout_ms: u64,
        last: Option<(i64, i16)>,
    ) -> Result<(i64, i16), TabaError> {
        let entry = self.soon(transactional_id).await?;
        let record: Option<Record> = entry.get();
        if let (Some(record), Some((producer_id, epoch))) = (&record, last) {
            if record.producer_id != producer_id {
                return Err(fenced());
            }
            if record.last_epoch == Some(epoch) && record.state == State::Empty {
                // The answer to this same request was lost.
                return Ok((record.producer_id, record.epoch));
            }
            if record.epoch != epoch {
                return Err(fenced());
            }
        }
        let next = match record {
            Some(mut record) if !record.ended() => {
                if record.state == State::Open {
                    record.last_epoch = None;
                    self.abort_open(&entry, record, "fenced").await?;
                }
                drop(entry);
                self.end_later(transactional_id);
                return Err(in_progress());
            }
            // The last epoch is never used: an abort needs one more.
            Some(record) if record.epoch < i16::MAX - 2 => Record {
                epoch: record.epoch + 1,
                last_epoch: Some(record.epoch),
                state: State::Empty,
                timeout_ms,
                due_ms: self.id_due(),
                ..record
            },
            other => Record {
                producer_id: self.streams.new_producer_id(),
                epoch: 0,
                last_epoch: None,
                state: State::Empty,
                timeout_ms,
                number: other.map_or(0, |r| r.number),
                partitions: Vec::new(),
                groups: Vec::new(),
                offsets: Vec::new(),
                since_ms: 0,
                due_ms: self.id_due(),
            },
        };
        entry.put(Some(&next)).await?;
        Ok((next.producer_id, next.epoch))
    }

    /// Decides that an open transaction is aborted, with an epoch its producer does not have.
    async fn abort_open(
        &self,
        entry: &Entry<'_>,
        mut record: Record,
        reason: &'static str,
    ) -> Result<Record, TabaError> {
        record.epoch = record.epoch.saturating_add(1);
        record.state = State::Aborting;
        record.due_ms = 0;
        entry.put(Some(&record)).await?;
        self.count("aborted");
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.aborted",
            node = %self.streams.node_id(),
            producer = record.producer_id,
            reason,
        }, "a transaction was aborted");
        Ok(record)
    }

    /// Applies the decision of a `transactional.id` without anybody waiting for it.
    fn end_later(self: &Arc<Self>, transactional_id: &str) {
        let (this, id) = (Arc::clone(self), transactional_id.to_owned());
        tokio::spawn(async move {
            let Ok(entry) = this.log.entry(&key(&id)).await else {
                return;
            };
            if let Some(record) = entry.get::<Record>()
                && matches!(record.state, State::Committing | State::Aborting)
                && let Err(error) = this.end(&entry, &id, record).await
            {
                tracing::debug!(%error, "the end of a transaction is left to another coordinator");
            }
        });
    }

    /// One step of the open transaction of a producer.
    pub async fn step(&self, producer: Producer, step: Step) -> Result<(), TabaError> {
        match self.ask(TxnCall::Step { producer, step }).await? {
            TxnReply::Done => Ok(()),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// Erased to `dyn`, like [`Self::end`].
    pub(super) fn step_here(
        self: Arc<Self>,
        producer: Producer,
        step: Step,
    ) -> BoxFuture<'static, Result<(), TabaError>> {
        Box::pin(self.apply_step(producer, step))
    }

    async fn apply_step(self: Arc<Self>, producer: Producer, step: Step) -> Result<(), TabaError> {
        let entry = self.soon(&producer.transactional_id).await?;
        let Some(mut record) = entry.get::<Record>() else {
            return Err(unknown());
        };
        check(&record, &producer)?;
        let commit = match step {
            Step::End { commit } => commit,
            other => {
                if matches!(record.state, State::Committing | State::Aborting) {
                    return Err(in_progress());
                }
                if self.extend(&mut record, other)? {
                    entry.put(Some(&record)).await?;
                }
                return Ok(());
            }
        };
        match (record.state, commit) {
            // The answer to this same request was lost.
            (State::Committed, true) | (State::Aborted, false) => return Ok(()),
            (State::Committing, true) | (State::Aborting, false) => return Err(in_progress()),
            (State::Open, _) => {}
            _ => {
                return Err(invalid_state(
                    "The producer has no open transaction to end.",
                ));
            }
        }
        record.state = if commit {
            State::Committing
        } else {
            State::Aborting
        };
        record.due_ms = 0;
        entry.put(Some(&record)).await?;
        self.count(if commit { "committed" } else { "aborted" });
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.decided",
            node = %self.streams.node_id(),
            producer = record.producer_id,
            commit,
            partitions = record.partitions.len(),
            offsets = record.offsets.len(),
        }, "a transaction was decided");
        drop(entry);
        // Decided: the caller waits for the markers, to read what it wrote, but not for as long as they may take.
        let (this, id) = (Arc::clone(&self), producer.transactional_id);
        let task = tokio::spawn(async move {
            let entry = this.log.entry(&key(&id)).await?;
            match entry.get::<Record>() {
                Some(now)
                    if now.number == record.number
                        && matches!(now.state, State::Committing | State::Aborting) =>
                {
                    this.end(&entry, &id, now).await
                }
                _ => Ok(()),
            }
        });
        let _ = tokio::time::timeout(self.streams.rules().commit_timeout, task).await;
        Ok(())
    }

    /// Adds to the transaction, which opens with its first partition or group; whether anything changed.
    fn extend(&self, record: &mut Record, step: Step) -> Result<bool, TabaError> {
        if let Step::Offsets { group, moves } = step {
            if record.state != State::Open || !record.groups.contains(&group) {
                return Err(invalid_state(
                    "The transaction does not have the consumer group whose offsets it moves.",
                ));
            }
            for new in moves {
                match record
                    .offsets
                    .iter_mut()
                    .find(|o| o.group == new.group && o.target == new.target)
                {
                    Some(known) => known.offset = new.offset,
                    None => record.offsets.push(new),
                }
            }
            return Ok(true);
        }
        let mut changed = false;
        if record.state != State::Open {
            let now = self.clock.now_millis();
            record.state = State::Open;
            record.number += 1;
            record.partitions.clear();
            record.groups.clear();
            record.offsets.clear();
            record.since_ms = now;
            record.due_ms = now.saturating_add(record.timeout_ms);
            changed = true;
        }
        match step {
            Step::Partitions { targets } => {
                for target in targets {
                    if !record.partitions.contains(&target) {
                        record.partitions.push(target);
                        changed = true;
                    }
                }
            }
            Step::Group { group } => {
                if !record.groups.contains(&group) {
                    record.groups.push(group);
                    changed = true;
                }
            }
            Step::Offsets { .. } | Step::End { .. } => {}
        }
        Ok(changed)
    }

    /// Erased to `dyn`: a marker calls other nodes, and a call to this one comes back to the coordinator.
    fn end<'a>(
        &'a self,
        entry: &'a Entry<'_>,
        transactional_id: &'a str,
        record: Record,
    ) -> BoxFuture<'a, Result<(), TabaError>> {
        Box::pin(self.apply_end(entry, transactional_id, record))
    }

    /// Writes the markers and moves the offsets until nothing is left, and closes the transaction.
    async fn apply_end(
        &self,
        entry: &Entry<'_>,
        transactional_id: &str,
        mut record: Record,
    ) -> Result<(), TabaError> {
        let commit = record.state == State::Committing;
        let mut targets = record.partitions.clone();
        let mut offsets = if commit {
            record.offsets.clone()
        } else {
            Vec::new()
        };
        let mut pause = AGAIN.0;
        loop {
            let marks = futures_util::future::join_all(targets.into_iter().map(|target| async {
                if !self.exists(&target) {
                    return None;
                }
                let marker = Marker {
                    topic: target.topic.clone(),
                    topic_id: target.topic_id.clone(),
                    partition: target.partition,
                    producer_id: record.producer_id,
                    epoch: record.epoch,
                    commit,
                    number: record.number,
                };
                let done = Box::pin(self.streams.mark(marker)).await;
                done.is_err().then_some(target)
            }));
            let (marks, moves) = futures_util::join!(marks, self.move_offsets(offsets, true));
            targets = marks.into_iter().flatten().collect();
            offsets = moves;
            if targets.is_empty() && offsets.is_empty() {
                break;
            }
            tracing::debug!(
                partitions = targets.len(),
                offsets = offsets.len(),
                "a decided transaction is not all applied yet: trying again"
            );
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(AGAIN.1);
            // Another coordinator may have it by now.
            self.streams
                .internal_term(partition_of(&key(transactional_id)))
                .await?;
        }
        record.state = if commit {
            State::Committed
        } else {
            State::Aborted
        };
        record.partitions.clear();
        record.groups.clear();
        record.offsets.clear();
        record.due_ms = self.id_due();
        entry.put(Some(&record)).await?;
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.applied",
            node = %self.streams.node_id(),
            producer = record.producer_id,
            commit,
        }, "a transaction was applied");
        Ok(())
    }

    /// Whether the stream is still the one of the transaction: a deleted one has nothing to apply.
    pub(super) fn exists(&self, target: &Target) -> bool {
        self.parts().ok().is_none_or(|parts| {
            parts
                .topics
                .get(&target.topic)
                .is_ok_and(|view| view.definition.id == target.topic_id)
        })
    }

    /// Moves the offsets of the groups; what could not be moved comes back. `back`: also to an earlier offset.
    pub(super) async fn move_offsets(&self, moves: Vec<GroupMove>, back: bool) -> Vec<GroupMove> {
        let done = futures_util::future::join_all(moves.into_iter().map(|item| async move {
            if !self.exists(&item.target) {
                return None;
            }
            let moved = OffsetMove {
                topic: item.target.topic.clone(),
                topic_id: item.target.topic_id.clone(),
                partition: item.target.partition,
                group: item.group.clone(),
                offset: item.offset,
                back,
            };
            let moved = Box::pin(self.streams.group_move(moved)).await;
            moved.is_err().then_some(item)
        }))
        .await;
        done.into_iter().flatten().collect()
    }

    /// The number of the open transaction the first batch of a producer in a partition belongs to.
    pub async fn verify(
        &self,
        transactional_id: &str,
        producer_id: i64,
        epoch: i16,
        partition: &PartitionKey,
    ) -> Result<u64, TabaError> {
        let call = TxnCall::Verify {
            producer: Producer {
                transactional_id: transactional_id.to_owned(),
                producer_id,
                epoch,
            },
            topic_id: partition.topic_id.clone(),
            partition: partition.partition,
        };
        match self.ask(call).await? {
            TxnReply::Number { number } => Ok(number),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    pub(super) async fn verify_here(
        &self,
        producer: &Producer,
        topic_id: &str,
        partition: u32,
    ) -> Result<u64, TabaError> {
        let record: Record = self
            .log
            .peek(&key(&producer.transactional_id))
            .await?
            .ok_or_else(unknown)?;
        check(&record, producer)?;
        let has = record
            .partitions
            .iter()
            .any(|t| t.topic_id == topic_id && t.partition == partition);
        if record.state != State::Open || !has {
            return Err(invalid_state(
                "The partition is not in an open transaction of the producer.",
            ));
        }
        Ok(record.number)
    }

    /// What the coordinator owes a `transactional.id` whose time came.
    pub(super) async fn open_due(
        &self,
        entry: &Entry<'_>,
        transactional_id: &str,
    ) -> Result<(), TabaError> {
        let Some(record) = entry.get::<Record>() else {
            return Ok(());
        };
        let record = match record.state {
            State::Open => {
                tracing::info!(
                    event.name = "taba.transaction.timed_out",
                    producer = record.producer_id,
                    "a transaction was open for longer than its timeout and is aborted"
                );
                self.abort_open(entry, record, "timeout").await?
            }
            State::Committing | State::Aborting => record,
            State::Empty | State::Committed | State::Aborted => {
                return entry.put::<Record>(None).await;
            }
        };
        self.end(entry, transactional_id, record).await
    }

    /// Whether any coordinator has a transaction of the producer that did not end; an error when one did not answer.
    pub async fn knows_producer(&self, producer_id: i64) -> Result<bool, TabaError> {
        let replies = self
            .ask_all(|partitions| TxnCall::Knows {
                partitions,
                producer_id,
            })
            .await?;
        Ok(replies
            .iter()
            .any(|r| matches!(r, TxnReply::Answer { yes: true })))
    }

    /// The offsets of the group a transaction is about to move (or decided to and has not moved yet): where the group goes
    /// on is not known. An error when a coordinator did not answer.
    pub async fn pending_offsets(&self, group: &str) -> Result<Pending, TabaError> {
        let replies = self
            .ask_all(|partitions| TxnCall::Pending {
                partitions,
                group: group.to_owned(),
            })
            .await?;
        let mut all = Pending::default();
        for reply in replies {
            match reply {
                TxnReply::Pending { pending } => all.add(pending),
                _ => return Err(crate::engine::log::unexpected_reply()),
            }
        }
        Ok(all)
    }

    /// What a `transactional.id` is now; `None` when it is not known (or no transaction was ever used).
    pub async fn describe(&self, transactional_id: &str) -> Result<Option<Record>, TabaError> {
        if !self.streams.internal_in_use().await {
            return Ok(None);
        }
        let call = TxnCall::Describe {
            transactional_id: transactional_id.to_owned(),
        };
        match self.ask(call).await? {
            TxnReply::Listed { found } => Ok(found.into_iter().next().map(|(_, record)| record)),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// Every `transactional.id` the coordinators keep, sorted; an error when one did not answer.
    pub async fn list(&self) -> Result<Vec<(String, Record)>, TabaError> {
        if !self.streams.internal_in_use().await {
            return Ok(Vec::new());
        }
        let mut all = Vec::new();
        for reply in self
            .ask_all(|partitions| TxnCall::List { partitions })
            .await?
        {
            match reply {
                TxnReply::Listed { found } => all.extend(found),
                _ => return Err(crate::engine::log::unexpected_reply()),
            }
        }
        all.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(all)
    }

    pub(super) async fn list_here(
        &self,
        partitions: &[u32],
    ) -> Result<Vec<(String, Record)>, TabaError> {
        let mut found = Vec::new();
        for partition in partitions {
            for (key, record) in self.log.scan::<Record>(*partition, PREFIX, "").await? {
                found.push((key[PREFIX.len()..].to_owned(), record));
            }
        }
        Ok(found)
    }

    pub(super) async fn knows_here(
        &self,
        partitions: &[u32],
        producer_id: i64,
    ) -> Result<bool, TabaError> {
        for partition in partitions {
            let found = self.log.scan::<Record>(*partition, PREFIX, "").await?;
            if found
                .iter()
                .any(|(_, r)| r.producer_id == producer_id && !r.ended())
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) async fn pending_here(
        &self,
        partitions: &[u32],
        group: &str,
    ) -> Result<Pending, TabaError> {
        // First the ones being decided: one that ends in between is found in the log or has already moved the offsets.
        let mut pending = Pending {
            all: false,
            partitions: self.moving.of(group),
        };
        // How the group shows in the text of a record that has it.
        let text = serde_json::to_string(group).map_err(|_| TabaError::internal())?;
        for partition in partitions {
            for (_, record) in self.log.scan::<Record>(*partition, PREFIX, &text).await? {
                pending.add(record.moves(group));
            }
            let native = self.native_moves(*partition, group, &text).await?;
            pending.partitions.extend(native);
        }
        Ok(pending)
    }
}
