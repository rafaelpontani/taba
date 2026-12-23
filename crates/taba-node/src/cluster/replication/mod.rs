//! Replication between nodes (doc 05, section 7.2; doc 13; doc 14): the write, invisibility and ack
//! by quorum, `take` and the signals between nodes.
//!
//! - [`Replica`]: the side that **receives** the register, the commit and the rollback.
//! - [`coordinator`]: the side that **coordinates** the two phases over the responsible nodes.
//! - [`ClusterMessages`]: the node's messages API in the cluster (publish, consume, ack...).
//! - [`Signals`]: which nodes have ready messages and listeners, and who is in drain.
//!
//! - [`Syncer`] and [`BlockSource`]: the block synchronization of a node that joins and the side that serves it.
//!
//! [`Replication`] puts the pieces together and serves the calls of other nodes that are not members'.

pub mod coordinator;
mod definitions;
mod forward;
mod messages_api;
mod replica;
mod signals;

use std::sync::Arc;

pub use definitions::{Definitions, Pulled, Stored};
pub use forward::{ForwardExecutor, Forwarder};
pub use messages_api::{ClusterMessages, DeadLetterNow};
pub use replica::Replica;
pub use signals::{ListenerGuard, Signals};

use super::channel::Channels;
use super::protocol::{Request, Response, Step};
use super::recovery::Recovery;
use super::service::ClusterService;
use super::state::NodeState;
use super::sync::{BlockSource, SyncRules, Syncer};
use super::vote::Voting;
use crate::core::clock::Clock;
use crate::core::error::{ErrorCode, TabaError};
use crate::engine::messages::{ClusterHooks, DeadLetterJob, Messages, Placement};
use crate::engine::tokens::Tokens;
use crate::engine::topics::Topics;
use crate::storage::losses::LossStore;
use crate::storage::versions::{VersionRow, VersionStore};
use crate::telemetry::Telemetry;

/// The node is a message's delivery owner if it is the primary of its block on the ring (doc 13, 12.7).
struct RingPlacement(Arc<ClusterService>);

impl Placement for RingPlacement {
    /// A node that is still syncing owns nothing: the messages of its blocks are only delivered
    /// when it becomes ready (doc 13, section 12.7).
    fn is_owner(&self, _topic: &str, _id: &str, _group: Option<&str>, position: u64) -> bool {
        self.0.node_state() == NodeState::Active
            && self
                .0
                .membership()
                .ring()
                .primary(position)
                .is_some_and(|primary| primary == self.0.node_id())
    }

    fn is_responsible(&self, position: u64) -> bool {
        let factor = self.0.rules().replication_factor.max(1) as usize;
        let me = self.0.node_id();
        self.0
            .membership()
            .ring()
            .owners(position, factor)
            .contains(&me.as_str())
    }
}

/// What is left to whoever starts the node after attaching the cluster to the engine.
pub struct Attached {
    pub replication: Arc<Replication>,
    /// The background work: moves to the dead-letter to coordinate.
    pub dead_letters: tokio::sync::mpsc::UnboundedReceiver<DeadLetterJob>,
    /// The background work: messages a transaction held and whose deadline passed, to ask about.
    pub held: tokio::sync::mpsc::UnboundedReceiver<crate::engine::messages::HeldJob>,
}

