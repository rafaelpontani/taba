//! The messages API of a node **in the cluster** (doc 06a, "Messages"; doc 13): what the client
//! calls (`POST`, `GET`, ack and `PUT visibility`), now with the write, invisibility and ack
//! decided by quorum on the responsible nodes and delivery completed with `take` on other nodes.
//!
//! The node that receives the call is the coordinator, whichever it is. `GET` delivers what the
//! node itself owns and, if short, asks the owner of other messages (`take`); with nothing,
//! it waits as a listener (long polling).

mod transaction;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::value::RawValue;
use tokio::task::JoinSet;

use super::coordinator::{self, Plan};
use super::replica::{Replica, check_publish};
use super::signals::Signals;
use crate::cluster::members::Member;
use crate::cluster::protocol::{
    AckRegisterRequest, FIFO_PLACEHOLDER_ID, FifoPublished, MessageRecord, MessageRegisterRequest,
    OperationRef, Request, Response, Step, TakeRequest, TakeResponse, VisibilityKind,
    VisibilityRegisterRequest, WriteKind,
};
use crate::cluster::service::ClusterService;
use crate::cluster::state::{DrainState, NodeState};
use crate::cluster::transport::CallError;
use crate::core::content::{Body, ContentType, DEFAULT_CONTENT_TYPE};
use crate::core::error::{ErrorCode, TabaError};
use crate::core::ring::message_position;
use crate::engine::messages::{
    Candidate, ConsumeQuery, Delivered, DistributorDelivery, Draft, Messages, PublishRequest,
    Published, VisibilityUpdated,
};
use crate::engine::topics::{TopicView, Topics};
use crate::storage::messages::MessageMeta;
use crate::telemetry::metrics::{DELIVERY_TAKE, FIFO_FORWARD};

/// One lock per FIFO (topic, group).
type GroupLocks = Mutex<HashMap<(String, String), Arc<tokio::sync::Mutex<()>>>>;

/// An item of a batch of publications: refused (the outer error), or drafted (the inner one is the error of a
/// distributor's copy).
type Drafted = Result<Result<(MessageMeta, bytes::Bytes), TabaError>, TabaError>;

pub struct ClusterMessages {
    service: Arc<ClusterService>,
    messages: Arc<Messages>,
    topics: Arc<Topics>,
    signals: Arc<Signals>,
    /// The replica of this node: the node alone takes each message through it (D191).
    replica: Arc<Replica>,
    /// One publication at a time in each FIFO group of this node (the primary): it is what orders the group and
    /// serializes deduplication (doc 17, sections 16.4 and 16.7).
    group_locks: GroupLocks,
}

fn primary_unavailable() -> TabaError {
    TabaError::new(
        ErrorCode::FifoPrimaryUnavailable,
        "The group's primary is not available to coordinate the publication.",
    )
    .with_retry_after(5)
}

/// In a cluster the messages of a queue are spread over the owners: a take tries this node's first and then asks the
/// others.
impl crate::engine::stream::Source for ClusterMessages {
    fn notify(&self, topic: &str) -> Arc<tokio::sync::Notify> {
        self.messages.listener_notify(topic)
    }

    fn take(
        self: Arc<Self>,
        topic: String,
        max: usize,
        visibility_secs: u64,
    ) -> futures_util::future::BoxFuture<'static, Result<crate::engine::stream::Taken, TabaError>>
    {
        Box::pin(async move {
            let view = self.topics.get(&topic)?;
            let (mut delivered, failures) = self.take_local(&view, max, visibility_secs).await?;
            if delivered.len() < max {
                let more = self
                    .take_remote(&topic, max - delivered.len(), visibility_secs)
                    .await;
                delivered.extend(more);
            }
            let (next_visible_ms, more_ready) = self.messages.wait_hints(&topic);
            Ok(crate::engine::stream::Taken {
                delivered,
                failures,
                next_visible_ms,
                more_ready,
            })
        })
    }

    fn listen(&self, topic: &str) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new((
            self.signals.listener(topic),
            self.messages.waiting_consumer(topic),
        )))
    }

    fn draining(&self) -> bool {
        self.messages.is_draining()
    }

    fn now_millis(&self) -> u64 {
        self.messages.now_millis()
    }

    fn begin_wait(&self) -> Box<dyn crate::engine::stream::Waiting + '_> {
        Box::new(self.messages.begin_long_poll())
    }
}

fn delivery_unavailable() -> TabaError {
    TabaError::new(
        ErrorCode::DeliveryUnavailable,
        "Could not deliver: the quorum did not close for the chosen messages.",
    )
    .with_retry_after(5)
}

impl ClusterMessages {
    pub fn new(
        service: Arc<ClusterService>,
        messages: Arc<Messages>,
        topics: Arc<Topics>,
        signals: Arc<Signals>,
        replica: Arc<Replica>,
    ) -> Arc<Self> {
        Arc::new(Self {
            service,
            messages,
            topics,
            signals,
            replica,
            group_locks: Mutex::new(HashMap::new()),
        })
    }

    pub fn messages(&self) -> &Arc<Messages> {
        &self.messages
    }

    pub fn signals(&self) -> &Arc<Signals> {
        &self.signals
    }

    /// Where the operation goes: the ring position and how many of the first responsible nodes the quorum
    /// must include (1 on the plain queue; on FIFO, the primary and the secondary).
    fn operation_plan(
        &self,
        topic: &str,
        route: (u64, usize),
        make: impl FnOnce(&str) -> Request,
        commit: impl Fn(&str, OperationRef) -> Request,
        rollback: impl Fn(&str, OperationRef) -> Request,
        operation_id: &str,
    ) -> Result<Plan, TabaError> {
        let owners = self.service.owners_of(route.0)?;
        let op = || OperationRef {
            operation_id: operation_id.to_owned(),
        };
        Ok(Plan {
            owners,
            quorum: self.service.rules().quorum as usize,
            required: route.1,
            register: make(operation_id),
            commit: commit(topic, op()),
            rollback: rollback(topic, op()),
        })
    }

    /// The position and mandatory roles of an ack or an invisibility change. On FIFO
    /// the position is the group's, which the receipt carries (`{position}-{guid}`); a malformed receipt is
    /// `409 message.stale-receipt`.
    fn route_of(
        &self,
        view: &TopicView,
        id: &str,
        receipt_token: &str,
    ) -> Result<(u64, usize), TabaError> {
        if !view.definition.queue().is_some_and(|q| q.fifo) {
            return Ok((message_position(id), 1));
        }
        crate::engine::messages::position_in_receipt(receipt_token)
            .map(|position| (position, 2))
            .ok_or_else(|| {
                TabaError::new(
                    ErrorCode::MessageStaleReceipt,
                    "The receiptToken is not that of this message's last delivery.",
                )
            })
    }

    // ---- Publishing ----

