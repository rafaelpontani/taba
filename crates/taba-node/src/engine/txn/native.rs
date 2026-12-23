//! A transaction of the native API (doc 55): messages to settle and messages to publish, in **one call**. It has no open
//! state on the server:
//!
//! 1. Everything is checked and drafted; an item that is not valid refuses the call and nothing happened.
//! 2. The messages to settle are **held** (`engine/messages/held.rs`), so nobody else receives them, and the leases of
//!    the partitions whose offsets move are renewed.
//! 3. The [`Record`] with everything to do is written: once the quorum has it, **the transaction is committed**.
//! 4. Each part is applied, as many times as it takes. Every one is idempotent: a publication on a queue has its `id` in
//!    the record, one on a FIFO queue its deduplication key, one on a stream a producer that writes one batch and no
//!    more, a settled message is no longer held, and an offset only goes forward.
//!
//! A transaction nobody knows did not commit. Whoever asks about one (the owner of a held message whose deadline passed)
//! gets that answer only after it is **written** ([`Fate::Released`]): a late decision finds it and fails.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use super::log::{Entry, partition_of, undetermined};
use super::open::{GroupMove, Target, moves_of};
use super::queues::{FifoMessage, HeldMessage, QueueMessage};
use super::summary::{Origin, Stage, Summary};
use super::{Parts, Transactions, TxnCall, TxnReply};
use crate::core::content::DEFAULT_CONTENT_TYPE;
use crate::core::error::{ErrorCode, TabaError};
use crate::core::id;
use crate::core::routing::Routing;
use crate::engine::log::{
    Acks, JsonRecord, ProduceRequest, StreamCall, StreamReply, check_header_names, check_record,
    encode_json_records_from,
};
use crate::engine::messages::held::held_token;
use crate::engine::messages::{DistributorDelivery, PublishRequest};
use crate::engine::topics::TopicView;

pub(super) const PREFIX: &str = "n:";

/// What a clock of another node may be ahead or behind, on top of `transactions.retention`.
const SKEW: Duration = Duration::from_secs(60);
/// The pause between two attempts to apply what is left, doubled up to the last one.
const APPLY_AGAIN: (Duration, Duration) = (Duration::from_millis(50), Duration::from_secs(2));
/// How long the hold of a message waits for another operation on it to end.
const HOLD_ATTEMPTS: u32 = 5;

pub(super) fn key(id: &str) -> String {
    format!("{PREFIX}{id}")
}

/// What to do with a message that was received.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Consumed: it leaves the queue.
    Ack,
    /// Back to the queue, ready at once.
    Release,
    /// To the queue's dead-letter.
    DeadLetter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settle {
    pub topic: String,
    pub id: String,
    pub receipt_token: String,
    pub action: Action,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publish {
    pub topic: String,
    #[serde(with = "crate::engine::log::serde_bytes_base64")]
    pub body: Vec<u8>,
    pub content_type: Option<String>,
    pub group_id: Option<String>,
    pub deduplication_id: Option<String>,
    pub delay_secs: Option<u64>,
    pub routing_key: Option<String>,
    pub routing_headers: BTreeMap<String, String>,
    /// Streams only.
    pub partition: Option<u32>,
    pub headers: BTreeMap<String, String>,
    pub tombstone: bool,
}

/// Where a consumer group goes on in a partition of a stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offset {
    pub topic: String,
    pub partition: u32,
    pub group: String,
    /// The lease the records were read in.
    pub generation: u64,
    /// The next record to read.
    pub offset: u64,
}

/// A transaction as the node that received it hands it to the coordinator.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    /// GUID v7: when it was created is in it.
    pub id: String,
    /// Who sent it: only the same one may repeat it.
    pub owner: String,
    #[serde(default, skip_serializing_if = "Origin::is_native")]
    pub origin: Origin,
    pub settle: Vec<Settle>,
    pub publish: Vec<Publish>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<Offset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Decided; still being applied.
    Committing,
    Committed,
    Aborted,
}

/// Where a publication went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// FIFO queue only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate: Option<bool>,
    /// Stream only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    /// Distributor only: one per queue and stream it reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deliveries: Option<Vec<Outcome>>,
}

/// Why a transaction was aborted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    /// The item, as in the request (`settle[0]`).
    pub item: String,
    pub code: String,
    pub message: String,
}

/// A message the transaction received, and what it does to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettleItem {
    pub topic: String,
    pub id: String,
    pub action: Action,
}

/// Where a transaction takes a consumer group in a partition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OffsetItem {
    pub topic: String,
    pub partition: u32,
    pub group: String,
    pub offset: u64,
}

/// What a transaction asked for, without the contents: for whoever looks at one that ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Items {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settle: Vec<SettleItem>,
    /// The topics of the publications, only of an aborted one: the others have their results.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub publish: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<OffsetItem>,
}

impl Items {
    fn is_empty(&self) -> bool {
        self.settle.is_empty() && self.publish.is_empty() && self.offsets.is_empty()
    }
}

/// What a transaction is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub owner: String,
    pub status: Status,
    pub results: Vec<Outcome>,
    pub reason: Option<Reason>,
    /// A node of an earlier version does not send them.
    #[serde(default)]
    pub items: Items,
}