/// Attaches the cluster to the message engine: who the owner is, the dead-letter queue, the signals of
/// ready, and the owner's re-evaluation on each member change.
#[allow(clippy::too_many_arguments)]
pub fn attach(
    service: &Arc<ClusterService>,
    messages: &Arc<Messages>,
    topics: &Arc<Topics>,
    tokens: &Arc<Tokens>,
    clock: Arc<dyn Clock>,
    telemetry: Arc<Telemetry>,
    losses: LossStore,
    sync_rules: SyncRules,
    versions: (VersionStore, Vec<VersionRow>),
) -> Attached {
    let replica = Replica::new(
        messages.clone(),
        topics.clone(),
        clock,
        telemetry,
        service.rules().pending_ttl,
    );
    let signals = Signals::new(service.clone(), messages.clone());
    let cluster_messages = ClusterMessages::new(
        service.clone(),
        messages.clone(),
        topics.clone(),
        signals.clone(),
        replica.clone(),
    );
    let definitions = Definitions::new(
        service.clone(),
        topics.clone(),
        tokens.clone(),
        versions.0,
        versions.1,
    );
    let recovery = Recovery::new(
        service.clone(),
        messages.clone(),
        losses.clone(),
        sync_rules.max_items,
    );
    topics.set_replicator(definitions.clone());
    tokens.set_replicator(definitions.clone());
    let forwarder = Forwarder::new(service.clone(), signals.clone());
    let syncer = Syncer::new(
        service.clone(),
        messages.clone(),
        definitions.clone(),
        replica.clone(),
        losses,
        sync_rules.clone(),
    );
    let source = BlockSource::new(service.clone(), messages.clone(), sync_rules);
    let channels = Channels::new(service.clone());
    channels.set_signals(&signals);
    signals.set_channels(channels.clone());
    let voting = Voting::new(service.clone(), channels.clone());
    {
        let voting = voting.clone();
        channels.set_on_down(Arc::new(move |node, reason| {
            voting.open_in_background(node, reason);
        }));
        let for_exclusion = service.clone();
        channels.set_on_excluded(Arc::new(move |peer| {
            let service = for_exclusion.clone();
            tokio::spawn(async move { service.check_exclusion(&peer).await });
        }));
        let signals = signals.clone();
        service.on_node_failed_hook(Box::new(move || signals.announce_failed()));
    }
    let replication = Replication::new(
        service.clone(),
        replica,
        cluster_messages,
        signals.clone(),
        definitions,
        forwarder,
        syncer,
        source,
        channels,
        voting,
        recovery,
    );
    service.set_replication(replication.clone());

    let (dead_letters_tx, dead_letters) = tokio::sync::mpsc::unbounded_channel();
    let (held_tx, held) = tokio::sync::mpsc::unbounded_channel();
    let ready = signals.ready_sender();
    messages.enable_cluster(ClusterHooks {
        placement: Arc::new(RingPlacement(service.clone())),
        dead_letters: dead_letters_tx,
        held: held_tx,
        ready: Arc::new(move |topic, has_ready| {
            let _ = ready.send((topic.to_owned(), has_ready));
        }),
    });
    {
        let (messages, signals) = (messages.clone(), signals);
        let weak = Arc::downgrade(&replication);
        service.set_on_change(Arc::new(move || {
            let messages = messages.clone();
            tokio::task::spawn_blocking(move || messages.reown());
            signals.membership_changed();
            // The streams' partitions move with the ring too (doc 53).
            if let Some(streams) = weak.upgrade().and_then(|r| r.streams.get().cloned()) {
                streams.ring_changed();
            }
        }));
    }
    Attached {
        replication,
        dead_letters,
        held,
    }
}

pub struct Replication {
    service: Arc<ClusterService>,
    pub replica: Arc<Replica>,
    pub messages: Arc<ClusterMessages>,
    pub signals: Arc<Signals>,
    pub definitions: Arc<Definitions>,
    pub forwarder: Arc<Forwarder>,
    pub syncer: Arc<Syncer>,
    pub source: BlockSource,
    pub channels: Arc<Channels>,
    pub voting: Arc<Voting>,
    pub recovery: Arc<Recovery>,
    /// The stream engine (doc 53), set by the node after the cluster is built.
    streams: std::sync::OnceLock<Arc<crate::engine::log::Streams>>,
}

