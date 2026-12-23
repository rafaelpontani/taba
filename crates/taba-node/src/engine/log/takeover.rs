//! When a node becomes a partition's primary (doc 53, "Leadership"): before it writes or answers, it asks every member
//! of the table where the partition's log is on that node and copies from the one furthest ahead (the highest epoch,
//! then the longest log), so a node that just joined, or a replica that fell behind, never leads with less than the
//! cluster has. The same calls serve the drain (the leader waits for its replicas before leaving) and the cleanup of
//! the partitions a node no longer owns (their folders go once the primary has everything they had).

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::{
    FetchItem, FetchRequest, GroupOffset, OffsetsVersion, Partition, StreamCall, StreamReply,
    Streams,
};
use crate::core::error::TabaError;

/// Where a partition's log is on one node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPosition {
    /// Whether the node has the partition at all (opened or on disk).
    pub present: bool,
    pub epoch: Option<u32>,
    pub start: u64,
    pub end: u64,
    /// Whether this node leads the partition and has finished taking it over.
    pub leading: bool,
    /// The groups' committed offsets the node has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<GroupOffset>,
}

impl LogPosition {
    /// Ordered as the takeover chooses: the latest epoch first, then the longest log.
    fn rank(&self) -> (u32, u64) {
        (self.epoch.unwrap_or(0), self.end)
    }
}

/// How long one copy step of a takeover waits for the source before trying again.
const STEP_WAIT: Duration = Duration::from_millis(100);

impl Streams {
    /// The partition's log here, without creating it: a folder left on disk (a previous life of this node) counts.
    pub(crate) fn position_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<LogPosition, TabaError> {
        let found = match self.local(topic_id, partition) {
            Some(found) => Some(found),
            None if self
                .partition_dir(topic, partition)
                .join(crate::storage::log::META_FILE)
                .is_file() =>
            {
                Some(self.open(topic, topic_id, partition)?)
            }
            None => None,
        };
        Ok(match found {
            Some(p) => {
                let (leading, offsets) = {
                    let state = p.lock();
                    (
                        state.leader_epoch.is_some() && state.ready,
                        state.groups.versioned(),
                    )
                };
                LogPosition {
                    present: true,
                    epoch: p.log.latest_epoch().map(|(e, _)| e),
                    start: p.log.start_offset(),
                    end: p.log.end_offset(),
                    leading,
                    offsets,
                }
            }
            None => LogPosition::default(),
        })
    }

    /// Takes the partition over if this node leads it and has not yet (one takeover at a time per partition).
    pub(crate) async fn ensure_ready(&self, partition: &Arc<Partition>) -> Result<(), TabaError> {
        if partition.lock().ready {
            return Ok(());
        }
        // A long takeover (a partition coming back from the bucket) does not hold the callers: they try again.
        let Ok(_one) = tokio::time::timeout(
            self.rules.commit_timeout.max(Duration::from_secs(1)),
            partition.takeover.lock(),
        )
        .await
        else {
            return Err(super::primary_unavailable());
        };
        if partition.lock().ready {
            return Ok(());
        }
        let deadline = Instant::now() + self.rules.commit_timeout.max(Duration::from_secs(1));
        self.take_over(partition, deadline).await?;
        // The bucket brings back what no node has any more, before anything is written here (D300).
        if let Some(tier) = self.tier() {
            tier.prepare(partition).await?;
        }
        let mut state = partition.lock();
        let owners = self.owners(&partition.key.topic_id, partition.key.partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return Err(super::primary_unavailable());
        }
        self.ensure_leader(partition, &mut state)?;
        state.ready = true;
        Ok(())
    }