/// What happens to a held message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "fate", content = "action")]
pub enum Fate {
    /// Not known yet, or on the way: ask again.
    Pending,
    /// The transaction committed.
    Settled(Action),
    /// It did not: the message goes back.
    Released,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettleRecord {
    topic: String,
    topic_id: String,
    id: String,
    receipt: String,
    action: Action,
}

/// The place of a publication's outcome: the item and, on a distributor, which of its deliveries.
type Place = (usize, Option<usize>);

/// One thing to write. The bodies are in [`Record::bodies`], because a distributor writes the same one many times.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "to")]
enum Write {
    #[serde(rename_all = "camelCase")]
    Queue {
        place: Place,
        topic: String,
        topic_id: String,
        id: String,
        body: usize,
        content_type: String,
        group_id: Option<String>,
        until_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    Fifo {
        place: Place,
        topic: String,
        topic_id: String,
        body: usize,
        content_type: String,
        group_id: String,
        deduplication_id: String,
    },
    /// The records of one partition, in one batch.
    #[serde(rename_all = "camelCase")]
    Stream {
        places: Vec<Place>,
        topic: String,
        topic_id: String,
        partition: u32,
        require_key: bool,
        at_ms: i64,
        #[serde(with = "crate::engine::log::serde_bytes_base64")]
        batch: Vec<u8>,
    },
}

impl Write {
    fn target(&self) -> (&str, &str) {
        match self {
            Self::Queue {
                topic, topic_id, ..
            }
            | Self::Fifo {
                topic, topic_id, ..
            }
            | Self::Stream {
                topic, topic_id, ..
            } => (topic, topic_id),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Body(#[serde(with = "crate::engine::log::serde_bytes_base64")] Vec<u8>);

/// What the log keeps of a transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    status: Status,
    owner: String,
    #[serde(default, skip_serializing_if = "Origin::is_native")]
    origin: Origin,
    /// The content of the call; empty when the transaction was asked about before anyone saw the call.
    hash: String,
    /// Committing: at once. Afterwards, when it is forgotten.
    due_ms: u64,
    settle: Vec<SettleRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    writes: Vec<Write>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bodies: Vec<Body>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    offsets: Vec<GroupMove>,
    results: Vec<Outcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<Reason>,
    /// What the fields above no longer say once it ended: the offsets, and everything of an aborted one.
    #[serde(default, skip_serializing_if = "Items::is_empty")]
    items: Items,
}

impl Record {
    fn items(&self) -> Items {
        let mut items = self.items.clone();
        if self.status != Status::Aborted {
            items.settle = self.settle_items();
        }
        items
    }

    fn settle_items(&self) -> Vec<SettleItem> {
        self.settle
            .iter()
            .map(|s| SettleItem {
                topic: s.topic.clone(),
                id: s.id.clone(),
                action: s.action,
            })
            .collect()
    }

    fn view(&self, id: &str) -> View {
        View {
            id: id.to_owned(),
            owner: self.owner.clone(),
            status: self.status,
            results: self.results.clone(),
            reason: self.reason.clone(),
            items: self.items(),
        }
    }

    pub(super) fn summary(&self, id: String, since_ms: u64) -> Summary {
        let topics: std::collections::BTreeSet<&str> = self
            .settle
            .iter()
            .map(|s| s.topic.as_str())
            .chain(self.results.iter().map(|r| r.topic.as_str()))
            .chain(self.items.settle.iter().map(|s| s.topic.as_str()))
            .chain(self.items.publish.iter().map(String::as_str))
            .chain(self.items.offsets.iter().map(|o| o.topic.as_str()))
            .collect();
        // One aborted because nobody saw its call: what it asked for is not known.
        let kept = !self.hash.is_empty();
        Summary {
            id,
            origin: self.origin,
            stage: match self.status {
                Status::Committing => Stage::Committing,
                Status::Committed => Stage::Committed,
                Status::Aborted => Stage::Aborted,
            },
            since_ms,
            expires_ms: None,
            topics: topics.into_iter().map(str::to_owned).collect(),
            settled: kept.then_some(self.settle.len() + self.items.settle.len()),
            published: kept.then_some(self.results.len() + self.items.publish.len()),
            reason: self.reason.as_ref().map(|r| r.code.clone()),
        }
    }

    fn outcome(&mut self, (item, delivery): Place) -> &mut Outcome {
        let outcome = &mut self.results[item];
        match delivery {
            Some(at) => &mut outcome.deliveries.get_or_insert_default()[at],
            None => outcome,
        }
    }

    fn held(&self, id: &str, action: Action) -> Vec<HeldMessage> {
        self.settle
            .iter()
            .filter(|s| s.action == action)
            .map(|s| s.held(id))
            .collect()
    }
}

impl SettleRecord {
    fn held(&self, transaction: &str) -> HeldMessage {
        HeldMessage {
            topic: self.topic.clone(),
            id: self.id.clone(),
            token: held_token(transaction, &self.receipt),
        }
    }
}

impl Commit {
    /// What the content is: the same `id` with another one is another transaction.
    fn hash(&self) -> Result<String, TabaError> {
        let content =
            serde_json::to_vec(&(&self.owner, &self.settle, &self.publish, &self.offsets))
                .map_err(|_| TabaError::internal())?;
        Ok(Sha256::digest(content)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }
}

/// The error of an item, with the place it has in the request.
fn at(item: String, mut error: TabaError) -> TabaError {
    if error.details.is_empty() {
        let message = error.message.clone();
        let code = error.code;
        return error.with_detail(item, code, message);
    }
    for detail in &mut error.details {
        detail.field = format!("{item}.{}", detail.field.trim_start_matches("query."));
    }
    error
}

fn out_of_range(field: &str, message: String) -> TabaError {
    TabaError::new(ErrorCode::ValidationOutOfRange, message.clone()).with_detail(
        field,
        ErrorCode::ValidationOutOfRange,
        message,
    )
}

fn expired() -> TabaError {
    TabaError::new(
        ErrorCode::TransactionExpired,
        "The transaction's `id` is older than `transactions.retention`: whether it was committed is no longer known.",
    )
    .with_detail(
        "id",
        ErrorCode::TransactionExpired,
        "Older than `transactions.retention`.",
    )
}

fn id_conflict() -> TabaError {
    TabaError::new(
        ErrorCode::TransactionIdConflict,
        "Another transaction, with another content, has the same `id`.",
    )
}

/// What was decided is already applied: the message left the queue, or it is no longer held by this transaction.
fn already(error: &TabaError) -> bool {
    matches!(
        error.code,
        ErrorCode::MessageNotFound | ErrorCode::MessageStaleReceipt
    )
}

/// What was decided can no longer be applied, because its topic is gone or is another one now.
fn impossible(error: &TabaError) -> bool {
    matches!(
        error.code,
        ErrorCode::TopicNotFound | ErrorCode::TopicWrongType | ErrorCode::ValidationNotApplicable
    )
}

impl Transactions {
    fn retention_ms(&self) -> u64 {
        u64::try_from((self.rules.retention + SKEW).as_millis()).unwrap_or(u64::MAX)
    }

    /// Whether the outcome of the transaction may already have been forgotten.
    fn forgotten(&self, id: &str) -> bool {
        id::unix_millis_of(id)
            .is_none_or(|at| at.saturating_add(self.retention_ms()) < self.clock.now_millis())
    }

    /// When a transaction that ended now is forgotten: never while its `id` could still be repeated.
    fn forget_at(&self, id: &str) -> u64 {
        self.clock
            .now_millis()
            .max(id::unix_millis_of(id).unwrap_or(0))
            .saturating_add(self.retention_ms())
    }

    /// Commits a transaction, from any node: the view is committed, still committing (decided, but not applied within
    /// `write.commit.timeout`) or aborted. An error of the `5xx` means that the outcome is not known: the same call, with
    /// the same `id`, finds it out.
    pub async fn commit(&self, commit: Commit) -> Result<View, TabaError> {
        match self.ask(TxnCall::Commit(Box::new(commit))).await? {
            TxnReply::Native { view } => Ok(view),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// What became of a transaction, from any node.
    pub async fn status(&self, id: &str) -> Result<View, TabaError> {
        match self.ask(TxnCall::Status { id: id.to_owned() }).await? {
            TxnReply::Native { view } => Ok(view),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    pub(super) async fn status_here(&self, id: &str) -> Result<View, TabaError> {
        self.log
            .peek::<Record>(&key(id))
            .await?
            .map(|record| record.view(id))
            .ok_or_else(|| {
                TabaError::new(
                    ErrorCode::TransactionNotFound,
                    "No transaction with that `id` is known.",
                )
            })
    }

    /// The coordinator's side of [`Self::commit`]. The work goes on by itself if the caller gives up.
    pub(super) async fn commit_here(self: Arc<Self>, commit: Commit) -> Result<View, TabaError> {
        let id = commit.id.clone();
        let (decided_tx, mut decided) = watch::channel(None);
        let this = Arc::clone(&self);
        let mut task = tokio::spawn(this.run_commit(commit, decided_tx));
        let late = async {
            let view: View = match decided.wait_for(Option::is_some).await {
                Ok(view) => view.clone(),
                // It ended without a decision: the task has the answer.
                Err(_) => None,
            }?;
            tokio::time::sleep(self.streams.rules().commit_timeout).await;
            Some(view)
        };
        tokio::pin!(late);
        tokio::select! {
            done = &mut task => return done.map_err(|_| TabaError::internal())?,
            view = &mut late => if let Some(view) = view {
                tracing::debug!(transaction = %id, "the transaction is committed and still being applied");
                return Ok(view);
            }
        }
        task.await.map_err(|_| TabaError::internal())?
    }

    /// Erased to `dyn`: applying calls other nodes, and a call to this one comes back to the coordinator.
    fn run_commit(
        self: Arc<Self>,
        commit: Commit,
        decided: watch::Sender<Option<View>>,
    ) -> BoxFuture<'static, Result<View, TabaError>> {
        Box::pin(self.commit_work(commit, decided))
    }

    async fn commit_work(
        self: Arc<Self>,
        commit: Commit,
        decided: watch::Sender<Option<View>>,
    ) -> Result<View, TabaError> {
        let id = commit.id.clone();
        let hash = commit.hash()?;
        let entry = self.log.entry(&key(&id)).await?;
        if let Some(record) = entry.get::<Record>() {
            if record.hash != hash && !record.hash.is_empty() {
                return Err(id_conflict());
            }
            if record.status != Status::Committing {
                return Ok(record.view(&id));
            }
            decided.send_replace(Some(record.view(&id)));
            return self.finish(&entry, &id, record, true).await;
        }
        if self.forgotten(&id) {
            return Err(expired());
        }
        let parts = self.parts()?;
        let record = self.draft(parts, &commit, hash)?;
        let held: Vec<HeldMessage> = record.settle.iter().map(|s| s.held(&id)).collect();
        // From here on nobody starts to read for these groups until the transaction ended.
        let _moving = self.moving.begin(record.offsets.clone());
        let ready = match self.hold_offsets(&commit, &record.offsets).await {
            Ok(()) => self.hold(parts, &held).await,
            Err(refused) => Err(refused),
        };
        if let Err(failed) = ready {
            return match failed {
                // Nobody decided anything: the same call may still commit.
                Refusal::Transient(error) => Err(error),
                Refusal::Final { item, error } => {
                    let items = Items {
                        settle: record.settle_items(),
                        publish: record.results.iter().map(|r| r.topic.clone()).collect(),
                        offsets: record.items.offsets.clone(),
                    };
                    let aborted = Record {
                        items,
                        status: Status::Aborted,
                        due_ms: self.forget_at(&id),
                        settle: Vec::new(),
                        writes: Vec::new(),
                        bodies: Vec::new(),
                        offsets: Vec::new(),
                        results: Vec::new(),
                        reason: Some(Reason {
                            item,
                            code: error.code.as_str().to_owned(),
                            message: error.message,
                        }),
                        ..record
                    };
                    entry.put(Some(&aborted)).await?;
                    self.count("aborted");
                    tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                        "event.name" = "taba.transaction.aborted",
                        node = %self.streams.node_id(),
                        transaction = %id,
                        reason = %error.code,
                    }, "a transaction was aborted");
                    Ok(aborted.view(&id))
                }
            };
        }
        if let Err(error) = entry.put(Some(&record)).await {
            // The decision may be in the log: the messages stay held until somebody finds out.
            tracing::debug!(transaction = %id, "the decision was not confirmed");
            return Err(error);
        }
        self.count("committed");
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.decided",
            node = %self.streams.node_id(),
            transaction = %id,
            settle = record.settle.len(),
            writes = record.writes.len(),
        }, "a transaction was committed");
        decided.send_replace(Some(record.view(&id)));
        self.finish(&entry, &id, record, false).await
    }

    /// Checks and renews the leases of the partitions whose offsets move.
    async fn hold_offsets(&self, commit: &Commit, moves: &[GroupMove]) -> Result<(), Refusal> {
        let held = commit.offsets.iter().zip(moves).map(|(asked, item)| {
            Box::pin(self.streams.group_hold(
                &item.target.topic,
                &item.target.topic_id,
                item.target.partition,
                &item.group,
                asked.generation,
                item.offset,
            ))
        });
        let mut failed = Ok(());
        for (at, result) in futures_util::future::join_all(held)
            .await
            .into_iter()
            .enumerate()
        {
            match result {
                Ok(()) => {}
                Err(error) if error.status() < 500 && error.code != ErrorCode::ClusterConflict => {
                    return Err(Refusal::Final {
                        item: format!("offsets[{at}]"),
                        error,
                    });
                }
                Err(error) => failed = Err(Refusal::Transient(unavailable(&error))),
            }
        }
        failed
    }

    /// The offsets of the group that the committed transactions of the partition have not moved yet.
    pub(super) async fn native_moves(
        &self,
        partition: u32,
        group: &str,
        text: &str,
    ) -> Result<Vec<(String, u32)>, TabaError> {
        let found = self.log.scan::<Record>(partition, PREFIX, text).await?;
        Ok(found
            .iter()
            .filter(|(_, record)| record.status == Status::Committing)
            .flat_map(|(_, record)| moves_of(&record.offsets, group))
            .collect())
    }

    /// Holds every message, or none: the ones already held are given back when one cannot be.
    async fn hold(&self, parts: &Parts, held: &[HeldMessage]) -> Result<(), Refusal> {
        let mut left: Vec<usize> = (0..held.len()).collect();
        let mut done: Vec<usize> = Vec::with_capacity(held.len());
        let mut failed: Option<Refusal> = None;
        let mut pause = APPLY_AGAIN.0;
        for attempt in 1..=HOLD_ATTEMPTS {
            if left.is_empty() {
                break;
            }
            let items = left.iter().map(|at| held[*at].clone()).collect();
            let results = parts.queues.hold(items).await;
            let mut again = Vec::new();
            for (at, result) in left.into_iter().zip(results) {
                match result {
                    Ok(()) => done.push(at),
                    Err(error)
                        if error.status() < 500 && error.code != ErrorCode::ClusterConflict =>
                    {
                        if !matches!(failed, Some(Refusal::Final { .. })) {
                            failed = Some(Refusal::Final {
                                item: format!("settle[{at}]"),
                                error,
                            });
                        }
                    }
                    Err(error) if attempt == HOLD_ATTEMPTS => {
                        if failed.is_none() {
                            failed = Some(Refusal::Transient(unavailable(&error)));
                        }
                    }
                    Err(_) => again.push(at),
                }
            }
            left = again;
            if failed.is_some() {
                break;
            }
            if !left.is_empty() {
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(APPLY_AGAIN.1);
            }
        }
        let Some(failed) = failed else {
            return Ok(());
        };
        // Best effort: whatever stays held is asked about when its deadline passes. All of them, because one that
        // failed may have been held all the same (its confirmation was lost).
        parts.queues.unhold(held.to_vec(), None).await;
        Err(failed)
    }

    /// Applies what the record says until nothing is left, and closes it. Whoever has the entry leads the partition: a
    /// node that stopped leading it leaves the rest to the one that took over. `again`: some of it may already be applied.
    pub(super) async fn finish(
        &self,
        entry: &Entry<'_>,
        id: &str,
        mut record: Record,
        mut again: bool,
    ) -> Result<View, TabaError> {
        let parts = self.parts()?;
        let mut pause = APPLY_AGAIN.0;
        let mut round = 0u32;
        let mut settled = false;
        while !self
            .apply(parts, id, &mut record, &mut settled, again)
            .await
        {
            again = true;
            round += 1;
            if round.is_power_of_two() {
                tracing::warn!(
                    transaction = %id,
                    writes = record.writes.len(),
                    settle = record.settle.len(),
                    "a committed transaction is not all applied yet: trying again"
                );
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(APPLY_AGAIN.1);
            self.streams
                .internal_term(partition_of(&key(id)))
                .await
                .map_err(|_| undetermined())?;
        }
        for outcome in &record.results {
            if let Some(deliveries) = &outcome.deliveries {
                let copies: Vec<DistributorDelivery> = deliveries
                    .iter()
                    .map(|copy| DistributorDelivery {
                        topic: copy.topic.clone(),
                        result: Ok(copy.id.clone().unwrap_or_default()),
                    })
                    .collect();
                parts.messages.record_distributor(&outcome.topic, &copies);
            }
        }
        record.status = Status::Committed;
        record.due_ms = self.forget_at(id);
        record.bodies.clear();
        let view = record.view(id);
        if let Err(error) = entry.put(Some(&record)).await {
            // It is committed and applied; whoever leads next applies it again, with no effect.
            tracing::debug!(%error, transaction = %id, "the end of a transaction was not confirmed");
        }
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.applied",
            node = %self.streams.node_id(),
            transaction = %id,
        }, "a transaction was applied");
        Ok(view)
    }

    /// One attempt at everything that is left; whether nothing is left. The settled messages stay in the record, for
    /// whoever asks about them.
    async fn apply(
        &self,
        parts: &Parts,
        id: &str,
        record: &mut Record,
        settled: &mut bool,
        again: bool,
    ) -> bool {
        let writes = std::mem::take(&mut record.writes);
        let offsets = std::mem::take(&mut record.offsets);
        let already_settled = *settled;
        let (writes, now_settled, offsets) = futures_util::join!(
            self.apply_writes(parts, record, writes, again),
            async { already_settled || self.apply_settle(parts, id, record).await },
            self.move_offsets(offsets, false)
        );
        *settled = now_settled;
        let (left, outcomes) = writes;
        for (place, outcome) in outcomes {
            let slot = record.outcome(place);
            let topic = std::mem::take(&mut slot.topic);
            *slot = Outcome { topic, ..outcome };
        }
        record.writes = left;
        record.offsets = offsets;
        record.writes.is_empty() && record.offsets.is_empty() && *settled
    }

    async fn apply_settle(&self, parts: &Parts, id: &str, record: &Record) -> bool {
        let now = self.clock.now_millis();
        let (acks, released, dead) = (
            record.held(id, Action::Ack),
            record.held(id, Action::Release),
            record.held(id, Action::DeadLetter),
        );
        let (acks, released, dead) = futures_util::join!(
            parts.queues.ack(acks),
            parts.queues.unhold(released, Some(now)),
            futures_util::future::join_all(dead.into_iter().map(|item| self.dead_letter(item)))
        );
        let mut done = true;
        for result in acks.into_iter().chain(released).chain(dead) {
            match result {
                Ok(()) => {}
                Err(error) if already(&error) || impossible(&error) => {}
                Err(error) => {
                    tracing::debug!(%error, transaction = %id, "a message was not settled yet");
                    done = false;
                }
            }
        }
        done
    }

    /// Moves a held message to the dead-letter: its owner does it.
    pub(super) async fn dead_letter(&self, item: HeldMessage) -> Result<(), TabaError> {
        let owner = self.parts()?.queues.owner(&item)?;
        let call = TxnCall::DeadLetter { item };
        match self.streams.call_node(owner, StreamCall::Txn(call)).await? {
            StreamReply::Txn(TxnReply::Done) => Ok(()),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// Writes what it can: what is left, and where what was written went.
    async fn apply_writes(
        &self,
        parts: &Parts,
        record: &Record,
        writes: Vec<Write>,
        again: bool,
    ) -> (Vec<Write>, Vec<(Place, Outcome)>) {
        let body = |at: usize| -> Bytes {
            record
                .bodies
                .get(at)
                .map(|b| Bytes::copy_from_slice(&b.0))
                .unwrap_or_default()
        };
        let mut left: Vec<Write> = Vec::new();
        let mut outcomes: Vec<(Place, Outcome)> = Vec::new();
        let mut plain: Vec<Write> = Vec::new();
        // The messages of one group go in the order of the transaction, one at a time.
        let mut groups: BTreeMap<(String, String), Vec<Write>> = BTreeMap::new();
        let mut batches: Vec<Write> = Vec::new();
        for write in writes {
            let (topic, topic_id) = write.target();
            if parts
                .topics
                .get(topic)
                .ok()
                .is_none_or(|v| v.definition.id != topic_id)
            {
                // Deleted (and maybe created again) after the decision: there is nowhere to write it.
                tracing::warn!(
                    topic,
                    "a committed publication was dropped: its topic no longer exists"
                );
                continue;
            }
            match &write {
                Write::Queue { .. } => plain.push(write),
                Write::Fifo {
                    topic, group_id, ..
                } => groups
                    .entry((topic.clone(), group_id.clone()))
                    .or_default()
                    .push(write),
                Write::Stream { .. } => batches.push(write),
            }
        }
        let queue = async {
            let items = plain
                .iter()
                .filter_map(|write| match write {
                    Write::Queue {
                        topic,
                        id,
                        body: at,
                        content_type,
                        group_id,
                        until_ms,
                        ..
                    } => Some(QueueMessage {
                        topic: topic.clone(),
                        id: id.clone(),
                        body: body(*at),
                        content_type: content_type.clone(),
                        group_id: group_id.clone(),
                        invisible_until_ms: *until_ms,
                    }),
                    _ => None,
                })
                .collect();
            parts.queues.publish(items).await
        };
        let fifo = futures_util::future::join_all(groups.into_values().map(|group| async {
            let mut done = Vec::new();
            let mut group = group.into_iter();
            while let Some(write) = group.next() {
                let Write::Fifo {
                    place,
                    topic,
                    body: at,
                    content_type,
                    group_id,
                    deduplication_id,
                    ..
                } = &write
                else {
                    continue;
                };
                let item = FifoMessage {
                    topic: topic.clone(),
                    body: body(*at),
                    content_type: content_type.clone(),
                    group_id: group_id.clone(),
                    deduplication_id: deduplication_id.clone(),
                };
                match parts.queues.publish_fifo(item).await {
                    Ok((id, duplicate)) => done.push((
                        *place,
                        Outcome {
                            id: Some(id),
                            duplicate: Some(duplicate),
                            ..Outcome::default()
                        },
                    )),
                    Err(error) if impossible(&error) => {}
                    Err(_) => {
                        let mut rest = vec![write];
                        rest.extend(group);
                        return (rest, done);
                    }
                }
            }
            (Vec::new(), done)
        }));
        let streams = futures_util::future::join_all(batches.into_iter().map(|write| async {
            let Write::Stream {
                places,
                topic,
                topic_id,
                partition,
                require_key,
                at_ms,
                batch,
            } = &write
            else {
                return (None, Vec::new());
            };
            let produced = self
                .streams
                .produce(ProduceRequest {
                    topic: topic.clone(),
                    topic_id: topic_id.clone(),
                    partition: *partition,
                    batches: batch.clone(),
                    acks: Acks::Quorum,
                    require_key: *require_key,
                    transactional_id: None,
                    find_from_ms: again.then_some(*at_ms),
                })
                .await;
            match produced {
                Ok(produced) => {
                    let base = produced.offsets.first().map_or(0, |(base, _)| *base);
                    let done = places
                        .iter()
                        .zip(base..)
                        .map(|(place, offset)| {
                            let at = u64::try_from(*at_ms).unwrap_or(0);
                            let outcome = Outcome {
                                id: Some(id::record_id(at, *partition, offset)),
                                partition: Some(*partition),
                                offset: Some(offset),
                                ..Outcome::default()
                            };
                            (*place, outcome)
                        })
                        .collect();
                    (None, done)
                }
                Err(error) if impossible(&error) => (None, Vec::new()),
                Err(_) => (Some(write), Vec::new()),
            }
        }));
        let (queued, fifo, streams) = futures_util::join!(queue, fifo, streams);
        for (write, result) in plain.into_iter().zip(queued) {
            match result {
                Ok(()) => {}
                Err(error) if already(&error) || impossible(&error) => {}
                Err(_) => left.push(write),
            }
        }
        for (rest, done) in fifo {
            left.extend(rest);
            outcomes.extend(done);
        }
        for (rest, done) in streams {
            left.extend(rest);
            outcomes.extend(done);
        }
        (left, outcomes)
    }

    /// Checks everything and chooses what does not depend on the moment it is applied: the `id`s, the queues a
    /// distributor reaches, the partitions. No effect.
    fn draft(&self, parts: &Parts, commit: &Commit, hash: String) -> Result<Record, TabaError> {
        let max = self.rules.max_operations;
        let too_many = |count: usize| {
            out_of_range(
                "publish",
                format!(
                    "The transaction has {count} operations, counting each queue and stream of a distributor; the limit is {max}."
                ),
            )
        };
        let mut settle = Vec::with_capacity(commit.settle.len());
        let mut seen = std::collections::HashSet::new();
        for (i, item) in commit.settle.iter().enumerate() {
            let field = format!("settle[{i}]");
            let checked = parts.messages.queue_view(&item.topic).and_then(|view| {
                parts.messages.ack_params(Some(&item.receipt_token))?;
                if !seen.insert((item.topic.as_str(), item.id.as_str())) {
                    return Err(TabaError::new(
                        ErrorCode::ValidationFailed,
                        "The same message appears twice.",
                    ));
                }
                if item.action == Action::DeadLetter
                    && (view.dead_letter_of.is_some()
                        || view.definition.queue().is_some_and(|q| q.fifo))
                {
                    return Err(TabaError::new(
                        ErrorCode::ValidationNotApplicable,
                        "`deadLetter` does not apply to a FIFO queue nor to a dead-letter.",
                    ));
                }
                Ok(view)
            });
            let view = checked.map_err(|e| at(field, e))?;
            settle.push(SettleRecord {
                topic: view.definition.name.clone(),
                topic_id: view.definition.id.clone(),
                id: item.id.clone(),
                receipt: item.receipt_token.clone(),
                action: item.action,
            });
        }
        let mut offsets = Vec::with_capacity(commit.offsets.len());
        for (i, item) in commit.offsets.iter().enumerate() {
            let moved = self
                .draft_offset(parts, item, &offsets)
                .map_err(|e| at(format!("offsets[{i}]"), e))?;
            offsets.push(moved);
        }
        let before = settle.len() + offsets.len();
        let mut drafting = Drafting {
            transaction: self,
            parts,
            id: &commit.id,
            now_ms: self.clock.now_millis(),
            writes: Vec::new(),
            lanes: BTreeMap::new(),
        };
        let mut bodies = Vec::with_capacity(commit.publish.len());
        let mut results = Vec::with_capacity(commit.publish.len());
        for (i, item) in commit.publish.iter().enumerate() {
            let outcome = drafting
                .publish(i, item)
                .map_err(|e| at(format!("publish[{i}]"), e))?;
            let count = before + drafting.count();
            if count > max {
                return Err(too_many(count));
            }
            results.push(outcome);
            bodies.push(Body(item.body.clone()));
        }
        let writes = drafting.close();
        // Only what a queue or a FIFO queue writes reads the bodies: a stream's batch has its own.
        let read: std::collections::HashSet<usize> = writes
            .iter()
            .filter_map(|write| match write {
                Write::Queue { body, .. } | Write::Fifo { body, .. } => Some(*body),
                Write::Stream { .. } => None,
            })
            .collect();
        for (i, body) in bodies.iter_mut().enumerate() {
            if !read.contains(&i) {
                body.0 = Vec::new();
            }
        }
        let items = Items {
            offsets: offsets
                .iter()
                .map(|o| OffsetItem {
                    topic: o.target.topic.clone(),
                    partition: o.target.partition,
                    group: o.group.clone(),
                    offset: o.offset,
                })
                .collect(),
            ..Items::default()
        };
        Ok(Record {
            items,
            status: Status::Committing,
            owner: commit.owner.clone(),
            origin: commit.origin,
            hash,
            due_ms: 0,
            settle,
            writes,
            bodies,
            offsets,
            results,
            reason: None,
        })
    }

    fn draft_offset(
        &self,
        parts: &Parts,
        item: &Offset,
        others: &[GroupMove],
    ) -> Result<GroupMove, TabaError> {
        let view = parts.topics.get(&item.topic)?;
        let Some(stream) = view.definition.stream() else {
            return Err(TabaError::new(
                ErrorCode::TopicWrongType,
                "Only a stream has offsets; a message of a queue goes in `settle`.",
            ));
        };
        if item.partition >= stream.partitions {
            return Err(TabaError::new(
                ErrorCode::ValidationOutOfRange,
                format!("The stream has partitions 0 to {}.", stream.partitions - 1),
            ));
        }
        let moved = GroupMove {
            group: item.group.clone(),
            target: Target {
                topic: view.definition.name.clone(),
                topic_id: view.definition.id.clone(),
                partition: item.partition,
            },
            offset: item.offset,
        };
        if others
            .iter()
            .any(|o| o.group == moved.group && o.target == moved.target)
        {
            return Err(TabaError::new(
                ErrorCode::ValidationFailed,
                "The same partition appears twice for the group.",
            ));
        }
        Ok(moved)
    }

    /// What happens to a message the transaction holds, when its owner asks (the deadline passed).
    pub(super) async fn fate(&self, item: &HeldMessage, id: &str) -> Result<Fate, TabaError> {
        // Whoever has the entry is preparing it or applying it.
        let Some(entry) = self.log.try_entry(&key(id)).await? else {
            return Ok(Fate::Pending);
        };
        let Some(record) = entry.get::<Record>() else {
            // Too old to be repeated: nobody can commit it any more.
            if !self.forgotten(id) {
                let aborted = Record {
                    status: Status::Aborted,
                    owner: String::new(),
                    origin: Origin::default(),
                    hash: String::new(),
                    due_ms: self.forget_at(id),
                    settle: Vec::new(),
                    writes: Vec::new(),
                    bodies: Vec::new(),
                    offsets: Vec::new(),
                    results: Vec::new(),
                    reason: Some(Reason {
                        item: "id".into(),
                        code: ErrorCode::TransactionAborted.as_str().to_owned(),
                        message: "It was not decided before a message it held came due.".into(),
                    }),
                    items: Items::default(),
                };
                entry.put(Some(&aborted)).await?;
                self.count("aborted");
                tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                    "event.name" = "taba.transaction.aborted",
                    node = %self.streams.node_id(),
                    transaction = %id,
                    reason = "undecided",
                }, "a transaction was aborted");
            }
            return Ok(Fate::Released);
        };
        Ok(match record.status {
            Status::Committing => Fate::Pending,
            Status::Aborted => Fate::Released,
            Status::Committed => record
                .settle
                .iter()
                .find(|s| s.topic == item.topic && s.id == item.id)
                .map_or(Fate::Released, |s| Fate::Settled(s.action)),
        })
    }

    /// What the coordinator owes a transaction whose time came: the end of one that was being applied when its
    /// coordinator was lost, or to forget one that ended long ago.
    pub(super) async fn due(&self, entry: &Entry<'_>, id: &str) -> Result<(), TabaError> {
        let Some(record) = entry.get::<Record>() else {
            return Ok(());
        };
        if record.status != Status::Committing {
            return entry.put::<Record>(None).await;
        }
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.recovered",
            node = %self.streams.node_id(),
            transaction = %id,
        }, "a committed transaction whose coordinator was lost is being applied");
        self.finish(entry, id, record, true).await.map(|_| ())
    }
}

/// Why the messages could not be held.
enum Refusal {
    /// The message is gone or was delivered to somebody else.
    Final { item: String, error: TabaError },
    /// The quorum did not close.
    Transient(TabaError),
}

fn unavailable(error: &TabaError) -> TabaError {
    TabaError::new(
        ErrorCode::ClusterQuorumUnavailable,
        format!(
            "The messages could not be held: {}. Nothing was applied; repeat with the same `id`.",
            error.message
        ),
    )
    .with_retry_after(1)
}

/// The records of one partition and the places of their outcomes.
struct Lane {
    topic_id: String,
    require_key: bool,
    places: Vec<Place>,
    records: Vec<JsonRecord>,
}

/// The publications of a transaction being drafted.
struct Drafting<'a> {
    transaction: &'a Transactions,
    parts: &'a Parts,
    id: &'a str,
    now_ms: u64,
    writes: Vec<Write>,
    lanes: BTreeMap<(String, u32), Lane>,
}

impl Drafting<'_> {
    /// How many messages and records there are.
    fn count(&self) -> usize {
        self.writes.len() + self.lanes.values().map(|l| l.records.len()).sum::<usize>()
    }