impl Replication {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        service: Arc<ClusterService>,
        replica: Arc<Replica>,
        messages: Arc<ClusterMessages>,
        signals: Arc<Signals>,
        definitions: Arc<Definitions>,
        forwarder: Arc<Forwarder>,
        syncer: Arc<Syncer>,
        source: BlockSource,
        channels: Arc<Channels>,
        voting: Arc<Voting>,
        recovery: Arc<Recovery>,
    ) -> Arc<Self> {
        Arc::new(Self {
            service,
            replica,
            messages,
            signals,
            definitions,
            forwarder,
            syncer,
            source,
            channels,
            voting,
            recovery,
            streams: std::sync::OnceLock::new(),
        })
    }

    /// The stream engine that serves the other nodes' `/cluster/streams/*` calls.
    pub fn set_streams(&self, streams: Arc<crate::engine::log::Streams>) {
        let _ = self.streams.set(streams);
    }

    fn streams(&self) -> Result<&Arc<crate::engine::log::Streams>, TabaError> {
        self.streams.get().ok_or_else(TabaError::route_not_found)
    }

    /// Clears the local state when the node comes back from the drain as a new node: definitions, tokens, messages
    /// and what it knew of the other nodes (doc 04, section 6.10).
    pub async fn reset_local(&self) {
        self.definitions.wipe().await;
        let messages = self.messages.messages().clone();
        let _ = tokio::task::spawn_blocking(move || messages.reset_all()).await;
        self.signals.reset();
    }

    /// A member opened the channel with this node.
    pub fn accept_channel(
        &self,
        open: crate::cluster::transport::ChannelOpen,
        link: crate::cluster::transport::ChannelLink,
    ) {
        self.channels.accept(&open.from, link);
    }

    /// `handle` as a boxed future: a batch serves its items with it, and the cycle `handle` → `handle_batch` → `handle`
    /// needs the indirection.
    fn handle_boxed<'a>(
        &'a self,
        caller: &'a str,
        request: Request,
    ) -> crate::cluster::transport::BoxFuture<'a, Result<Response, TabaError>> {
        Box::pin(self.handle(caller, request))
    }

    /// Serves the items of a batch one after the other, each as the call it would have been on its own, and answers
    /// with one result per item, in order. An item that failed (or could not be read) is an error of that item only.
    async fn handle_batch(
        &self,
        caller: &str,
        entries: Vec<crate::cluster::protocol::wire::Entry>,
    ) -> Result<Response, TabaError> {
        let max_items = self.service.rules().batch_max_items;
        if entries.len() > max_items {
            return Err(TabaError::new(
                ErrorCode::MessageTooLarge,
                format!("The batch has more than {max_items} items (`cluster.batch.max-items`)."),
            ));
        }
        // The registers and the commits of the message operations go together (D196): one blocking call for each group
        // instead of one per item. An item with a trace context keeps its own call, to continue the trace.
        let mut commits: Vec<(usize, String)> = Vec::new();
        let mut registers: Vec<(usize, Result<replica::RegisterItem, TabaError>)> = Vec::new();
        let mut early: Vec<(usize, Result<Response, TabaError>)> = Vec::new();
        let mut rest: Vec<(usize, crate::cluster::protocol::wire::Entry)> = Vec::new();
        // The deliveries the owner already made (D199), applied together without a register.
        let mut deliveries: Vec<(usize, Delivery)> = Vec::new();
        let total = entries.len();
        for (index, entry) in entries.into_iter().enumerate() {
            let item = match entry {
                Ok(item) if item.traceparent.is_none() => item,
                other => {
                    rest.push((index, other));
                    continue;
                }
            };
            let replicated = is_replicated(&item.request);
            let commit = commit_of(&item.request);
            if !replicated && commit.is_none() && !register_of(&item.request) {
                rest.push((index, Ok(item)));
                continue;
            }
            // What `handle` does first with each call: a node that is syncing records it instead.
            match self.syncer.intercept(&item.request) {
                Ok(Some(reply)) => early.push((index, Ok(reply))),
                Err(error) => early.push((index, Err(error))),
                Ok(None) if replicated => match delivery_of(item.request) {
                    Ok(delivery) => deliveries.push((index, delivery)),
                    Err(error) => early.push((index, Err(error))),
                },
                Ok(None) => match commit {
                    Some(operation_id) => commits.push((index, operation_id)),
                    None => registers.push((index, self.replica.register_item(item.request))),
                },
            }
        }
        let committed = async {
            if commits.is_empty() {
                return Vec::new();
            }
            let ids: Vec<String> = commits.iter().map(|(_, id)| id.clone()).collect();
            self.replica.commit_many(&ids).await
        };
        let (register_at, register_items): (Vec<usize>, Vec<_>) = registers.into_iter().unzip();
        let registered = async {
            if register_items.is_empty() {
                return Vec::new();
            }
            self.replica.register_many(register_items).await
        };
        // At once, like the calls would have been on their own: an item that waits for other nodes (a FIFO publication, a
        // `Take`) does not hold back the rest of its batch.
        let (rest_at, rest): (Vec<usize>, Vec<_>) = rest.into_iter().unzip();
        let served = rest.into_iter().map(|entry| async move {
            match entry {
                Ok(item) => {
                    // The operation continues the trace of the call that asked for it, if it came with one.
                    let span = item.traceparent.as_ref().and_then(|traceparent| {
                        crate::telemetry::trace::inbound_span(
                            &format!("POST /cluster/batch {}", item.request.name()),
                            &[("traceparent".to_owned(), traceparent.clone())],
                        )
                    });
                    let served = self.handle_boxed(caller, item.request);
                    let served = match span {
                        Some(span) => tracing::Instrument::instrument(served, span).await,
                        None => served.await,
                    };
                    match served {
                        Ok(
                            response @ (Response::Ack(_)
                            | Response::Taken(_)
                            | Response::FifoPublished(_)),
                        ) => Ok(response),
                        Ok(_) => Err(TabaError::internal()),
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        });
        let (delivered_at, delivery_items): (Vec<usize>, Vec<_>) = deliveries.into_iter().unzip();
        let delivered = async {
            if delivery_items.is_empty() {
                return Vec::new();
            }
            self.replica.apply_deliveries(delivery_items).await
        };
        let (committed, registered, delivered, served) = futures_util::future::join4(
            committed,
            registered,
            delivered,
            futures_util::future::join_all(served),
        )
        .await;
        for (index, result) in delivered_at.into_iter().zip(delivered) {
            early.push((index, result.map(Response::Ack)));
        }
        // Each result goes back to the position of its item.
        let mut placed: Vec<Option<Result<Response, TabaError>>> =
            (0..total).map(|_| None).collect();
        for ((index, _), result) in commits.into_iter().zip(committed) {
            placed[index] = Some(result.map(Response::Ack));
        }
        for (index, result) in register_at.into_iter().zip(registered) {
            placed[index] = Some(result.map(Response::Ack));
        }
        for (index, result) in rest_at.into_iter().zip(served) {
            placed[index] = Some(result);
        }
        for (index, result) in early {
            placed[index] = Some(result);
        }
        let results = placed
            .into_iter()
            .map(|slot| slot.unwrap_or_else(|| Err(TabaError::internal())))
            .collect();
        Ok(Response::Batch(results))
    }

    /// Serves a call from another member (the member check was already done).
    pub async fn handle(&self, caller: &str, request: Request) -> Result<Response, TabaError> {
        // A node that is syncing stores the events in the database instead of processing them (doc 05, 7.3).
        if let Some(reply) = self.syncer.intercept(&request)? {
            return Ok(reply);
        }
        match request {
            Request::Batch(entries) => self.handle_batch(caller, entries).await,
            Request::Write { topic, id, step } => {
                crate::cluster::protocol::validate_message_path(&topic, &id)?;
                step.validate_reference()?;
                self.replica
                    .write(&topic, &id, step)
                    .await
                    .map(Response::Ack)
            }
            Request::Visibility { topic, id, step } => {
                crate::cluster::protocol::validate_message_path(&topic, &id)?;
                step.validate_reference()?;
                self.replica
                    .visibility(&topic, &id, step)
                    .await
                    .map(Response::Ack)
            }
            Request::Ack { topic, id, step } => {
                crate::cluster::protocol::validate_message_path(&topic, &id)?;
                step.validate_reference()?;
                self.replica.ack(&topic, &id, step).await.map(Response::Ack)
            }
            Request::DefinitionPropose(proposal) => self.definitions.handle_propose(proposal).await,
            Request::DefinitionApply(change) => self.definitions.handle_apply(change).await,
            Request::ListTopics(query) => Ok(self.definitions.list_topics(&query)),
            Request::ListTokens(query) => Ok(self.definitions.list_tokens(&query)),
            Request::ListTombstones(query) => Ok(self.definitions.list_tombstones(&query)),
            Request::Idle { topic_id } => {
                let (idle_seconds, since_start) = self.messages.messages().idle_of(&topic_id)?;
                Ok(Response::Idle(crate::cluster::protocol::IdleResponse {
                    topic_id,
                    idle_seconds,
                    since_start,
                }))
            }
            Request::Take { topic, request } => {
                // The notified node came to fetch: whoever is responsible for the topic's notices can stop waiting.
                self.signals.took(&topic, caller);
                if self.service.node_state() != NodeState::Active {
                    return Err(TabaError::new(
                        ErrorCode::ClusterNodeSyncing,
                        "The node is still syncing and does not deliver messages.",
                    )
                    .with_retry_after(5));
                }
                self.messages
                    .take_for_peer(&topic, request)
                    .await
                    .map(Response::Taken)
            }
            request @ (Request::BlockIds { .. }
            | Request::BlockExcluded { .. }
            | Request::BlockMessages { .. }
            | Request::BlockMessage { .. }) => self.source.handle(request).await,
            Request::Vote(vote) => self.voting.cast(vote).await,
            Request::FifoPublish { topic, record } => self
                .messages
                .publish_fifo_for_peer(&topic, record)
                .await
                .map(Response::FifoPublished),
            Request::Prune { topic, prune_id } => {
                crate::cluster::protocol::require_guid("pruneId", &prune_id)?;
                let removed = self.messages.messages().prune(&topic, &prune_id)?;
                // A node that synchronizes applies it again at the end, to what the blocks and events bring
                // back from before it (PRB-058).
                self.syncer.note_prune(&topic, &prune_id);
                Ok(Response::Json(serde_json::json!({ "removed": removed })))
            }
            Request::MessageLoss(query) => self.recovery.serve_losses(&query),
            Request::LossRegister(record) => self.recovery.register_loss(record),
            Request::LossRemove { topic, id } => self.recovery.remove_loss(&topic, &id),
            Request::Recover {
                records,
                replicate,
                durable,
            } => self.recovery.accept(records, replicate, durable).await,
            Request::Restore {
                topic,
                topic_id,
                records,
            } => self.recovery.accept_restore(topic, topic_id, records).await,
            Request::Dead { topic, ids } => self.recovery.serve_dead(topic, ids).await,
            Request::RestoreState => self.recovery.serve_state(),
            Request::RestoreDecided => self.recovery.serve_decided().await,
            Request::RestoreForce => self.recovery.serve_force().await,
            Request::StreamCall(body) => {
                self.service.require_member(caller)?;
                super::streams::serve_call(self.streams()?, body).await
            }
            Request::StreamFetch(fetch) => {
                self.service.require_member(caller)?;
                Ok(Response::StreamFetched(
                    self.streams()?.serve_fetch_request(fetch).await,
                ))
            }
            _ => Err(TabaError::route_not_found()),
        }
    }
}

/// A delivery the owner already made (D199): `(operationId, topic, id, deadline, deliveryCount, receiptToken)`.
type Delivery = (String, String, String, u64, u32, String);

/// Whether the item is a delivery the owner already made (D199).
fn is_replicated(request: &Request) -> bool {
    matches!(
        request,
        Request::Visibility {
            step: Step::Register(register),
            ..
        } if register.kind == super::protocol::VisibilityKind::Replicated
    )
}

/// The delivery of an item [`is_replicated`], with the checks `handle` makes before serving it.
fn delivery_of(request: Request) -> Result<Delivery, TabaError> {
    let Request::Visibility {
        topic,
        id,
        step: Step::Register(register),
    } = request
    else {
        return Err(TabaError::internal());
    };
    super::protocol::validate_message_path(&topic, &id)?;
    let count = replica::delivery_count_of(&register)?;
    Ok((
        register.operation_id,
        topic,
        id,
        register.invisible_until_ms,
        count,
        register.receipt_token,
    ))
}

/// Whether the item is the `register` of a publication, a delivery, a change of deadline or an ack that passes the
/// checks `handle` makes before serving it. A move to the dead-letter keeps its own call.
fn register_of(request: &Request) -> bool {
    use super::protocol::WriteKind;
    let (topic, id) = match request {
        Request::Write {
            topic,
            id,
            step: Step::Register(register),
        } if matches!(register.kind, WriteKind::Publish | WriteKind::Transaction) => (topic, id),
        Request::Visibility {
            topic,
            id,
            step: Step::Register(_),
        }
        | Request::Ack {
            topic,
            id,
            step: Step::Register(_),
        } => (topic, id),
        _ => return false,
    };
    super::protocol::validate_message_path(topic, id).is_ok()
}

/// The `operationId` of a commit of a message operation (a publication, a delivery or an ack) that passes the checks
/// `handle` makes before serving it; `None` for any other item, which then goes through `handle`.
fn commit_of(request: &Request) -> Option<String> {
    let (topic, id, operation) = match request {
        Request::Write {
            topic,
            id,
            step: Step::Commit(op),
        } => (topic, id, op),
        Request::Visibility {
            topic,
            id,
            step: Step::Commit(op),
        } => (topic, id, op),
        Request::Ack {
            topic,
            id,
            step: Step::Commit(op),
        } => (topic, id, op),
        _ => return None,
    };
    super::protocol::validate_message_path(topic, id).ok()?;
    operation.validate().ok()?;
    Some(operation.operation_id.clone())
}