    /// `POST /topics/{topic}/messages`.
    pub async fn publish(
        self: &Arc<Self>,
        topic: &str,
        request: PublishRequest,
    ) -> Result<Published, TabaError> {
        let view = self.topics.get(topic)?;
        if view.definition.prefixes().is_some() {
            self.messages.validate_publish(&request)?;
            if request.body.len() as u64 > self.messages.distributor_limit() {
                return Err(TabaError::new(
                    ErrorCode::MessageTooLarge,
                    format!(
                        "The body exceeds the topic's limit of {} bytes.",
                        self.messages.distributor_limit()
                    ),
                ));
            }
            return self.publish_distributor(&view.definition, request).await;
        }
        let started = std::time::Instant::now();
        let (id, duplicate) = self.publish_queue(&view, &request).await?;
        self.messages
            .record_publish_latency(&view.definition.name, started.elapsed().as_secs_f64());
        Ok(Published::Queue { id, duplicate })
    }

    /// A message on a queue: register on all the responsible nodes and commit by quorum.
    async fn publish_queue(
        self: &Arc<Self>,
        view: &TopicView,
        request: &PublishRequest,
    ) -> Result<(String, Option<bool>), TabaError> {
        if view.definition.queue().is_some_and(|q| q.fifo) {
            return self
                .publish_fifo(view, request)
                .await
                .map(|(id, duplicate)| (id, Some(duplicate)));
        }
        let (meta, body) = self.messages.draft_publish(view, request)?;
        let topic = view.definition.name.clone();
        let id = meta.id.clone();
        if self.alone(message_position(&id)) {
            let result = self.publish_alone(&topic, meta, body).await;
            coordinator::count(&self.service, result.is_ok());
            return result.map(|()| (id, None));
        }
        let plan = self.publish_plan(&topic, &meta, body)?;
        coordinator::run(&self.service, plan).await?;
        Ok((id, None))
    }

