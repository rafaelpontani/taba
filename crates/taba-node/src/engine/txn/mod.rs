//! The coordinator of the transactions (doc 55) and of the generations of the consumer groups. What it decides lives in
//! the [`log`]; the node that leads the partition of a key is the coordinator of that key, and every other node hands
//! it the call ([`Transactions::ask`], a [`StreamCall::Txn`] to the primary).

pub mod generations;
pub mod log;
pub mod native;
pub mod open;
pub mod queues;
pub mod summary;

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use self::generations::{Generation, Standing};
use self::log::{StateLog, partition_of};
use self::open::GroupMove;
pub use self::open::Pending;
use self::queues::{HeldMessage, Queues};
use crate::config::TransactionRules;
use crate::core::clock::Clock;
use crate::core::error::{ErrorCode, TabaError};
use crate::engine::log::coordinated::{CoordinateReply, CoordinateRequest};
use crate::engine::log::{INTERNAL_PARTITIONS, INTERNAL_TOPIC, StreamCall, StreamReply, Streams};
use crate::engine::messages::{HeldJob, Messages, held};
use crate::engine::topics::Topics;
use crate::telemetry::Telemetry;

/// How often the coordinator looks for what is due: a transaction left by another coordinator, or one to forget.
const DUE_EVERY: Duration = Duration::from_millis(500);
/// How often a node looks for the open transactions no coordinator knows, and how much longer than the longest timeout
/// they are left alone.
const ABANDONED_EVERY: Duration = Duration::from_secs(60);
const ABANDONED_AFTER: Duration = Duration::from_secs(60);
/// How many of them it takes care of at a time.
const DUE_AT_ONCE: usize = 32;
/// The pause before asking again about a held message.
const FATE_AGAIN: Duration = Duration::from_millis(500);

/// The internal partition whose primary keeps the group.
pub fn group_partition(group: &str) -> u32 {
    partition_of(&generations::key(group))
}

/// What a node asks of the coordinator of a key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "txn")]
pub enum TxnCall {
    /// The generation of a consumer group with these members ([`generations::enter`]).
    GroupEnter {
        group: String,
        view: String,
        members: Vec<String>,
    },
    /// Whether the member is in the generation it says ([`generations::check`]).
    GroupCheck {
        group: String,
        member: String,
        generation: i32,
    },
    /// Commit a native transaction ([`native`]).
    Commit(Box<native::Commit>),
    Status {
        id: String,
    },
    /// What happens to a message the transaction `id` holds.
    Fate {
        id: String,
        item: HeldMessage,
    },
    /// The producer of a `transactional.id` ([`open`]).
    Start {
        transactional_id: String,
        timeout_ms: u64,
        last: Option<(i64, i16)>,
    },
    Step {
        producer: open::Producer,
        step: open::Step,
    },
    /// Whether a producer may write to a partition in its transaction.
    Verify {
        producer: open::Producer,
        topic_id: String,
        partition: u32,
    },
    /// Of the coordinators of these partitions: whether one has an open transaction of the producer.
    Knows {
        partitions: Vec<u32>,
        producer_id: i64,
    },
    /// Of the coordinators of these partitions: whether one has a transaction that may still move the group's offsets.
    Pending {
        partitions: Vec<u32>,
        group: String,
    },
    /// What a `transactional.id` is now.
    Describe {
        transactional_id: String,
    },
    /// Of the coordinators of these partitions: every `transactional.id` they keep.
    List {
        partitions: Vec<u32>,
    },
    /// Of the coordinators of these partitions: what is in progress and the last ones that ended ([`summary`]).
    Recent {
        partitions: Vec<u32>,
        limit: usize,
    },
    /// Move a held message to the dead-letter: for its owner, not for a coordinator.
    DeadLetter {
        item: HeldMessage,
    },
}

impl TxnCall {
    /// The key whose coordinator runs the call.
    fn key(&self) -> String {
        match self {
            Self::GroupEnter { group, .. } | Self::GroupCheck { group, .. } => {
                generations::key(group)
            }
            Self::Commit(commit) => native::key(&commit.id),
            Self::Status { id } | Self::Fate { id, .. } => native::key(id),
            Self::Start {
                transactional_id, ..
            }
            | Self::Describe { transactional_id } => open::key(transactional_id),
            Self::Step { producer, .. } | Self::Verify { producer, .. } => {
                open::key(&producer.transactional_id)
            }
            // These say themselves which coordinators they are for.
            Self::Knows { .. } | Self::Pending { .. } | Self::List { .. } | Self::Recent { .. } => {
                String::new()
            }
            Self::DeadLetter { item } => item.id.clone(),
        }
    }
}

