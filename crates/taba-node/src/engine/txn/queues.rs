//! What the coordinator asks of the queues (TR-03): the publications and acks of a transaction, all of them **idempotent**,
//! because a coordinator that took over applies the decision again. The cluster implements it over the same two phases
//! by quorum of any message (`cluster/replication/messages_api/transaction.rs`).

use bytes::Bytes;
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};

use crate::core::error::TabaError;

/// A message to publish on a plain queue, with its `id` already chosen.
#[derive(Debug, Clone)]
pub struct QueueMessage {
    pub topic: String,
    pub id: String,
    pub body: Bytes,
    pub content_type: String,
    pub group_id: Option<String>,
    /// The end of its `delaySeconds`; 0 without one.
    pub invisible_until_ms: u64,
}

/// A message to publish on a FIFO queue: the group's primary chooses the `id`, once per `deduplication_id`.
#[derive(Debug, Clone)]
pub struct FifoMessage {
    pub topic: String,
    pub body: Bytes,
    pub content_type: String,
    pub group_id: String,
    pub deduplication_id: String,
}

/// A message a transaction holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldMessage {
    pub topic: String,
    pub id: String,
    /// The held receipt (`engine/messages/held.rs`).
    pub token: String,
}

/// Each result is of the item in the same position. `message.not-found` and `message.stale-receipt` on what was decided
/// mean that it was already applied.
pub trait Queues: Send + Sync {
    fn publish(&self, items: Vec<QueueMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>>;
    /// The message's `id`, and whether it was already there.
    fn publish_fifo(&self, item: FifoMessage) -> BoxFuture<'_, Result<(String, bool), TabaError>>;
    fn hold(&self, items: Vec<HeldMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>>;
    /// Gives the messages back with the deadline they had or, with `until_ms`, a new one.
    fn unhold(
        &self,
        items: Vec<HeldMessage>,
        until_ms: Option<u64>,
    ) -> BoxFuture<'_, Vec<Result<(), TabaError>>>;
    fn ack(&self, items: Vec<HeldMessage>) -> BoxFuture<'_, Vec<Result<(), TabaError>>>;
    /// The node that owns the message, the one that can move it to the dead-letter.
    fn owner(&self, item: &HeldMessage) -> Result<String, TabaError>;
    /// Moves the message to the dead-letter, on its owner.
    fn dead_letter(&self, item: HeldMessage) -> BoxFuture<'_, Result<(), TabaError>>;
}