    /// Asks every other member where the partition is and copies from the one furthest ahead, until this node has
    /// as much as it had or `deadline` comes (then the client tries again).
    async fn take_over(
        &self,
        partition: &Arc<Partition>,
        deadline: Instant,
    ) -> Result<(), TabaError> {
        let me = self.node_id();
        let others: Vec<String> = self
            .placement()
            .members()
            .into_iter()
            .filter(|m| *m != me)
            .collect();
        if others.is_empty() {
            return Ok(());
        }
        let (topic, key) = (partition.topic.clone(), partition.key.clone());
        let asked = futures_util::future::join_all(others.into_iter().map(|node| {
            let call = StreamCall::Position {
                topic: topic.clone(),
                topic_id: key.topic_id.clone(),
                partition: key.partition,
            };
            async move { (node.clone(), self.call_node(node, call).await) }
        }))
        .await;
        let mine = LogPosition {
            present: true,
            epoch: partition.log.latest_epoch().map(|(e, _)| e),
            start: partition.log.start_offset(),
            end: partition.log.end_offset(),
            ..LogPosition::default()
        };
        // The coordinators' state (D384): a decision is confirmed once `write.quorum` nodes have it, so with every
        // member's answer the longest log has every decision, unless as many nodes were lost as the quorum tolerates.
        // Without one of the answers it might be the one missing.
        if key.topic_id == super::INTERNAL_TOPIC
            && let Some((node, _)) = asked.iter().find(|(_, reply)| reply.is_err())
        {
            tracing::debug!(
                event.name = "taba.transaction.takeover_waits",
                partition = key.partition,
                node = %node,
                "a node did not say where its copy of the coordinator's state is: asking again"
            );
            return Err(super::primary_unavailable());
        }
        let found: Vec<(String, LogPosition)> = asked
            .into_iter()
            .filter_map(|(node, reply)| match reply {
                Ok(StreamReply::Position(p)) if p.present => Some((node, p)),
                _ => None,
            })
            .collect();
        // The groups' offsets move without a record: another member may have a later one with the same log.
        {
            let now_ms = self.clock.now_millis();
            let mut state = partition.lock();
            for (_, position) in &found {
                state.groups.merge_versioned(&position.offsets, now_ms);
            }
        }
        let best = found.into_iter().max_by_key(|(_, p)| p.rank());
        let Some((source, wanted)) = best.filter(|(_, p)| p.rank() > mine.rank()) else {
            return Ok(());
        };
        tracing::info!(
            event.name = "stream.partition.takeover",
            topic = %topic,
            partition = key.partition,
            source = %source,
            from = mine.end,
            to = wanted.end,
            "copying the partition from the node furthest ahead before leading it"
        );
        let remote = self.remote().ok_or_else(super::primary_unavailable)?;
        loop {
            let end = partition.log.end_offset();
            let epoch = partition.log.latest_epoch().map(|(e, _)| e);
            if end >= wanted.end && epoch.unwrap_or(0) >= wanted.epoch.unwrap_or(0) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(super::primary_unavailable());
            }
            let request = FetchRequest {
                follower: me.clone(),
                items: vec![FetchItem {
                    topic: topic.clone(),
                    topic_id: key.topic_id.clone(),
                    partition: key.partition,
                    offset: end,
                    epoch,
                    committed: partition.committed(),
                    groups_version: Some(partition.lock().groups.version()),
                }],
                max_bytes: self.rules.fetch_max_bytes,
                wait_ms: 0,
                catch_up: true,
            };
            match remote.fetch(source.clone(), request).await {
                Ok(reply) => {
                    let Some(fetched) = reply.items.into_iter().next() else {
                        return Err(super::primary_unavailable());
                    };
                    if fetched.error.is_some() {
                        return Err(super::primary_unavailable());
                    }
                    let nothing = fetched.batches.is_empty()
                        && fetched.truncate_to.is_none()
                        && fetched.reset_to.is_none();
                    self.apply_fetch(&topic, &fetched)?;
                    if nothing {
                        // The source has no more: its log ended where it said or it was cut meanwhile.
                        return Ok(());
                    }
                }
                Err(_) => tokio::time::sleep(STEP_WAIT).await,
            }
        }
    }

    /// The leader of each partition here waits until every replica of it has the whole log, or `deadline` comes (the
    /// drain, before the node leaves the ring), and then writes everything to disk.
    pub async fn hand_off(&self, deadline: Instant) {
        loop {
            let behind = self
                .local_partitions()
                .into_iter()
                .filter(|p| self.replicas_behind(p))
                .count();
            if behind == 0 || Instant::now() >= deadline {
                if behind > 0 {
                    tracing::warn!(
                        partitions = behind,
                        "drain: some stream replicas did not catch up in time; they continue from the new primaries"
                    );
                }
                break;
            }
            let wait = tokio::time::sleep(Duration::from_millis(20));
            tokio::select! {
                () = wait => {}
                () = self.wait_any_commit() => {}
            }
        }
        let this = self.node_id();
        tracing::info!(node = %this, "drain: the stream partitions are with their replicas");
        self.flush_all();
    }

    /// Whether this node leads the partition and some replica does not have the whole log and the groups' offsets yet.
    fn replicas_behind(&self, partition: &Partition) -> bool {
        let owners = self.owners(&partition.key.topic_id, partition.key.partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return false;
        }
        let end = partition.log.end_offset();
        let state = partition.lock();
        let groups = if state.groups.is_empty() {
            OffsetsVersion::default()
        } else {
            state.groups.version()
        };
        owners.iter().skip(1).any(|owner| {
            state
                .followers
                .get(owner)
                .is_none_or(|f| f.offset < end || f.groups.is_some_and(|theirs| theirs < groups))
        })
    }

    async fn wait_any_commit(&self) {
        let appended = self.appended.notified();
        let _ = tokio::time::timeout(Duration::from_millis(100), appended).await;
    }

    /// Deletes the partitions this node holds but no longer owns, once their primary has at least what they have.
    pub(crate) async fn cleanup_unowned(&self) {
        let me = self.node_id();
        for partition in self.local_partitions() {
            let owners = self.owners(&partition.key.topic_id, partition.key.partition);
            let Some(primary) = owners.first().cloned() else {
                continue;
            };
            if owners.contains(&me) {
                continue;
            }
            let call = StreamCall::Position {
                topic: partition.topic.clone(),
                topic_id: partition.key.topic_id.clone(),
                partition: partition.key.partition,
            };
            let Ok(StreamReply::Position(theirs)) = self.call_node(primary, call).await else {
                continue;
            };
            if !theirs.leading || theirs.end < partition.log.end_offset() {
                continue;
            }
            let dir = partition.log.dir().to_path_buf();
            self.forget(&partition.key);
            drop(partition);
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => tracing::info!(
                    event.name = "stream.partition.removed",
                    dir = %dir.display(),
                    "the partition is no longer this node's: its primary has it whole"
                ),
                Err(e) => {
                    tracing::warn!(error = %e, dir = %dir.display(), "could not remove a partition this node no longer owns")
                }
            }
        }
    }
}