/// The coordinator's answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "txnReply")]
pub enum TxnReply {
    Generation {
        generation: i32,
    },
    Standing {
        standing: Standing,
    },
    Native {
        view: native::View,
    },
    Fate {
        fate: native::Fate,
    },
    Producer {
        producer_id: i64,
        epoch: i16,
    },
    Number {
        number: u64,
    },
    Answer {
        yes: bool,
    },
    Pending {
        pending: Pending,
    },
    /// Each `transactional.id` with what it is now.
    Listed {
        found: Vec<(String, open::Record)>,
    },
    Recent {
        found: Vec<summary::Summary>,
    },
    Done,
}

/// What the transactions work on.
pub(crate) struct Parts {
    pub messages: Arc<Messages>,
    pub topics: Arc<Topics>,
    pub queues: Arc<dyn Queues>,
}

/// The offsets the transactions being decided on this node will move.
#[derive(Default)]
struct Moving(Mutex<HashMap<u64, Vec<GroupMove>>>, AtomicU64);

impl Moving {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Vec<GroupMove>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The partitions whose offset, for the group, is about to move.
    fn of(&self, group: &str) -> Vec<(String, u32)> {
        self.lock()
            .values()
            .flat_map(|moves| open::moves_of(moves, group))
            .collect()
    }

    fn begin(&self, moves: Vec<GroupMove>) -> MovingGuard<'_> {
        let id = self.1.fetch_add(1, Ordering::Relaxed);
        if !moves.is_empty() {
            self.lock().insert(id, moves);
        }
        MovingGuard { moving: self, id }
    }
}

struct MovingGuard<'a> {
    moving: &'a Moving,
    id: u64,
}

impl Drop for MovingGuard<'_> {
    fn drop(&mut self) {
        self.moving.lock().remove(&self.id);
    }
}

/// The transactions of a node: the keys it coordinates and the calls to the other coordinators.
pub struct Transactions {
    streams: Arc<Streams>,
    log: StateLog,
    clock: Arc<dyn Clock>,
    rules: TransactionRules,
    telemetry: Option<Arc<Telemetry>>,
    parts: OnceLock<Parts>,
    moving: Moving,
    me: Weak<Self>,
}

impl Transactions {
    pub fn new(
        streams: Arc<Streams>,
        clock: Arc<dyn Clock>,
        rules: TransactionRules,
        telemetry: Option<Arc<Telemetry>>,
    ) -> Arc<Self> {
        let this = Arc::new_cyclic(|me| Self {
            log: StateLog::new(Arc::clone(&streams)),
            streams,
            clock,
            rules,
            telemetry,
            parts: OnceLock::new(),
            moving: Moving::default(),
            me: me.clone(),
        });
        this.streams.set_transactions(&this);
        this
    }

    /// Hands over what the native transactions work on; without it they are refused.
    pub fn attach(&self, messages: Arc<Messages>, topics: Arc<Topics>, queues: Arc<dyn Queues>) {
        let _ = self.parts.set(Parts {
            messages,
            topics,
            queues,
        });
    }

    fn parts(&self) -> Result<&Parts, TabaError> {
        self.parts.get().ok_or_else(|| {
            TabaError::new(
                ErrorCode::ClusterNodeSyncing,
                "The node is not ready for transactions yet.",
            )
            .with_retry_after(1)
        })
    }

    pub fn rules(&self) -> &TransactionRules {
        &self.rules
    }

    fn count(&self, outcome: &str) {
        if let Some(telemetry) = &self.telemetry {
            telemetry.registry.add(
                &crate::telemetry::metrics::TRANSACTIONS,
                &[("taba.outcome", outcome)],
                1.0,
            );
        }
    }

