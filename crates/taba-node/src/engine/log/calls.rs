//! The operations one node asks of another's stream engine, and the node's side that runs them ([`Streams::handle`]).
//! The replica fetch is not here: it has its own binary call (`cluster::stream`).

use serde::{Deserialize, Serialize};

use super::consume::{GroupReadReply, GroupReadRequest, PartitionInfo, Reset};
use super::{ProduceRequest, Produced, ReadReply, ReadRequest, Streams, primary_unavailable};
use crate::core::error::TabaError;
use crate::storage::log::producers::ProducerView;

/// A call to the stream engine of the partition's primary (or, for the group's members, of partition 0's).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "op")]
pub enum StreamCall {
    Produce(ProduceRequest),
    Read(ReadRequest),
    Info {
        topic: String,
        topic_id: String,
        partition: u32,
    },
    /// The producers the partition remembers.
    Producers {
        topic: String,
        topic_id: String,
        partition: u32,
    },
    GroupRead(GroupReadRequest),
    GroupCommit {
        topic: String,
        topic_id: String,
        partition: u32,
        group: String,
        generation: u64,
        offset: u64,
    },
    GroupJoin {
        topic: String,
        topic_id: String,
        group: String,
        member: String,
    },
    GroupLeave {
        topic: String,
        topic_id: String,
        group: String,
        member: String,
    },
    GroupRelease {
        topic: String,
        topic_id: String,
        partition: u32,
        group: String,
        member: String,
    },
    GroupReset {
        topic: String,
        topic_id: String,
        partition: u32,
        group: String,
        to: Reset,
    },
    /// Where the partition's log is on this node (any node answers; a takeover asks every member).
    Position {
        topic: String,
        topic_id: String,
        partition: u32,
    },
    /// A request of a group led by a member, to the node that keeps the group (D367).
    Coordinate(super::coordinated::CoordinateRequest),
    /// What the node knows; one of an earlier release does not understand the question (`internal.rs`). `wanted`: the
    /// caller uses the internal stream, so this node turns it on too.
    Features {
        wanted: bool,
    },
    /// Renews the lease of a group whose offset a transaction is about to move.
    GroupHold {
        topic: String,
        topic_id: String,
        partition: u32,
        group: String,
        generation: u64,
        offset: u64,
    },
    /// The offset a decided transaction gives a group.
    GroupMove(super::OffsetMove),
    /// The end of a transaction in the partition (`transactional.rs`).
    Mark(super::Marker),
    /// A call to the coordinator of a transaction or of a group's generation.
    Txn(crate::engine::txn::TxnCall),
}

impl StreamCall {
    /// The partition whose primary runs the call (`None`: any node runs it).
    fn led_partition(&self) -> Option<(&str, &str, u32)> {
        match self {
            StreamCall::Info {
                topic,
                topic_id,
                partition,
            }
            | StreamCall::Producers {
                topic,
                topic_id,
                partition,
            }
            | StreamCall::GroupCommit {
                topic,
                topic_id,
                partition,
                ..
            }
            | StreamCall::GroupRelease {
                topic,
                topic_id,
                partition,
                ..
            }
            | StreamCall::GroupHold {
                topic,
                topic_id,
                partition,
                ..
            }
            | StreamCall::GroupReset {
                topic,
                topic_id,
                partition,
                ..
            } => Some((topic, topic_id, *partition)),
            StreamCall::GroupRead(r) => Some((&r.topic, &r.topic_id, r.partition)),
            StreamCall::GroupMove(m) => Some((&m.topic, &m.topic_id, m.partition)),
            StreamCall::Mark(m) => Some((&m.topic, &m.topic_id, m.partition)),
            StreamCall::GroupJoin {
                topic, topic_id, ..
            }
            | StreamCall::GroupLeave {
                topic, topic_id, ..
            } => Some((topic, topic_id, 0)),
            StreamCall::Produce(_)
            | StreamCall::Read(_)
            | StreamCall::Position { .. }
            | StreamCall::Coordinate(_)
            | StreamCall::Features { .. }
            | StreamCall::Txn(_) => None,
        }
    }
}

/// The answer to a [`StreamCall`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "reply")]
pub enum StreamReply {
    Produced(Produced),
    Read(ReadReply),
    Info(PartitionInfo),
    Producers {
        producers: Vec<(i64, ProducerView)>,
    },
    GroupRead(GroupReadReply),
    Members {
        members: Vec<String>,
    },
    Offset {
        offset: u64,
    },
    Done,
    Position(super::takeover::LogPosition),
    Coordinated(super::coordinated::CoordinateReply),
    /// Whether the node knows the transactions, and whether it already uses the internal stream.
    Features {
        transactions: bool,
        active: bool,
    },
    Txn(crate::engine::txn::TxnReply),
}