    /// The two phases of a publication on a plain queue: the register carries the message to every responsible node.
    fn publish_plan(
        &self,
        topic: &str,
        meta: &MessageMeta,
        body: bytes::Bytes,
    ) -> Result<Plan, TabaError> {
        let id = meta.id.clone();
        let record = MessageRecord {
            id: id.clone(),
            topic: topic.to_owned(),
            body,
            content_type: meta.content_type.clone(),
            group_id: meta.group_id.clone(),
            deduplication_id: None,
            delivery_count: 0,
            // A delayed message (`delaySeconds`) is born invisible: every responsible node stores the same instant.
            invisible_until_ms: (meta.invisible_until_ms > 0).then_some(meta.invisible_until_ms),
            receipt_token: None,
            dead_lettered_ms: None,
            dead_letter_reason: None,
            delete_at_ms: None,
        };
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        self.operation_plan(
            topic,
            (message_position(&id), 1),
            |op| Request::Write {
                topic: topic.to_owned(),
                id: id.clone(),
                step: Step::Register(MessageRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind: WriteKind::Publish,
                    message: record,
                    source_topic: None,
                }),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.clone(),
                step: Step::Commit(op),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.clone(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )
    }

    // ---- The node alone (factor 1) ----

    /// The node is the only responsible node of the position and the quorum is one (factor 1, D191): the two
    /// phases would only talk to this node, so the operation goes straight to the engine, with the same check
    /// and the same application the replica does on the register and on the commit.
    fn alone(&self, position: u64) -> bool {
        self.service.rules().quorum <= 1
            && self.service.node_state() == NodeState::Active
            && self
                .service
                .owners_of(position)
                .is_ok_and(|owners| owners.len() == 1 && self.service.is_self(&owners[0]))
    }

    /// A batch of publications (`POST /topics/{topic}/messages/batch`) on a queue, or on a distributor with a single
    /// queue by prefix and no explicit targets. When the node is alone for all of them, the batch goes to the engine in one hold of the topic (D191);
    /// otherwise the publications go through the two phases as groups (D198). `None` when that does not apply (FIFO,
    /// more than one queue); the caller then takes each item through its single call. Nothing was stored in that case.
    pub async fn publish_many(
        self: &Arc<Self>,
        topic: &str,
        items: &[Result<PublishRequest, TabaError>],
    ) -> Option<Vec<Result<Published, TabaError>>> {
        let view = self.topics.get(topic).ok()?;
        let (target, distributor) = match view.definition.prefixes() {
            Some(prefixes) => {
                // The explicit targets depend on the routing of each publication: each goes through its single call.
                if view.definition.targets().is_some_and(|t| !t.is_empty())
                    || self.messages.distributor_max_targets() == Some(0)
                {
                    return None;
                }
                let targets = self.topics.queues_with_prefix(prefixes);
                let [target] = <[TopicView; 1]>::try_from(targets).ok()?;
                (target, true)
            }
            None => (view, false),
        };
        if target.definition.queue().is_none_or(|q| q.fifo) {
            return None;
        }
        // Each item is checked and drafted as in its single call; the drafts have no effect yet. The outer error
        // refuses the call (as `publish` does); the inner one, on a distributor, is the copy's (as in
        // `publish_distributor`).
        type Draft = Result<(MessageMeta, bytes::Bytes), TabaError>;
        let mut drafts: Vec<Result<Draft, TabaError>> = Vec::with_capacity(items.len());
        let mut alone = true;
        for item in items {
            let draft = item.as_ref().map_err(Clone::clone).and_then(|request| {
                if distributor {
                    self.messages.validate_publish(request)?;
                    if request.body.len() as u64 > self.messages.distributor_limit() {
                        return Err(TabaError::new(
                            ErrorCode::MessageTooLarge,
                            format!(
                                "The body exceeds the topic's limit of {} bytes.",
                                self.messages.distributor_limit()
                            ),
                        ));
                    }
                    return Ok(self.messages.draft_publish(&target, request));
                }
                self.messages.draft_publish(&target, request).map(Ok)
            });
            let mut draft = draft;
            if let Ok(Ok((meta, _))) = &mut draft {
                // The position of a plain queue's message: what `alone` asks and what the engine stores.
                meta.position = message_position(&meta.id);
                alone = alone && self.alone(meta.position);
            }
            drafts.push(draft);
        }
        let name = target.definition.name.clone();
        // The queue's histogram has the latency of the publications made to it (a distributor's copy does not
        // count there, as in the single call).
        let started = (!distributor).then(std::time::Instant::now);
        if !alone {
            let applied = self.publish_replicated(&name, &drafts, started).await;
            return Some(self.published_of(topic, &name, distributor, drafts, applied));
        }
        let ready: Vec<(MessageMeta, bytes::Bytes, Option<std::time::Instant>)> = drafts
            .iter()
            .filter_map(|d| d.as_ref().ok()?.as_ref().ok())
            .map(|(meta, body)| (meta.clone(), body.clone(), started))
            .collect();
        let size: u64 = ready.iter().map(|(_, body, _)| body.len() as u64).sum();
        let applied = if self.messages.publish_is_light(&name, size) {
            self.messages.publish_alone_batch(&name, ready)
        } else {
            let (messages, name) = (self.messages.clone(), name.clone());
            match tokio::task::spawn_blocking(move || messages.publish_alone_batch(&name, ready))
                .await
            {
                Ok(applied) => applied,
                Err(_) => return Some(items.iter().map(|_| Err(TabaError::internal())).collect()),
            }
        };
        let committed = applied.iter().filter(|r| r.is_ok()).count() as u64;
        coordinator::count_many(&self.service, committed, applied.len() as u64 - committed);
        Some(self.published_of(topic, &name, distributor, drafts, applied))
    }

    /// The publications of a batch that has another responsible node: one plan per drafted message, all through the
    /// two phases as groups (D198). One result per drafted message, in order, as the engine's batch returns them.
    async fn publish_replicated(
        &self,
        name: &str,
        drafts: &[Drafted],
        started: Option<std::time::Instant>,
    ) -> Vec<Result<(), TabaError>> {
        let planned: Vec<Result<Plan, TabaError>> = drafts
            .iter()
            .filter_map(|d| d.as_ref().ok()?.as_ref().ok())
            .map(|(meta, body)| self.publish_plan(name, meta, body.clone()))
            .collect();
        let mut plans = Vec::with_capacity(planned.len());
        let mut slots = Vec::with_capacity(planned.len());
        for plan in planned {
            match plan {
                Ok(plan) => {
                    slots.push(None);
                    plans.push(plan);
                }
                Err(error) => slots.push(Some(Err(error))),
            }
        }
        let mut ran = coordinator::run_many(&self.service, plans)
            .await
            .into_iter();
        let applied: Vec<Result<(), TabaError>> = slots
            .into_iter()
            .map(|slot| {
                slot.unwrap_or_else(|| ran.next().unwrap_or_else(|| Err(TabaError::internal())))
            })
            .collect();
        if let Some(started) = started {
            let elapsed = started.elapsed().as_secs_f64();
            for _ in applied.iter().filter(|r| r.is_ok()) {
                self.messages.record_publish_latency(name, elapsed);
            }
        }
        applied
    }

    /// The answer of each item of a batch of publications, from its draft and from what the engine (or the two phases)
    /// did with the drafted messages, in order.
    fn published_of(
        &self,
        topic: &str,
        name: &str,
        distributor: bool,
        drafts: Vec<Drafted>,
        applied: Vec<Result<(), TabaError>>,
    ) -> Vec<Result<Published, TabaError>> {
        let mut applied = applied.into_iter();
        drafts
            .into_iter()
            .map(|draft| {
                let copy = draft?.and_then(|(meta, _)| {
                    applied
                        .next()
                        .unwrap_or_else(|| Err(TabaError::internal()))?;
                    Ok(meta.id)
                });
                if !distributor {
                    return copy.map(|id| Published::Queue {
                        id,
                        duplicate: None,
                    });
                }
                let deliveries = vec![DistributorDelivery {
                    topic: name.to_owned(),
                    result: copy,
                }];
                self.messages.record_distributor(topic, &deliveries);
                Ok(Published::Distributor { deliveries })
            })
            .collect()
    }

    /// A batch of acks (`POST /topics/{topic}/messages/ack`) on a plain queue. When the node is alone for all of them,
    /// one hold of the topic for the whole batch (D191); otherwise the acks go through the two phases as groups (D198).
    /// `None` on a FIFO queue; nothing was applied then.
    pub async fn ack_many(
        self: &Arc<Self>,
        topic: &str,
        items: &[(String, Option<String>)],
    ) -> Option<Vec<Result<(), TabaError>>> {
        let view = self.messages.queue_view(topic).ok()?;
        if view.definition.queue().is_some_and(|q| q.fifo) {
            return None;
        }
        let name = view.definition.name.clone();
        let mut checked = Vec::with_capacity(items.len());
        let mut alone = true;
        for (id, token) in items {
            let receipt = self
                .messages
                .ack_params(token.as_deref())
                .and_then(|receipt| {
                    crate::cluster::protocol::validate_message_path(&name, id)?;
                    Ok(receipt)
                });
            alone = alone && self.alone(message_position(id));
            checked.push(receipt.map(|receipt| (id.clone(), receipt)));
        }
        if !alone {
            let mut plans = Vec::with_capacity(checked.len());
            let mut slots = Vec::with_capacity(checked.len());
            for item in checked {
                match item.and_then(|(id, receipt)| {
                    self.ack_plan(&name, &id, &receipt, (message_position(&id), 1))
                }) {
                    Ok(plan) => {
                        slots.push(None);
                        plans.push(plan);
                    }
                    Err(error) => slots.push(Some(Err(error))),
                }
            }
            let mut ran = coordinator::run_many(&self.service, plans)
                .await
                .into_iter();
            return Some(
                slots
                    .into_iter()
                    .map(|slot| {
                        slot.unwrap_or_else(|| {
                            ran.next().unwrap_or_else(|| Err(TabaError::internal()))
                        })
                    })
                    .collect(),
            );
        }
        // Each message is taken through the replica first, as in the single call; an `id` that repeats in the
        // batch is already taken by the batch itself and goes in order (the second ack finds it gone).
        let (replica, messages) = (self.replica.clone(), self.messages.clone());
        let applied = tokio::task::spawn_blocking(move || {
            let mut taken = std::collections::HashSet::new();
            let held: Vec<_> = checked
                .iter()
                .map(|item| match item {
                    Ok((id, _)) if !taken.insert(id.as_str()) => Ok(None),
                    Ok((id, _)) => replica.hold(&name, id).map(Some),
                    Err(error) => Err(error.clone()),
                })
                .collect();
            let free: Vec<(String, String)> = checked
                .iter()
                .zip(&held)
                .filter_map(|(item, held)| match (item, held) {
                    (Ok(pair), Ok(_)) => Some(pair.clone()),
                    _ => None,
                })
                .collect();
            let mut done = messages.ack_alone_batch(&name, &free).into_iter();
            held.into_iter()
                .map(|held| match held {
                    Ok(_) => done.next().unwrap_or_else(|| Err(TabaError::internal())),
                    Err(error) => Err(error),
                })
                .collect::<Vec<_>>()
        })
        .await
        .ok()?;
        let committed = applied.iter().filter(|r| r.is_ok()).count() as u64;
        coordinator::count_many(&self.service, committed, applied.len() as u64 - committed);
        Some(applied)
    }

    /// With factor 1 and quorum 1, a message this node owns has no other responsible node: what its index
    /// chooses to deliver is always the node alone (D191).
    fn alone_owner(&self) -> bool {
        let rules = self.service.rules();
        rules.replication_factor <= 1
            && rules.quorum <= 1
            && self.service.node_state() == NodeState::Active
    }

    /// The `GET` of the node alone, in one blocking call: chooses the messages, takes each one through the
    /// replica, applies the deliveries in one hold of the topic, puts back those that did not close and counts
    /// the rest. Returns the delivered and how many did not close.
    async fn take_alone(
        &self,
        view: &TopicView,
        max: usize,
        visibility_secs: u64,
        started: std::time::Instant,
    ) -> Result<(Vec<Candidate>, usize), TabaError> {
        let (replica, messages, view) = (self.replica.clone(), self.messages.clone(), view.clone());
        let span = tracing::Span::current();
        let (confirmed, failed) = tokio::task::spawn_blocking(move || {
            span.in_scope(|| -> Result<_, TabaError> {
                let topic = view.definition.name.as_str();
                let candidates = messages.take_candidates(&view, max, visibility_secs)?;
                let held: Vec<_> = candidates
                    .iter()
                    .map(|c| replica.hold(topic, &c.meta.id).ok())
                    .collect();
                let free: Vec<(String, u64, u32, String)> = candidates
                    .iter()
                    .zip(&held)
                    .filter(|(_, held)| held.is_some())
                    .map(|(c, _)| {
                        (
                            c.meta.id.clone(),
                            c.meta.invisible_until_ms,
                            c.meta.delivery_count,
                            c.meta.receipt_token.clone().unwrap_or_default(),
                        )
                    })
                    .collect();
                let mut closed = messages.deliver_alone(topic, &free).into_iter();
                let ok: Vec<bool> = held
                    .iter()
                    .map(|held| held.is_some() && closed.next().unwrap_or(false))
                    .collect();
                drop(held);
                let (mut confirmed, mut failed) = (Vec::new(), 0usize);
                for (candidate, ok) in candidates.into_iter().zip(ok) {
                    if ok {
                        confirmed.push(candidate);
                    } else {
                        failed += 1;
                        messages.abort_take(topic, &candidate);
                    }
                }
                let refs: Vec<&Candidate> = confirmed.iter().collect();
                messages.finish_take(topic, &refs, started);
                Ok((confirmed, failed))
            })
        })
        .await
        .map_err(|_| TabaError::internal())??;
        coordinator::count_many(&self.service, confirmed.len() as u64, failed as u64);
        Ok((confirmed, failed))
    }

    /// Tells the other responsible nodes of each message about the deliveries this node, the owner, already made
    /// (D199): one group per node, in the background, which the node applies at once. A node of an earlier version, which
    /// does not know that kind of item, gets the same delivery as a register and a commit. A node that does not get it
    /// (it is down, the call failed) keeps the delivery before: if it becomes the owner, the message can be delivered
    /// again before the deadline of this delivery, which the at-least-once delivery already allows.
    fn replicate_deliveries(self: &Arc<Self>, topic: &str, delivered: &[Candidate]) {
        if delivered.is_empty() {
            return;
        }
        let coordinator_id = self.service.node_id();
        let mut by_member: HashMap<String, (Member, Vec<Request>)> = HashMap::new();
        for candidate in delivered {
            let Ok(owners) = self.service.owners_of(candidate.meta.position) else {
                continue;
            };
            let register = VisibilityRegisterRequest {
                operation_id: self.service.new_operation_id(),
                coordinator_id: coordinator_id.clone(),
                kind: VisibilityKind::Replicated,
                invisible_until_ms: candidate.meta.invisible_until_ms,
                receipt_token: candidate.meta.receipt_token.clone().unwrap_or_default(),
                delivery_count: Some(candidate.meta.delivery_count),
            };
            for member in owners.into_iter().filter(|m| !self.service.is_self(m)) {
                by_member
                    .entry(member.node_id.clone())
                    .or_insert_with(|| (member, Vec::new()))
                    .1
                    .push(Request::Visibility {
                        topic: topic.to_owned(),
                        id: candidate.meta.id.clone(),
                        step: Step::Register(register.clone()),
                    });
            }
        }
        for (member, requests) in by_member.into_values() {
            let service = self.service.clone();
            tokio::spawn(async move {
                // With the attempts of `write.retry.*`, as the other calls of an operation: a passing failure does not
                // leave the copy behind.
                let results = service
                    .call_member_many_retrying(&member, requests.clone())
                    .await;
                // A node of an earlier version: the delivery as a register and a commit.
                let (mut older, mut failed) = (Vec::new(), 0usize);
                for (request, result) in requests.into_iter().zip(results) {
                    match result {
                        Ok(_) => {}
                        Err(CallError::Remote(error))
                            if error.code == ErrorCode::ValidationFailed =>
                        {
                            older.push(request);
                        }
                        Err(_) => failed += 1,
                    }
                }
                if !older.is_empty() {
                    failed += replicate_as_two_phases(&service, &member, older).await;
                }
                if failed > 0 {
                    tracing::debug!(node_id = %member.node_id, failed, "deliveries not replicated to the node: it keeps the delivery before");
                }
            });
        }
    }

    /// The publication of the node alone: the register's check and the commit's application in one step,
    /// on this thread when it only touches memory.
    async fn publish_alone(
        &self,
        topic: &str,
        meta: MessageMeta,
        body: bytes::Bytes,
    ) -> Result<(), TabaError> {
        let size = body.len() as u64;
        let work = |replica: &Replica, messages: &Messages, topics: &Topics, topic: &str| {
            let _held = replica.hold(topic, &meta.id)?;
            check_publish(messages, topics, topic, &meta.id, &body)?;
            messages.apply_publish(topic, meta, body)
        };
        if self.messages.publish_is_light(topic, size) {
            return work(&self.replica, &self.messages, &self.topics, topic);
        }
        let (replica, messages, topics, topic) = (
            self.replica.clone(),
            self.messages.clone(),
            self.topics.clone(),
            topic.to_owned(),
        );
        tokio::task::spawn_blocking(move || work(&replica, &messages, &topics, &topic))
            .await
            .map_err(|_| TabaError::internal())?
    }

    /// The ack or the change of invisibility of the node alone: the register's check (the `receiptToken`) and
    /// the commit's application.
    async fn settle_alone(
        &self,
        topic: &str,
        id: &str,
        receipt_token: &str,
        change: Option<u64>,
    ) -> Result<(), TabaError> {
        // The same check of the path the replica's route does.
        crate::cluster::protocol::validate_message_path(topic, id)?;
        let work =
            move |replica: &Replica, messages: &Messages, topic: &str, id: &str, token: &str| {
                let _held = replica.hold(topic, id)?;
                messages.settle_alone(topic, id, token, change)
            };
        let result = if self.messages.is_in_memory(topic, id) {
            work(&self.replica, &self.messages, topic, id, receipt_token)
        } else {
            let (replica, messages) = (self.replica.clone(), self.messages.clone());
            let (topic, id, token) = (topic.to_owned(), id.to_owned(), receipt_token.to_owned());
            tokio::task::spawn_blocking(move || work(&replica, &messages, &topic, &id, &token))
                .await
                .map_err(|_| TabaError::internal())?
        };
        coordinator::count(&self.service, result.is_ok());
        result
    }

    // ---- Publishing to the FIFO queue ----

    /// Publishes to a FIFO queue from any node: finds the group's primary and forwards to it,
    /// or coordinates here if it is itself (doc 17, section 16.4). A primary that is no longer the owner
    /// answers `421` and the member table is re-read, up to `fifo.forward.max-attempts`.
    async fn publish_fifo(
        &self,
        view: &TopicView,
        request: &PublishRequest,
    ) -> Result<(String, bool), TabaError> {
        let (_, group) = self.messages.check_fifo_request(view, request)?;
        let topic = view.definition.name.clone();
        let position = self
            .messages
            .position_for(&topic, FIFO_PLACEHOLDER_ID, Some(&group));
        let record = MessageRecord {
            id: FIFO_PLACEHOLDER_ID.to_owned(),
            topic: topic.clone(),
            body: request.body.clone(),
            content_type: request
                .content_type
                .clone()
                .unwrap_or_else(|| DEFAULT_CONTENT_TYPE.to_owned()),
            group_id: Some(group),
            deduplication_id: request.deduplication_id.clone(),
            delivery_count: 0,
            invisible_until_ms: None,
            receipt_token: None,
            dead_lettered_ms: None,
            dead_letter_reason: None,
            delete_at_ms: None,
        };
        let count = |outcome: &str| {
            self.service
                .telemetry()
                .registry
                .add(&FIFO_FORWARD, &[("taba.outcome", outcome)], 1.0);
        };
        for attempt in 1..=self.service.rules().fifo_forward_max_attempts {
            let owners = self.service.owners_of(position)?;
            let Some(primary) = owners.into_iter().next() else {
                return Err(primary_unavailable());
            };
            let outcome = if self.service.is_self(&primary) {
                self.coordinate_fifo(view, request).await
            } else {
                match self
                    .service
                    .call_member(
                        &primary,
                        Request::FifoPublish {
                            topic: topic.clone(),
                            record: record.clone(),
                        },
                    )
                    .await
                {
                    Ok(Response::FifoPublished(FifoPublished { id, duplicate })) => {
                        count("ok");
                        return Ok((id, duplicate));
                    }
                    Ok(_) => return Err(primary_unavailable()),
                    Err(CallError::Remote(error)) => Err(error),
                    Err(_) => {
                        count("error");
                        return Err(primary_unavailable());
                    }
                }
            };
            match outcome {
                Ok(done) => return Ok(done),
                Err(error) if error.code == ErrorCode::FifoMisdirected => {
                    count("misdirected");
                    if attempt < self.service.rules().fifo_forward_max_attempts {
                        tokio::time::sleep(self.service.rules().retry_backoff).await;
                    }
                }
                Err(error)
                    if matches!(
                        error.code,
                        ErrorCode::ClusterNodeSyncing | ErrorCode::ClusterNodeDraining
                    ) =>
                {
                    count("error");
                    return Err(primary_unavailable());
                }
                Err(error) => {
                    if error.status() >= 500 {
                        count("error");
                    }
                    return Err(error);
                }
            }
        }
        Err(primary_unavailable())
    }

    /// `POST /cluster/topics/{topic}/fifo/publish`: this node, the group's primary, coordinates.
    pub async fn publish_fifo_for_peer(
        self: &Arc<Self>,
        topic: &str,
        record: MessageRecord,
    ) -> Result<FifoPublished, TabaError> {
        let view = self.messages.queue_view(topic)?;
        let request = PublishRequest {
            body: record.body,
            content_type: Some(record.content_type),
            group_id: record.group_id,
            deduplication_id: record.deduplication_id,
            delay_secs: None,
            routing: Default::default(),
        };
        self.coordinate_fifo(&view, &request)
            .await
            .map(|(id, duplicate)| FifoPublished { id, duplicate })
    }

    fn group_lock(&self, topic: &str, group: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self.group_locks.lock().unwrap_or_else(|e| e.into_inner());
        // Idle groups leave the map: only whoever someone still holds remains.
        locks.retain(|_, lock| Arc::strong_count(lock) > 1);
        locks
            .entry((topic.to_owned(), group.to_owned()))
            .or_default()
            .clone()
    }

    /// What only the group's primary does: check that it is the owner (`421` if not), that it is ready,
    /// and then deduplicate, generate the `id` and do the register + commit with the primary and the secondary in the
    /// quorum. One publication at a time in the group.
    async fn coordinate_fifo(
        &self,
        view: &TopicView,
        request: &PublishRequest,
    ) -> Result<(String, bool), TabaError> {
        let (_, group) = self.messages.check_fifo_request(view, request)?;
        let topic = view.definition.name.clone();
        let position = self
            .messages
            .position_for(&topic, FIFO_PLACEHOLDER_ID, Some(&group));
        let owners = self.service.owners_of(position)?;
        if !owners.first().is_some_and(|m| self.service.is_self(m)) {
            return Err(TabaError::new(
                ErrorCode::FifoMisdirected,
                "This node is not the group's primary.",
            ));
        }
        if self.service.node_state() != NodeState::Active {
            return Err(TabaError::new(
                ErrorCode::ClusterNodeSyncing,
                "The group's primary is still syncing.",
            )
            .with_retry_after(5));
        }
        if self.service.drain_state() != DrainState::Active {
            return Err(TabaError::new(
                ErrorCode::ClusterNodeDraining,
                "The group's primary is in drain.",
            )
            .with_retry_after(5));
        }
        let lock = self.group_lock(&topic, &group);
        let _turn = lock.lock().await;
        let (meta, body) = match self.messages.draft_fifo_publish(view, request)? {
            Draft::Duplicate { id } => return Ok((id, true)),
            Draft::New { meta, body } => (meta, body),
        };
        let id = meta.id.clone();
        let record = MessageRecord {
            id: id.clone(),
            topic: topic.clone(),
            body,
            content_type: meta.content_type.clone(),
            group_id: meta.group_id.clone(),
            deduplication_id: meta.deduplication_id.clone(),
            delivery_count: 0,
            invisible_until_ms: None,
            receipt_token: None,
            dead_lettered_ms: None,
            dead_letter_reason: None,
            delete_at_ms: None,
        };
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        let plan = self.operation_plan(
            &topic,
            (meta.position, 2),
            |op| Request::Write {
                topic: topic.clone(),
                id: id.clone(),
                step: Step::Register(MessageRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind: WriteKind::Publish,
                    message: record.clone(),
                    source_topic: None,
                }),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.clone(),
                step: Step::Commit(op),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.clone(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )?;
        coordinator::run(&self.service, plan).await?;
        Ok((id, false))
    }

    /// An independent copy in each queue that matches a prefix (doc 15, section 14.2).
    async fn publish_distributor(
        self: &Arc<Self>,
        definition: &crate::core::topic::TopicDefinition,
        request: PublishRequest,
    ) -> Result<Published, TabaError> {
        let name = definition.name.as_str();
        let targets = self
            .topics
            .distribution_queues(definition, &request.routing);
        if let Some(max) = self.messages.distributor_max_targets()
            && targets.len() as u64 > max
        {
            return Err(TabaError::new(
                ErrorCode::DistributorTooManyTargets,
                format!("The publication matches more than {max} queues."),
            ));
        }
        // A single queue goes on this task: a task per message would cost more than the publication.
        if let [view] = targets.as_slice() {
            let result = self.publish_queue(view, &request).await.map(|(id, _)| id);
            let deliveries = vec![DistributorDelivery {
                topic: view.definition.name.clone(),
                result,
            }];
            self.messages.record_distributor(name, &deliveries);
            return Ok(Published::Distributor { deliveries });
        }
        let mut set = JoinSet::new();
        for (position, view) in targets.into_iter().enumerate() {
            let (me, request) = (self.clone(), request.clone());
            set.spawn(async move {
                let result = me.publish_queue(&view, &request).await.map(|(id, _)| id);
                (position, view.definition.name.clone(), result)
            });
        }
        let mut done = Vec::new();
        while let Some(joined) = set.join_next().await {
            if let Ok(item) = joined {
                done.push(item);
            }
        }
        done.sort_by_key(|(position, _, _)| *position);
        let deliveries: Vec<DistributorDelivery> = done
            .into_iter()
            .map(|(_, topic, result)| DistributorDelivery { topic, result })
            .collect();
        self.messages.record_distributor(name, &deliveries);
        Ok(Published::Distributor { deliveries })
    }

    // ---- Ack and invisibility ----

    /// `DELETE /topics/{topic}/messages/{id}?receiptToken=...`.
    pub async fn ack(
        self: &Arc<Self>,
        topic: &str,
        id: &str,
        receipt_token: Option<&str>,
    ) -> Result<(), TabaError> {
        let view = self.messages.queue_view(topic)?;
        let receipt = self.messages.ack_params(receipt_token)?;
        let topic = view.definition.name.clone();
        let route = self.route_of(&view, id, &receipt)?;
        if route.1 == 1 && self.alone(route.0) {
            return self.settle_alone(&topic, id, &receipt, None).await;
        }
        let plan = self.ack_plan(&topic, id, &receipt, route)?;
        coordinator::run(&self.service, plan).await
    }

    /// The two phases of an ack: the register checks the `receiptToken` on every responsible node.
    fn ack_plan(
        &self,
        topic: &str,
        id: &str,
        receipt: &str,
        route: (u64, usize),
    ) -> Result<Plan, TabaError> {
        let delete_at_ms = (route.1 > 1).then(|| self.messages.fifo_delete_at(id));
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        self.operation_plan(
            topic,
            route,
            |op| Request::Ack {
                topic: topic.to_owned(),
                id: id.to_owned(),
                step: Step::Register(AckRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    receipt_token: receipt.to_owned(),
                    delete_at_ms,
                    discard: false,
                }),
            },
            |t, op| Request::Ack {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Commit(op),
            },
            |t, op| Request::Ack {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )
    }

    /// The release of the restoration discards a FIFO duplicate this node, the group's primary, accepted while the
    /// queue was held (doc 07, section 10.9): an ack on the owners with no receipt.
    pub async fn discard(self: &Arc<Self>, topic: &str, id: &str) -> Result<(), TabaError> {
        let view = self.messages.queue_view(topic)?;
        let Some(info) = self.messages.message_info(topic, id)? else {
            return Ok(());
        };
        let topic = view.definition.name.clone();
        let route = (info.meta.position, 2);
        let delete_at_ms = Some(self.messages.fifo_delete_at(id));
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        let plan = self.operation_plan(
            &topic,
            route,
            |op| Request::Ack {
                topic: topic.clone(),
                id: id.to_owned(),
                step: Step::Register(AckRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    receipt_token: String::new(),
                    delete_at_ms,
                    discard: true,
                }),
            },
            |t, op| Request::Ack {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Commit(op),
            },
            |t, op| Request::Ack {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )?;
        coordinator::run(&self.service, plan).await
    }

    /// `PUT /topics/{topic}/messages/{id}/visibility`.
    pub async fn set_visibility(
        self: &Arc<Self>,
        topic: &str,
        id: &str,
        receipt_token: Option<&str>,
        visibility_timeout: Option<i64>,
    ) -> Result<VisibilityUpdated, TabaError> {
        let view = self.messages.queue_view(topic)?;
        let (receipt, secs) = self
            .messages
            .visibility_params(receipt_token, visibility_timeout)?;
        let until_ms = self.messages.now_millis() + secs * 1000;
        let route = self.route_of(&view, id, &receipt)?;
        if route.1 == 1 && self.alone(route.0) {
            self.settle_alone(&view.definition.name, id, &receipt, Some(until_ms))
                .await?;
            return Ok(VisibilityUpdated {
                id: id.to_owned(),
                invisible_until_ms: until_ms,
            });
        }
        self.replicate_visibility(
            view.definition.name.as_str(),
            id,
            route,
            VisibilityKind::Change,
            until_ms,
            &receipt,
            None,
        )
        .await?;
        Ok(VisibilityUpdated {
            id: id.to_owned(),
            invisible_until_ms: until_ms,
        })
    }

    /// Register + commit of a message's invisibility (delivery or change).
    #[allow(clippy::too_many_arguments)]
    async fn replicate_visibility(
        self: &Arc<Self>,
        topic: &str,
        id: &str,
        route: (u64, usize),
        kind: VisibilityKind,
        until_ms: u64,
        receipt_token: &str,
        delivery_count: Option<u32>,
    ) -> Result<(), TabaError> {
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        let plan = self.operation_plan(
            topic,
            route,
            |op| Request::Visibility {
                topic: topic.to_owned(),
                id: id.to_owned(),
                step: Step::Register(VisibilityRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind,
                    invisible_until_ms: until_ms,
                    receipt_token: receipt_token.to_owned(),
                    delivery_count,
                }),
            },
            |t, op| Request::Visibility {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Commit(op),
            },
            |t, op| Request::Visibility {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )?;
        coordinator::run(&self.service, plan).await
    }

    // ---- Dead-letter ----

    /// The move of a message to the dead-letter, coordinated by the owner: a single operation that
    /// creates the message in the dead-letter and removes it from the source queue (doc 13, section 12.10).
    pub async fn move_to_dead_letter(
        self: &Arc<Self>,
        source: &str,
        id: &str,
    ) -> Result<(), TabaError> {
        self.move_to_dead_letter_because(source, id, crate::engine::messages::MAX_DELIVERIES_REASON)
            .await
    }

    /// `POST /topics/{topic}/messages/dead-letter`: the consumer that holds the delivery sends the message to the
    /// dead-letter now (the `reject` without requeue of AMQP, doc 16). The move needs a node that has the message: on
    /// one of its responsible nodes it is done here, otherwise the answer names the owner, to whom the caller forwards
    /// the call. Not on a FIFO queue nor on a dead-letter.
    pub async fn dead_letter_now(
        self: &Arc<Self>,
        topic: &str,
        id: &str,
        receipt_token: Option<&str>,
        reason: &str,
    ) -> Result<DeadLetterNow, TabaError> {
        let view = self.messages.queue_view(topic)?;
        if view.dead_letter_of.is_some() || view.definition.queue().is_some_and(|q| q.fifo) {
            return Err(TabaError::new(
                ErrorCode::ValidationNotApplicable,
                "The dead-letter route does not apply to a FIFO queue nor to a dead-letter.",
            ));
        }
        let receipt = self.messages.ack_params(receipt_token)?;
        crate::cluster::protocol::validate_message_path(topic, id)?;
        let name = view.definition.name.clone();
        let messages = self.messages.clone();
        let (topic_owned, id_owned) = (name.clone(), id.to_owned());
        let held =
            tokio::task::spawn_blocking(move || messages.read_message(&topic_owned, &id_owned))
                .await
                .map_err(|_| TabaError::internal())??;
        let owners = self.service.owners_of(message_position(id))?;
        let Some((meta, _)) = held else {
            return match owners.first() {
                Some(owner) if !self.service.is_self(owner) => {
                    Ok(DeadLetterNow::AtOwner(owner.clone()))
                }
                _ => Err(TabaError::new(
                    ErrorCode::MessageNotFound,
                    "The message does not exist.",
                )),
            };
        };
        if meta.receipt_token.as_deref() != Some(receipt.as_str()) {
            return Err(TabaError::new(
                ErrorCode::MessageStaleReceipt,
                "The receiptToken is not the one of the current delivery.",
            ));
        }
        self.move_to_dead_letter_because(&name, id, reason).await?;
        Ok(DeadLetterNow::Moved)
    }

    /// The move of a message to the dead-letter with the reason it went (`max-deliveries` or `rejected`).
    pub async fn move_to_dead_letter_because(
        &self,
        source: &str,
        id: &str,
        reason: &str,
    ) -> Result<(), TabaError> {
        let messages = self.messages.clone();
        let (source_owned, id_owned) = (source.to_owned(), id.to_owned());
        let held =
            tokio::task::spawn_blocking(move || messages.read_message(&source_owned, &id_owned))
                .await
                .map_err(|_| TabaError::internal())??;
        let Some((meta, body)) = held else {
            // It is no longer here: ack or ttl won the race.
            return Ok(());
        };
        let target = format!("{source}{}", self.topics.rules().dead_letter_suffix);
        let at_ms = self.messages.now_millis();
        // A FIFO's dead-letter stays in the block of the source queue's group (doc 17, section 16.3).
        let fifo = self
            .topics
            .get(source)
            .is_ok_and(|v| v.definition.queue().is_some_and(|q| q.fifo));
        let route = if fifo {
            (meta.position, 2)
        } else {
            (message_position(id), 1)
        };
        let record = MessageRecord {
            id: id.to_owned(),
            topic: target.clone(),
            body,
            content_type: meta.content_type,
            group_id: meta.group_id,
            deduplication_id: None,
            delivery_count: 0,
            invisible_until_ms: None,
            receipt_token: None,
            dead_lettered_ms: Some(at_ms),
            dead_letter_reason: Some(reason.to_owned()),
            delete_at_ms: None,
        };
        let operation_id = self.service.new_operation_id();
        let coordinator_id = self.service.node_id().to_owned();
        let plan = self.operation_plan(
            &target,
            route,
            |op| Request::Write {
                topic: target.clone(),
                id: id.to_owned(),
                step: Step::Register(MessageRegisterRequest {
                    operation_id: op.to_owned(),
                    coordinator_id: coordinator_id.clone(),
                    kind: WriteKind::DeadLetter,
                    message: record.clone(),
                    source_topic: Some(source.to_owned()),
                }),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Commit(op),
            },
            |t, op| Request::Write {
                topic: t.to_owned(),
                id: id.to_owned(),
                step: Step::Rollback(op),
            },
            &operation_id,
        )?;
        coordinator::run(&self.service, plan).await
    }

    /// The task that empties the queue of moves to the dead-letter that the engine fills.
    pub async fn run_dead_letters(
        self: Arc<Self>,
        mut jobs: tokio::sync::mpsc::UnboundedReceiver<crate::engine::messages::DeadLetterJob>,
    ) {
        let cancel = self.service.cancel_token().clone();
        loop {
            let job = tokio::select! {
                () = cancel.cancelled() => return,
                job = jobs.recv() => job,
            };
            let Some(job) = job else { return };
            let me = self.clone();
            tokio::spawn(async move {
                let moved = me.move_to_dead_letter(&job.topic, &job.id).await;
                if let Err(error) = &moved {
                    tracing::warn!(topic = %job.topic, id = %job.id, %error, "move to the dead-letter not completed");
                }
                tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
                    "event.name" = "taba.dead_letter.move_ended",
                    node = %me.service.node_id(),
                    "messaging.destination.name" = %job.topic,
                    "message.id" = %job.id,
                    outcome = if moved.is_ok() { "moved" } else { "failed" },
                }, "the move to the dead-letter ended");
                let messages = me.messages.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    messages.dead_letter_done(&job.topic, &job.id, moved.is_ok());
                })
                .await;
            });
        }
    }

    // ---- Consuming ----

    /// `GET /topics/{topic}/messages`.
    pub async fn consume(
        self: &Arc<Self>,
        topic: &str,
        query: ConsumeQuery,
    ) -> Result<Vec<Delivered>, TabaError> {
        let (view, params) = self.messages.prepare_consume(topic, &query).await?;
        let outcome = crate::engine::stream::long_poll(
            self.clone(),
            &view.definition.name,
            usize::try_from(params.max_messages).unwrap_or(usize::MAX),
            params.visibility_secs,
            Duration::from_secs(params.wait_secs),
        )
        .await?;
        if outcome.deliveries.is_empty() && outcome.failures > 0 {
            return Err(delivery_unavailable());
        }
        if outcome.deliveries.is_empty() {
            self.messages.count_empty_receive(&view.definition.name);
        }
        Ok(outcome.deliveries.into_iter().map(|d| d.message).collect())
    }

    /// The messages this node owns: chooses, registers each one's invisibility on the
    /// responsible nodes (all at once) and delivers those the quorum confirmed. Those that did not
    /// close go back to ready. Also returns how many failed.
    async fn take_local(
        self: &Arc<Self>,
        view: &TopicView,
        max: usize,
        visibility_secs: u64,
    ) -> Result<(Vec<Delivered>, usize), TabaError> {
        let (confirmed, failures) = self.take_confirmed(view, max, visibility_secs).await?;
        Ok((
            confirmed
                .into_iter()
                .map(Candidate::into_delivered)
                .collect(),
            failures,
        ))
    }

    /// Like `take_local`, but returns the confirmed candidates (another node's `take` needs the
    /// body bytes).
    async fn take_confirmed(
        self: &Arc<Self>,
        view: &TopicView,
        max: usize,
        visibility_secs: u64,
    ) -> Result<(Vec<Candidate>, usize), TabaError> {
        let started = std::time::Instant::now();
        let topic = view.definition.name.clone();
        let fifo = view.definition.queue().is_some_and(|q| q.fifo);
        if !fifo && self.alone_owner() {
            return self.take_alone(view, max, visibility_secs, started).await;
        }
        // On a plain queue the owner delivers alone, as the node of factor 1 does, and the other responsible nodes learn
        // of the deliveries after them, in the background (D199).
        if !fifo && self.service.node_state() == NodeState::Active {
            let (confirmed, failed) = self.take_alone(view, max, visibility_secs, started).await?;
            self.replicate_deliveries(&topic, &confirmed);
            return Ok((confirmed, failed));
        }
        let attempts = self.service.rules().get_max_attempts;
        let (mut confirmed, mut failed) = (Vec::new(), 0usize);
        let mut aborted = Vec::new();
        // A message that fails stays reserved until the end of the `GET` and the loop goes on to the next
        // ID on the list, without waiting (doc 13, section 12.2): up to
        // `delivery.get.max-attempts` registers that do not close are tolerated.
        while confirmed.len() < max && failed < attempts {
            let missing = max - confirmed.len();
            let candidates = {
                let (messages, view) = (self.messages.clone(), view.clone());
                let span = tracing::Span::current();
                tokio::task::spawn_blocking(move || {
                    span.in_scope(|| messages.take_candidates(&view, missing, visibility_secs))
                })
                .await
                .map_err(|_| TabaError::internal())??
            };
            if candidates.is_empty() {
                break;
            }
            let mut set = JoinSet::new();
            for (position, candidate) in candidates.iter().enumerate() {
                let me = self.clone();
                let topic = topic.clone();
                let id = candidate.meta.id.clone();
                let until = candidate.meta.invisible_until_ms;
                let token = candidate.meta.receipt_token.clone().unwrap_or_default();
                let count = candidate.meta.delivery_count;
                let route = (candidate.meta.position, if fifo { 2 } else { 1 });
                set.spawn(async move {
                    let result = me
                        .replicate_visibility(
                            &topic,
                            &id,
                            route,
                            VisibilityKind::Delivery,
                            until,
                            &token,
                            Some(count),
                        )
                        .await;
                    (position, result)
                });
            }
            let mut ok = vec![false; candidates.len()];
            while let Some(joined) = set.join_next().await {
                if let Ok((position, Ok(()))) = joined {
                    ok[position] = true;
                }
            }
            for (candidate, ok) in candidates.into_iter().zip(ok) {
                if ok {
                    confirmed.push(candidate);
                } else {
                    failed += 1;
                    aborted.push(candidate);
                }
            }
        }
        let messages = self.messages.clone();
        let topic_for_blocking = topic.clone();
        let confirmed = tokio::task::spawn_blocking(move || {
            for candidate in &aborted {
                messages.abort_take(&topic_for_blocking, candidate);
            }
            let refs: Vec<&Candidate> = confirmed.iter().collect();
            messages.finish_take(&topic_for_blocking, &refs, started);
            confirmed
        })
        .await
        .map_err(|_| TabaError::internal())?;
        Ok((confirmed, failed))
    }

    /// Asks other nodes, which the signal says have ready messages, for the `missing` the
    /// `GET` lacks (doc 13, section 12.8). Tries at most `delivery.take.max-attempts` nodes.
    async fn take_remote(
        self: &Arc<Self>,
        topic: &str,
        mut missing: usize,
        visibility_secs: u64,
    ) -> Vec<Delivered> {
        let mut out = Vec::new();
        let peers = self.signals.ready_peers(topic);
        let table = self.service.membership().table();
        for node in peers
            .into_iter()
            .take(self.service.rules().take_max_attempts)
        {
            if missing == 0 {
                break;
            }
            let Some(member) = table.as_ref().and_then(|t| t.member(&node)).cloned() else {
                continue;
            };
            let request = Request::Take {
                topic: topic.to_owned(),
                request: TakeRequest {
                    max_messages: u32::try_from(missing).unwrap_or(u32::MAX),
                    visibility_timeout: visibility_secs,
                },
            };
            let outcome = match self.service.call_member(&member, request).await {
                Ok(crate::cluster::protocol::Response::Taken(TakeResponse { messages })) => {
                    if messages.is_empty() {
                        self.signals.mark_empty(topic, &node);
                        self.signals.notified_outcome(topic, &node, false);
                        "empty"
                    } else {
                        self.signals.notified_outcome(topic, &node, true);
                        for record in messages {
                            out.push(delivered_from(record));
                            missing = missing.saturating_sub(1);
                        }
                        "delivered"
                    }
                }
                _ => "error",
            };
            self.service.telemetry().registry.add(
                &DELIVERY_TAKE,
                &[("taba.direction", "out"), ("taba.outcome", outcome)],
                1.0,
            );
        }
        out
    }

    /// `POST /cluster/topics/{topic}/messages/take`: this node, as the owner, delivers up to `max`
    /// ready messages to whoever asked. In drain it answers empty.
    pub async fn take_for_peer(
        self: &Arc<Self>,
        topic: &str,
        request: TakeRequest,
    ) -> Result<TakeResponse, TabaError> {
        let view = self.messages.queue_view(topic)?;
        let counted = |outcome: &str| {
            self.service.telemetry().registry.add(
                &DELIVERY_TAKE,
                &[("taba.direction", "in"), ("taba.outcome", outcome)],
                1.0,
            );
        };
        if self.messages.is_draining() {
            counted("empty");
            return Ok(TakeResponse {
                messages: Vec::new(),
            });
        }
        let max = usize::try_from(request.max_messages).unwrap_or(usize::MAX);
        let (confirmed, _) = self
            .take_confirmed(&view, max, request.visibility_timeout)
            .await?;
        counted(if confirmed.is_empty() {
            "empty"
        } else {
            "delivered"
        });
        Ok(TakeResponse {
            messages: confirmed
                .into_iter()
                .map(|c| MessageRecord {
                    id: c.meta.id.clone(),
                    topic: view.definition.name.clone(),
                    body: c.body,
                    content_type: c.meta.content_type,
                    group_id: c.meta.group_id,
                    deduplication_id: c.meta.deduplication_id,
                    delivery_count: c.meta.delivery_count,
                    invisible_until_ms: Some(c.meta.invisible_until_ms),
                    receipt_token: c.meta.receipt_token,
                    dead_lettered_ms: c.meta.dead_lettered_ms,
                    dead_letter_reason: c.meta.dead_letter_reason,
                    delete_at_ms: None,
                })
                .collect(),
        })
    }

    /// The members that own something need not be known here; this method only
    /// exists for the tests and for the forward to choose among the members.
    pub fn peers(&self) -> Vec<Member> {
        self.service
            .membership()
            .table()
            .map(|t| {
                t.members
                    .into_iter()
                    .filter(|m| !self.service.is_self(m))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The deliveries of [`ClusterMessages::replicate_deliveries`] to a node that does not know the `replicated` kind: each
/// as the register of a delivery, then the commit of the ones it accepted. Returns how many did not get there.
async fn replicate_as_two_phases(
    service: &Arc<ClusterService>,
    member: &Member,
    requests: Vec<Request>,
) -> usize {
    let mut registers = Vec::with_capacity(requests.len());
    let mut commits = Vec::with_capacity(requests.len());
    for request in requests {
        let Request::Visibility {
            topic,
            id,
            step: Step::Register(mut register),
        } = request
        else {
            continue;
        };
        register.kind = VisibilityKind::Delivery;
        commits.push(Request::Visibility {
            topic: topic.clone(),
            id: id.clone(),
            step: Step::Commit(OperationRef {
                operation_id: register.operation_id.clone(),
            }),
        });
        registers.push(Request::Visibility {
            topic,
            id,
            step: Step::Register(register),
        });
    }
    let total = registers.len();
    let registered = service.call_member_many(member, registers).await;
    let accepted: Vec<Request> = commits
        .into_iter()
        .zip(&registered)
        .filter(|(_, result)| result.is_ok())
        .map(|(commit, _)| commit)
        .collect();
    let committed = service
        .call_member_many(member, accepted)
        .await
        .iter()
        .filter(|result| result.is_ok())
        .count();
    total - committed
}

/// The message a `take` brought, as the client's `GET` returns it.
fn delivered_from(record: MessageRecord) -> Delivered {
    let content_type = ContentType::parse(&record.content_type)
        .unwrap_or_else(|_| ContentType::parse("application/octet-stream").expect("valid"));
    let published_ms = record.published_ms();
    let _: Option<&RawValue> = None;
    Delivered {
        id: record.id,
        body: Body::render(&content_type, &record.body),
        content_type: record.content_type,
        group_id: record.group_id,
        deduplication_id: record.deduplication_id,
        receipt_token: record.receipt_token.unwrap_or_default(),
        delivery_count: record.delivery_count,
        published_ms,
        invisible_until_ms: record.invisible_until_ms.unwrap_or(0),
        dead_lettered_ms: record.dead_lettered_ms,
        dead_letter_reason: record.dead_letter_reason,
    }
}

/// What [`ClusterMessages::dead_letter_now`] did.
#[derive(Debug)]
pub enum DeadLetterNow {
    Moved,
    /// This node does not have the message: the call goes to its owner.
    AtOwner(Member),
}