    /// The periodic work of the coordinators of this node, until `cancel`.
    pub async fn run(self: Arc<Self>, cancel: tokio_util::sync::CancellationToken) {
        let permits = Arc::new(tokio::sync::Semaphore::new(DUE_AT_ONCE));
        let mut last_abandoned = tokio::time::Instant::now();
        let mut ticker = tokio::time::interval(DUE_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = cancel.cancelled() => return,
                _ = ticker.tick() => {}
            }
            if !self.streams.internal_on() {
                continue;
            }
            if last_abandoned.elapsed() >= ABANDONED_EVERY {
                last_abandoned = tokio::time::Instant::now();
                let older = self.rules.timeout_max + ABANDONED_AFTER;
                self.streams
                    .end_abandoned(u64::try_from(older.as_millis()).unwrap_or(u64::MAX))
                    .await;
            }
            let me = self.streams.node_id();
            for partition in 0..INTERNAL_PARTITIONS {
                if self
                    .streams
                    .primary_of(INTERNAL_TOPIC, partition)
                    .as_deref()
                    != Some(me.as_str())
                {
                    continue;
                }
                // Not the leader after all, or not yet: the next round looks again.
                let Ok(due) = self.log.due(partition, self.clock.now_millis()).await else {
                    continue;
                };
                for key in due {
                    let Ok(permit) = Arc::clone(&permits).try_acquire_owned() else {
                        break;
                    };
                    let (this, cancel) = (Arc::clone(&self), cancel.clone());
                    tokio::spawn(async move {
                        let _permit = permit;
                        tokio::select! {
                            () = cancel.cancelled() => {}
                            () = this.take_care(&key) => {}
                        }
                    });
                }
            }
        }
    }

    /// What is due with one key; nothing while somebody is on it.
    async fn take_care(&self, key: &str) {
        let Ok(Some(entry)) = self.log.try_entry(key).await else {
            return;
        };
        // The key may have changed since it was found due.
        if !entry.is_due(self.clock.now_millis()) {
            return;
        }
        let done = if let Some(id) = key.strip_prefix(native::PREFIX) {
            self.due(&entry, id).await
        } else if let Some(id) = key.strip_prefix(open::PREFIX) {
            self.open_due(&entry, id).await
        } else {
            // A group nobody came back to.
            entry.put::<Generation>(None).await
        };
        if let Err(error) = done {
            tracing::debug!(%error, key, "what was due with a transaction is left for the next round");
        }
    }

    /// Asks about the messages held by a transaction whose deadline passed, until `jobs` closes or `cancel`.
    pub async fn run_held(
        self: Arc<Self>,
        mut jobs: tokio::sync::mpsc::UnboundedReceiver<HeldJob>,
        cancel: tokio_util::sync::CancellationToken,
    ) {
        loop {
            let job = tokio::select! {
                () = cancel.cancelled() => return,
                job = jobs.recv() => job,
            };
            let Some(job) = job else { return };
            let (this, cancel) = (Arc::clone(&self), cancel.clone());
            tokio::spawn(async move {
                tokio::select! {
                    () = cancel.cancelled() => {}
                    () = this.resolve(job) => {}
                }
            });
        }
    }

    /// Finds out what happens to a held message and does it. The message waits for as long as nobody answers: late is
    /// better than twice (D374).
    async fn resolve(&self, job: HeldJob) {
        let Ok(parts) = self.parts() else { return };
        let item = HeldMessage {
            topic: job.topic.clone(),
            id: job.id.clone(),
            token: job.token.clone(),
        };
        let Some((id, _)) = held::parts_of(&job.token) else {
            return;
        };
        loop {
            let (messages, topic, message) =
                (parts.messages.clone(), job.topic.clone(), job.id.clone());
            let still =
                tokio::task::spawn_blocking(move || messages.held_receipt(&topic, &message))
                    .await
                    .map(|found| match found {
                        Ok(token) => token.as_deref() == Some(job.token.as_str()),
                        // The topic is gone, or the disk did not answer.
                        Err(error) => error.status() >= 500,
                    });
            if !still.unwrap_or(false) {
                break;
            }
            let fate = self
                .ask(TxnCall::Fate {
                    id: id.to_owned(),
                    item: item.clone(),
                })
                .await;
            let done = match fate {
                Ok(TxnReply::Fate { fate }) => match fate {
                    native::Fate::Pending => None,
                    native::Fate::Settled(native::Action::Ack) => {
                        parts.queues.ack(vec![item.clone()]).await.pop()
                    }
                    native::Fate::Settled(native::Action::DeadLetter) => {
                        Some(self.dead_letter(item.clone()).await)
                    }
                    native::Fate::Settled(native::Action::Release) => {
                        let now = self.clock.now_millis();
                        parts
                            .queues
                            .unhold(vec![item.clone()], Some(now))
                            .await
                            .pop()
                    }
                    native::Fate::Released => {
                        parts.queues.unhold(vec![item.clone()], None).await.pop()
                    }
                },
                _ => None,
            };
            if let Some(Err(error)) = &done {
                tracing::debug!(%error, topic = %job.topic, id = %job.id, "a held message was not settled yet");
            }
            // The next look says whether it is still held.
            if !matches!(done, Some(Ok(()))) {
                tokio::time::sleep(FATE_AGAIN).await;
            }
        }
        parts.messages.held_done(&job.topic, &job.id);
        tracing::debug!(target: crate::telemetry::EVENT_TARGET, {
            "event.name" = "taba.transaction.message_resolved",
            node = %self.streams.node_id(),
            transaction = %id,
            "message.id" = %job.id,
        }, "a held message whose deadline passed was resolved");
    }

    /// Turns the coordinators on if they are not yet; `false` while a node of an earlier release is in the cluster.
    pub async fn ready(&self) -> bool {
        self.streams.probe_internal().await
    }

    /// Runs `call` on the coordinator of its key.
    pub(crate) async fn ask(&self, call: TxnCall) -> Result<TxnReply, TabaError> {
        if !self.streams.probe_internal().await {
            return Err(crate::engine::log::not_yet());
        }
        let partition = partition_of(&call.key());
        match self
            .streams
            .call_primary(INTERNAL_TOPIC, partition, StreamCall::Txn(call))
            .await?
        {
            StreamReply::Txn(reply) => Ok(reply),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// Asks every coordinator the same question, each node once; an error when one did not answer.
    async fn ask_all(
        &self,
        call: impl Fn(Vec<u32>) -> TxnCall,
    ) -> Result<Vec<TxnReply>, TabaError> {
        if !self.streams.probe_internal().await {
            return Err(crate::engine::log::not_yet());
        }
        let mut nodes: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for partition in 0..INTERNAL_PARTITIONS {
            let primary = self
                .streams
                .primary_of(INTERNAL_TOPIC, partition)
                .ok_or_else(crate::engine::log::no_table)?;
            nodes.entry(primary).or_default().push(partition);
        }
        let asked = nodes.into_iter().map(|(node, partitions)| {
            self.streams
                .call_node(node, StreamCall::Txn(call(partitions)))
        });
        futures_util::future::join_all(asked)
            .await
            .into_iter()
            .map(|reply| match reply? {
                StreamReply::Txn(reply) => Ok(reply),
                _ => Err(crate::engine::log::unexpected_reply()),
            })
            .collect()
    }

    /// The coordinator's side of a call.
    pub(crate) async fn handle(&self, call: TxnCall) -> Result<TxnReply, TabaError> {
        // The caller may have found out before this node.
        self.streams.probe_internal().await;
        Ok(match call {
            TxnCall::GroupEnter {
                group,
                view,
                members,
            } => {
                let entry = self.log.entry(&generations::key(&group)).await?;
                let now_ms = self.clock.now_millis();
                TxnReply::Generation {
                    generation: generations::enter(
                        &entry,
                        view,
                        members,
                        now_ms,
                        self.group_expiration_ms(),
                    )
                    .await?,
                }
            }
            TxnCall::GroupCheck {
                group,
                member,
                generation,
            } => {
                let entry = self.log.entry(&generations::key(&group)).await?;
                let now_ms = self.clock.now_millis();
                TxnReply::Standing {
                    standing: generations::check(&entry, &member, generation, now_ms).await,
                }
            }
            TxnCall::Commit(commit) => {
                let this = self.me.upgrade().ok_or_else(TabaError::internal)?;
                TxnReply::Native {
                    view: this.commit_here(*commit).await?,
                }
            }
            TxnCall::Start {
                transactional_id,
                timeout_ms,
                last,
            } => {
                let this = self.me.upgrade().ok_or_else(TabaError::internal)?;
                let (producer_id, epoch) =
                    this.start_here(&transactional_id, timeout_ms, last).await?;
                TxnReply::Producer { producer_id, epoch }
            }
            TxnCall::Step { producer, step } => {
                let this = self.me.upgrade().ok_or_else(TabaError::internal)?;
                this.step_here(producer, step).await?;
                TxnReply::Done
            }
            TxnCall::Verify {
                producer,
                topic_id,
                partition,
            } => TxnReply::Number {
                number: self.verify_here(&producer, &topic_id, partition).await?,
            },
            TxnCall::Knows {
                partitions,
                producer_id,
            } => TxnReply::Answer {
                yes: self.knows_here(&partitions, producer_id).await?,
            },
            TxnCall::Pending { partitions, group } => TxnReply::Pending {
                pending: self.pending_here(&partitions, &group).await?,
            },
            TxnCall::Describe { transactional_id } => {
                let record = self.log.peek(&open::key(&transactional_id)).await?;
                TxnReply::Listed {
                    found: record.map(|r| (transactional_id, r)).into_iter().collect(),
                }
            }
            TxnCall::List { partitions } => TxnReply::Listed {
                found: self.list_here(&partitions).await?,
            },
            TxnCall::Recent { partitions, limit } => TxnReply::Recent {
                found: self.recent_here(&partitions, limit).await?,
            },
            TxnCall::Status { id } => TxnReply::Native {
                view: self.status_here(&id).await?,
            },
            TxnCall::Fate { id, item } => TxnReply::Fate {
                fate: self.fate(&item, &id).await?,
            },
            TxnCall::DeadLetter { item } => {
                self.parts()?.queues.dead_letter(item).await?;
                TxnReply::Done
            }
        })
    }

    /// When a partition forgets a producer that writes nothing.
    pub fn producer_expiration_ms(&self) -> u64 {
        u64::try_from(self.rules.producer_expiration.as_millis()).unwrap_or(u64::MAX)
    }

    fn group_expiration_ms(&self) -> u64 {
        u64::try_from(self.rules.id_expiration.as_millis()).unwrap_or(u64::MAX)
    }

    /// The generation of a consumer group whose members and subscriptions are `view`.
    pub async fn group_enter(
        &self,
        group: &str,
        view: String,
        members: Vec<String>,
    ) -> Result<i32, TabaError> {
        let call = TxnCall::GroupEnter {
            group: group.to_owned(),
            view,
            members,
        };
        match self.ask(call).await? {
            TxnReply::Generation { generation } => Ok(generation),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// Whether `member` is in the last generation of the group and that is `generation`.
    pub async fn group_check(
        &self,
        group: &str,
        member: &str,
        generation: i32,
    ) -> Result<Standing, TabaError> {
        let call = TxnCall::GroupCheck {
            group: group.to_owned(),
            member: member.to_owned(),
            generation,
        };
        match self.ask(call).await? {
            TxnReply::Standing { standing } => Ok(standing),
            _ => Err(crate::engine::log::unexpected_reply()),
        }
    }

    /// A request of a group led by a member (D367), on the group's coordinator. The members are in memory and the
    /// generation is in the log: the hash the group computes is the view the generation is of.
    pub(crate) async fn coordinate(
        &self,
        request: CoordinateRequest,
    ) -> Result<CoordinateReply, TabaError> {
        let groups = self.streams.coordinated();
        let entry = self.log.entry(&generations::key(request.group())).await?;
        let now = tokio::time::Instant::now();
        // What the group calls the generation the member says it is in; 0 is never one.
        let view = |generation: i32| {
            entry
                .get::<Generation>()
                .filter(|last| last.generation == generation)
                .and_then(|last| last.view.strip_prefix("led:")?.parse().ok())
                .unwrap_or(0)
        };
        match request {
            CoordinateRequest::Join { ref group, .. } => {
                let group = group.clone();
                match groups.handle_now(request, now) {
                    CoordinateReply::Joined {
                        generation,
                        protocol,
                        leader,
                        members,
                    } => {
                        let generation = generations::enter(
                            &entry,
                            format!("led:{generation}"),
                            groups.members(&group),
                            self.clock.now_millis(),
                            self.group_expiration_ms(),
                        )
                        .await?;
                        Ok(CoordinateReply::Joined {
                            generation,
                            protocol,
                            leader,
                            members,
                        })
                    }
                    other => Ok(other),
                }
            }
            CoordinateRequest::Sync {
                group,
                member,
                generation,
                assignments,
                wait_ms,
            } => {
                let generation = view(generation);
                drop(entry);
                Ok(groups
                    .handle(CoordinateRequest::Sync {
                        group,
                        member,
                        generation,
                        assignments,
                        wait_ms,
                    })
                    .await)
            }
            CoordinateRequest::Heartbeat {
                group,
                member,
                generation,
            } => {
                let generation = view(generation);
                Ok(groups.handle_now(
                    CoordinateRequest::Heartbeat {
                        group,
                        member,
                        generation,
                    },
                    now,
                ))
            }
            leave @ CoordinateRequest::Leave { .. } => Ok(groups.handle_now(leave, now)),
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod open_tests;

#[cfg(test)]
mod summary_tests;