impl Streams {
    /// Runs a call on this node, whose primary it must be.
    pub async fn handle(&self, call: StreamCall) -> Result<StreamReply, TabaError> {
        // A partition this node leads is taken over before anything runs on it.
        if let Some((topic, topic_id, partition)) = call.led_partition()
            && self.primary_of(topic_id, partition).as_deref() == Some(self.node_id().as_str())
        {
            let led = self.open(topic, topic_id, partition)?;
            self.ensure_ready(&led).await?;
        }
        Ok(match call {
            StreamCall::Position {
                topic,
                topic_id,
                partition,
            } => StreamReply::Position(self.position_local(&topic, &topic_id, partition)?),
            StreamCall::Produce(request) => {
                StreamReply::Produced(self.produce_local(request, &[]).await?)
            }
            StreamCall::Read(request) => StreamReply::Read(self.read_local(request).await?),
            StreamCall::Coordinate(request) => {
                StreamReply::Coordinated(match self.transactions() {
                    Some(transactions) if self.probe_internal().await => {
                        transactions.coordinate(request).await?
                    }
                    _ => self.coordinated.handle(request).await,
                })
            }
            StreamCall::Features { wanted } => {
                if wanted {
                    self.want_internal();
                }
                StreamReply::Features {
                    transactions: self.transactions().is_some(),
                    active: self.internal_on(),
                }
            }
            StreamCall::GroupHold {
                topic,
                topic_id,
                partition,
                group,
                generation,
                offset,
            } => {
                self.group_hold_local(&topic, &topic_id, partition, &group, generation, offset)?;
                StreamReply::Done
            }
            StreamCall::GroupMove(moved) => {
                self.group_move_local(&moved).await?;
                StreamReply::Done
            }
            StreamCall::Mark(marker) => {
                self.mark_local(&marker).await?;
                StreamReply::Done
            }
            StreamCall::Txn(call) => {
                let transactions = self.transactions().ok_or_else(super::not_yet)?;
                StreamReply::Txn(Box::pin(transactions.handle(call)).await?)
            }
            StreamCall::Info {
                topic,
                topic_id,
                partition,
            } => StreamReply::Info(self.partition_info_local(&topic, &topic_id, partition)?),
            StreamCall::Producers {
                topic,
                topic_id,
                partition,
            } => StreamReply::Producers {
                producers: self
                    .primary_partition(&topic, &topic_id, partition)?
                    .log
                    .producers(),
            },
            StreamCall::GroupRead(request) => {
                StreamReply::GroupRead(self.group_read_local(request).await?)
            }
            StreamCall::GroupCommit {
                topic,
                topic_id,
                partition,
                group,
                generation,
                offset,
            } => {
                self.group_commit_local(&topic, &topic_id, partition, &group, generation, offset)
                    .await?;
                StreamReply::Done
            }
            StreamCall::GroupJoin {
                topic,
                topic_id,
                group,
                member,
            } => StreamReply::Members {
                members: self.group_join_local(&topic, &topic_id, &group, &member)?,
            },
            StreamCall::GroupLeave {
                topic,
                topic_id,
                group,
                member,
            } => {
                self.group_leave_local(&topic, &topic_id, &group, &member)?;
                StreamReply::Done
            }
            StreamCall::GroupRelease {
                topic,
                topic_id,
                partition,
                group,
                member,
            } => {
                self.group_release_local(&topic, &topic_id, partition, &group, &member)?;
                StreamReply::Done
            }
            StreamCall::GroupReset {
                topic,
                topic_id,
                partition,
                group,
                to,
            } => StreamReply::Offset {
                offset: self
                    .group_reset_local(&topic, &topic_id, partition, &group, to)
                    .await?,
            },
        })
    }

    /// Runs `call` on `node`: here without the network when it is this node.
    pub(crate) async fn call_node(
        &self,
        node: String,
        call: StreamCall,
    ) -> Result<StreamReply, TabaError> {
        if node == self.node_id() {
            return Box::pin(self.handle(call)).await;
        }
        let Some(remote) = self.remote() else {
            return Err(primary_unavailable());
        };
        remote.call(node, call).await
    }

    /// Runs a request of a group led by a member on the node that keeps the group (D367): the coordinator of its
    /// generation or, while a node of an earlier release is in the cluster, the primary of partition 0 of the position of
    /// `coordinated:{group}`.
    pub async fn coordinate(
        &self,
        request: super::coordinated::CoordinateRequest,
    ) -> Result<super::coordinated::CoordinateReply, TabaError> {
        let (anchor, partition) = if self.probe_internal().await {
            (
                super::INTERNAL_TOPIC.to_owned(),
                crate::engine::txn::group_partition(request.group()),
            )
        } else {
            (format!("coordinated:{}", request.group()), 0)
        };
        match self
            .call_primary(&anchor, partition, StreamCall::Coordinate(request))
            .await?
        {
            StreamReply::Coordinated(reply) => Ok(reply),
            _ => Err(super::unexpected_reply()),
        }
    }

    /// Runs `call` on the primary of `(topic_id, partition)`.
    pub(crate) async fn call_primary(
        &self,
        topic_id: &str,
        partition: u32,
        call: StreamCall,
    ) -> Result<StreamReply, TabaError> {
        let Some(primary) = self.primary_of(topic_id, partition) else {
            return Err(super::no_table());
        };
        self.call_node(primary, call).await
    }
}