    fn publish(&mut self, item: usize, publish: &Publish) -> Result<Outcome, TabaError> {
        let view = self.parts.topics.get(&publish.topic)?;
        let name = view.definition.name.clone();
        if view.definition.prefixes().is_none() {
            let id = self.target((item, None), &view, publish, false)?;
            return Ok(Outcome {
                topic: name,
                id,
                ..Outcome::default()
            });
        }
        self.parts.messages.validate_publish(&request_of(publish))?;
        let limit = self.parts.messages.distributor_limit();
        if publish.body.len() as u64 > limit {
            return Err(TabaError::new(
                ErrorCode::MessageTooLarge,
                format!("The body exceeds the topic's limit of {limit} bytes."),
            ));
        }
        let routing = Routing {
            key: publish.routing_key.clone(),
            headers: publish.routing_headers.clone(),
        };
        let topics = &self.parts.topics;
        let mut targets = topics.distribution_queues(&view.definition, &routing);
        targets.extend(topics.distribution_streams(&view.definition, &routing));
        if let Some(max) = self.parts.messages.distributor_max_targets()
            && targets.len() as u64 > max
        {
            return Err(TabaError::new(
                ErrorCode::DistributorTooManyTargets,
                format!("The publication matches more than {max} queues and streams."),
            ));
        }
        let mut deliveries = Vec::with_capacity(targets.len());
        for (n, target) in targets.iter().enumerate() {
            let id = self.target((item, Some(n)), target, publish, true)?;
            deliveries.push(Outcome {
                topic: target.definition.name.clone(),
                id,
                ..Outcome::default()
            });
        }
        Ok(Outcome {
            topic: name,
            deliveries: Some(deliveries),
            ..Outcome::default()
        })
    }

    /// One queue or stream: the message's `id`, when it is already known.
    fn target(
        &mut self,
        place: Place,
        view: &TopicView,
        publish: &Publish,
        copy: bool,
    ) -> Result<Option<String>, TabaError> {
        let not_applicable = |field: &str, to: &str| {
            TabaError::new(
                ErrorCode::ValidationNotApplicable,
                format!("`{field}` does not apply to {to}."),
            )
            .with_detail(
                field,
                ErrorCode::ValidationNotApplicable,
                format!("Does not apply to {to}."),
            )
        };
        let (topic, topic_id) = (view.definition.name.clone(), view.definition.id.clone());
        if let Some(stream) = view.definition.stream() {
            if publish.delay_secs.is_some() {
                return Err(not_applicable("delaySeconds", "a stream"));
            }
            // A distributor ignores it on its streams (STR-07).
            if publish.deduplication_id.is_some() && !copy {
                return Err(not_applicable("deduplicationId", "a stream"));
            }
            let compacts = stream.cleanup.compacts();
            let tombstone = publish.tombstone && !copy;
            if tombstone && (!compacts || !publish.body.is_empty()) {
                return Err(not_applicable(
                    "tombstone",
                    "a stream that is not compacted, nor to a record with a body",
                ));
            }
            check_header_names(publish.headers.keys())?;
            let record = JsonRecord {
                body: publish.body.clone(),
                content_type: publish.content_type.clone().filter(|_| !tombstone),
                group_id: publish.group_id.clone(),
                headers: if copy {
                    Vec::new()
                } else {
                    publish.headers.clone().into_iter().collect()
                },
                tombstone,
            };
            if let Some(group) = &record.group_id {
                crate::core::validation::message_key("groupId", group)?;
            } else if compacts {
                return Err(crate::engine::log::key_required());
            }
            let streams = &self.transaction.streams;
            if !tombstone {
                let limit = view
                    .max_message_bytes()
                    .unwrap_or(streams.rules().max_message_bytes_default);
                check_record(&record, limit)?;
            }
            let partition = streams.choose_partition(
                stream.partitions,
                publish.partition.filter(|_| !copy),
                record.group_id.as_deref().map(str::as_bytes),
            )?;
            let lane = self.lanes.entry((topic, partition)).or_insert(Lane {
                topic_id,
                require_key: compacts,
                places: Vec::new(),
                records: Vec::new(),
            });
            lane.places.push(place);
            lane.records.push(record);
            return Ok(None);
        }
        if !copy {
            for (field, given) in [
                ("partition", publish.partition.is_some()),
                ("headers", !publish.headers.is_empty()),
                ("tombstone", publish.tombstone),
            ] {
                if given {
                    return Err(not_applicable(field, "a queue"));
                }
            }
        }
        let request = request_of(publish);
        if view.definition.queue().is_some_and(|q| q.fifo) {
            let (_, group_id) = self.parts.messages.check_fifo_request(view, &request)?;
            let deduplication_id = publish
                .deduplication_id
                .clone()
                // The same body twice in a transaction is two messages; the transaction again is not.
                .unwrap_or_else(|| format!("{}-{}", self.id, place.0));
            self.writes.push(Write::Fifo {
                place,
                topic,
                topic_id,
                body: place.0,
                content_type: content_type_of(publish),
                group_id,
                deduplication_id,
            });
            return Ok(None);
        }
        let (meta, _) = self.parts.messages.draft_publish(view, &request)?;
        self.writes.push(Write::Queue {
            place,
            topic,
            topic_id,
            id: meta.id.clone(),
            body: place.0,
            content_type: meta.content_type,
            group_id: meta.group_id,
            until_ms: meta.invisible_until_ms,
        });
        Ok(Some(meta.id))
    }

    fn close(mut self) -> Vec<Write> {
        let at_ms = i64::try_from(self.now_ms).unwrap_or(i64::MAX);
        for ((topic, partition), lane) in self.lanes {
            // A producer of its own: the partition writes the batch once, however many times it comes.
            let producer = self.transaction.streams.new_once_producer_id();
            self.writes.push(Write::Stream {
                places: lane.places,
                topic,
                topic_id: lane.topic_id,
                partition,
                require_key: lane.require_key,
                at_ms,
                batch: encode_json_records_from(&lane.records, at_ms, producer),
            });
        }
        self.writes
    }
}

fn content_type_of(publish: &Publish) -> String {
    publish
        .content_type
        .clone()
        .unwrap_or_else(|| DEFAULT_CONTENT_TYPE.to_owned())
}

fn request_of(publish: &Publish) -> PublishRequest {
    PublishRequest {
        body: Bytes::copy_from_slice(&publish.body),
        content_type: publish.content_type.clone(),
        group_id: publish.group_id.clone(),
        deduplication_id: publish.deduplication_id.clone(),
        delay_secs: publish.delay_secs,
        routing: Routing::default(),
    }
}
