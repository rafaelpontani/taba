//! Reading by consumer group (STR-06, D293, D309) on the partition's primary, and what a partition says about itself.
//!
//! A member's `GET` first registers it with the primary of partition 0 ([`Streams::group_join`]), which answers the
//! live members; the member's share is computed from them ([`super::groups::share`]); then each partition of the share
//! is read on its primary under a lease ([`Streams::group_read`]). The cursor of a lease is in memory: what was
//! delivered and not acked is delivered again when the lease changes hands (at-least-once). The ack is cumulative and
//! carries the lease's generation in the `receiptToken`.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::{
    Isolation, StreamCall, StreamReply, Streams, decode_records, out_of_range, primary_unavailable,
    unexpected_reply,
};
use crate::core::error::{ErrorCode, TabaError};
use crate::storage::log::producers::{ProducerView, is_once};

/// Where a group without a committed offset starts, or where a reset moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum Reset {
    Earliest,
    /// The confirmed end: only what is published from now on (the default of a new group).
    #[default]
    Latest,
    Offset(u64),
    /// The first record at or after this instant (ms).
    Time(i64),
}

/// A member reads one partition of its share.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupReadRequest {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    pub group: String,
    pub member: String,
    pub max_records: usize,
    pub max_bytes: usize,
    /// Commits what the previous reads of this lease delivered (`autoCommit=true`).
    pub auto_commit: bool,
    /// Where a group with no committed offset starts.
    pub reset: Reset,
    /// How long to wait for a record (ms).
    pub wait_ms: u64,
    #[serde(default)]
    pub isolation: Isolation,
}

/// What a member got from one partition.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupReadReply {
    pub partition: u32,
    /// The lease's generation (it goes in the `receiptToken`); 0 when another member holds the partition.
    pub generation: u64,
    /// The first offset of the delivery.
    pub from: u64,
    #[serde(with = "super::serde_bytes_base64")]
    pub batches: Vec<u8>,
    /// How many records of `batches`, from `from`, are this delivery.
    pub count: usize,
    /// The end of what the member may read.
    pub end_offset: u64,
    /// Another member holds the partition (its lease has not expired).
    pub held_by: Option<String>,
}

impl GroupReadReply {
    pub fn records(&self) -> Result<Vec<super::StreamRecord>, TabaError> {
        decode_records(self.partition, &self.batches, self.from, self.count)
    }
}

/// What a partition says about itself (the primary's view).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartitionInfo {
    pub start_offset: u64,
    /// The confirmed end: what is read.
    pub end_offset: u64,
    /// The end of the primary's log, with what is not confirmed yet; absent from the answer of a node that predates the
    /// field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_end: Option<u64>,
    /// Where the first open transaction begins; absent when none is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_offset: Option<u64>,
    /// The committed offset of each group.
    pub groups: Vec<(String, u64)>,
    /// The live members of each group that has any, sorted (partition 0's primary keeps them; empty on the other
    /// partitions, and absent from the answer of a node that predates the field).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<(String, Vec<String>)>,
}

/// The offset a transaction gives a group in a partition (doc 55), after it was decided.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OffsetMove {
    pub topic: String,
    pub topic_id: String,
    pub partition: u32,
    pub group: String,
    pub offset: u64,
    /// Also to an earlier offset than the one the group has.
    pub back: bool,
}

/// The `receiptToken` of a record read by a group: the lease's generation and the group's name. The record's `id`
/// carries the partition and the offset.
pub fn receipt_token(generation: u64, group: &str) -> String {
    format!(
        "s{generation:x}.{}",
        URL_SAFE_NO_PAD.encode(group.as_bytes())
    )
}

/// The generation and group of a stream `receiptToken`; `None` if it is not one.
pub fn parse_receipt_token(token: &str) -> Option<(u64, String)> {
    let rest = token.strip_prefix('s')?;
    let (generation, group) = rest.split_once('.')?;
    let generation = u64::from_str_radix(generation, 16).ok()?;
    let group = String::from_utf8(URL_SAFE_NO_PAD.decode(group).ok()?).ok()?;
    Some((generation, group))
}

fn stale() -> TabaError {
    TabaError::new(
        ErrorCode::MessageStaleReceipt,
        "The partition's lease changed (it expired or went to another member): the records will be delivered again.",
    )
}

/// The pause before asking again whether a transaction still has to move a group's offsets.
const PENDING_AGAIN: std::time::Duration = std::time::Duration::from_millis(50);

impl Streams {
    /// The partition's offsets and its groups, from its primary.
    pub async fn partition_info(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<PartitionInfo, TabaError> {
        let call = StreamCall::Info {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
        };
        match self.call_primary(topic_id, partition, call).await? {
            StreamReply::Info(info) => Ok(info),
            _ => Err(unexpected_reply()),
        }
    }

    /// The producers the partition remembers, from its primary, by id. The ones of the server itself, which write only one
    /// batch, are left out.
    pub async fn partition_producers(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<Vec<(i64, ProducerView)>, TabaError> {
        let call = StreamCall::Producers {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
        };
        match self.call_primary(topic_id, partition, call).await? {
            StreamReply::Producers { mut producers } => {
                producers.retain(|(id, _)| !is_once(*id));
                producers.sort_by_key(|(id, _)| *id);
                Ok(producers)
            }
            _ => Err(unexpected_reply()),
        }
    }

    pub(super) fn partition_info_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<PartitionInfo, TabaError> {
        let p = self.primary_partition(topic, topic_id, partition)?;
        let (groups, members) = {
            let state = p.lock();
            (
                state.groups.offsets_snapshot(),
                state.groups.live_members(Instant::now()),
            )
        };
        let end_offset = p.committed();
        Ok(PartitionInfo {
            start_offset: self.first_offset(&p),
            end_offset,
            log_end: Some(p.log.end_offset()),
            stable_offset: Some(p.log.stable_end(end_offset)).filter(|s| *s < end_offset),
            groups,
            members,
        })
    }

    /// The partition, when this node is its primary.
    pub(super) fn primary_partition(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
    ) -> Result<std::sync::Arc<super::Partition>, TabaError> {
        let owners = self.owners(topic_id, partition);
        if owners.first().is_none_or(|p| *p != self.node_id()) {
            return Err(primary_unavailable());
        }
        let p = self.open(topic, topic_id, partition)?;
        {
            let mut state = p.lock();
            self.ensure_leader(&p, &mut state)?;
        }
        Ok(p)
    }

    /// Registers the member with the group (on partition 0's primary) and returns the live members, sorted.
    pub async fn group_join(
        &self,
        topic: &str,
        topic_id: &str,
        group: &str,
        member: &str,
    ) -> Result<Vec<String>, TabaError> {
        let call = StreamCall::GroupJoin {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            group: group.to_owned(),
            member: member.to_owned(),
        };
        match self.call_primary(topic_id, 0, call).await? {
            StreamReply::Members { members } => Ok(members),
            _ => Err(unexpected_reply()),
        }
    }

    pub(super) fn group_join_local(
        &self,
        topic: &str,
        topic_id: &str,
        group: &str,
        member: &str,
    ) -> Result<Vec<String>, TabaError> {
        let p = self.primary_partition(topic, topic_id, 0)?;
        let mut state = p.lock();
        Ok(state
            .groups
            .heartbeat(group, member, self.rules.lease_timeout, Instant::now()))
    }

    /// The member leaves the group: out of the member list and its leases given back.
    pub async fn group_leave(
        &self,
        topic: &str,
        topic_id: &str,
        partitions: u32,
        group: &str,
        member: &str,
    ) -> Result<(), TabaError> {
        let call = StreamCall::GroupLeave {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            group: group.to_owned(),
            member: member.to_owned(),
        };
        self.call_primary(topic_id, 0, call).await?;
        let releases = (0..partitions)
            .map(|partition| self.group_release(topic, topic_id, partition, group, member));
        for result in futures_util::future::join_all(releases).await {
            result?;
        }
        Ok(())
    }

    pub(super) fn group_leave_local(
        &self,
        topic: &str,
        topic_id: &str,
        group: &str,
        member: &str,
    ) -> Result<(), TabaError> {
        let p = self.primary_partition(topic, topic_id, 0)?;
        p.lock().groups.leave(group, member);
        Ok(())
    }

    /// When the member's share changed since its last `GET` through this node, gives back the partitions that left
    /// it, so the members that got them do not wait for the lease to expire.
    pub async fn release_outside_share(
        &self,
        topic: &str,
        topic_id: &str,
        partitions: u32,
        group: &str,
        member: &str,
        share: &[u32],
    ) {
        let key = (topic_id.to_owned(), group.to_owned(), member.to_owned());
        let previous = {
            let mut shares = self.shares.lock().unwrap_or_else(|e| e.into_inner());
            let previous = shares.insert(key, share.to_vec());
            if shares.len() > 100_000 {
                shares.clear();
            }
            previous
        };
        let gone: Vec<u32> = match previous {
            Some(previous) if previous == share => return,
            Some(previous) => previous
                .into_iter()
                .filter(|p| !share.contains(p))
                .collect(),
            // First time through this node: the member may hold anything outside its share.
            None => (0..partitions).filter(|p| !share.contains(p)).collect(),
        };
        let releases = gone
            .into_iter()
            .map(|p| self.group_release(topic, topic_id, p, group, member));
        for result in futures_util::future::join_all(releases).await {
            if let Err(e) = result {
                tracing::debug!(error = %e, "could not give a partition back");
            }
        }
    }

    /// Gives the partition back, if the member holds it.
    pub async fn group_release(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        member: &str,
    ) -> Result<(), TabaError> {
        let call = StreamCall::GroupRelease {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
            group: group.to_owned(),
            member: member.to_owned(),
        };
        self.call_primary(topic_id, partition, call)
            .await
            .map(|_| ())
    }

    pub(super) fn group_release_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        member: &str,
    ) -> Result<(), TabaError> {
        let p = self.primary_partition(topic, topic_id, partition)?;
        p.lock().groups.release(group, member);
        Ok(())
    }

    /// Reads a partition of the member's share under its lease.
    pub async fn group_read(&self, request: GroupReadRequest) -> Result<GroupReadReply, TabaError> {
        let (topic_id, partition) = (request.topic_id.clone(), request.partition);
        match self
            .call_primary(&topic_id, partition, StreamCall::GroupRead(request))
            .await?
        {
            StreamReply::GroupRead(reply) => Ok(reply),
            _ => Err(unexpected_reply()),
        }
    }

    /// The primary's side: takes or renews the lease, commits what the lease delivered before (with `auto_commit`),
    /// and delivers from the cursor up to the end the member may read, waiting up to `wait_ms` for a record.
    pub(super) async fn group_read_local(
        &self,
        request: GroupReadRequest,
    ) -> Result<GroupReadReply, TabaError> {
        let p = self.primary_partition(&request.topic, &request.topic_id, request.partition)?;
        let deadline = Instant::now() + std::time::Duration::from_millis(request.wait_ms);
        // Whoever starts to read goes on from the committed offset: not while a transaction may still move it.
        while !p
            .lock()
            .groups
            .holds(&request.group, &request.member, Instant::now())
            && self.offsets_pending(&p, &request.group).await?
        {
            if Instant::now() + PENDING_AGAIN >= deadline {
                return Ok(GroupReadReply {
                    partition: request.partition,
                    end_offset: p.readable_end(request.isolation),
                    ..GroupReadReply::default()
                });
            }
            tokio::time::sleep(PENDING_AGAIN).await;
        }
        loop {
            let committed_end = p.readable_end(request.isolation);
            let first = self.first_offset(&p);
            let (generation, cursor) = {
                let mut state = p.lock();
                let epoch = u64::from(state.leader_epoch.unwrap_or(0));
                let start = match state.groups.committed(&request.group) {
                    Some(c) => c.offset,
                    None => self.reset_offset(&p, request.reset, request.isolation)?,
                };
                let now_ms = self.clock.now_millis();
                let lease = match state.groups.acquire(
                    &request.group,
                    &request.member,
                    self.rules.lease_timeout,
                    Instant::now(),
                    start,
                ) {
                    Ok(lease) => lease,
                    Err(holder) => {
                        return Ok(GroupReadReply {
                            partition: request.partition,
                            end_offset: committed_end,
                            held_by: Some(holder.member),
                            ..GroupReadReply::default()
                        });
                    }
                };
                // The log may have been cut by retention under a slow group: it starts again at the first record.
                if lease.cursor < first {
                    lease.cursor = first;
                }
                let (generation, cursor) = (
                    (epoch << 32) | (lease.generation & 0xffff_ffff),
                    lease.cursor,
                );
                if request.auto_commit {
                    state.groups.commit(&request.group, cursor, now_ms);
                }
                (generation, cursor)
            };
            if cursor < committed_end {
                let max_bytes = request.max_bytes.min(self.rules.fetch_max_bytes).max(1);
                let read = self
                    .read_batches(
                        &p,
                        cursor,
                        max_bytes,
                        committed_end,
                        super::tier::View::Settled(request.isolation),
                    )
                    .await?;
                let records =
                    decode_records(request.partition, &read.bytes, cursor, request.max_records)?;
                let count = records.len();
                // The reply was cut at `max_records`: the next starts after the last one. Else after everything read,
                // the records a compaction removed included.
                let next = match records.last() {
                    Some(last) if count == request.max_records => last.offset + 1,
                    _ => read.next_offset.max(cursor),
                };
                p.lock()
                    .groups
                    .set_cursor(&request.group, &request.member, next);
                if count == 0 && next > cursor {
                    continue;
                }
                return Ok(GroupReadReply {
                    partition: request.partition,
                    generation,
                    from: cursor,
                    batches: read.bytes,
                    count,
                    end_offset: committed_end,
                    held_by: None,
                });
            }
            if request.wait_ms == 0 || Instant::now() >= deadline {
                return Ok(GroupReadReply {
                    partition: request.partition,
                    generation,
                    from: cursor,
                    end_offset: committed_end,
                    ..GroupReadReply::default()
                });
            }
            p.wait_readable_past(cursor, request.isolation, deadline)
                .await;
        }
    }

    fn reset_offset(
        &self,
        p: &super::Partition,
        reset: Reset,
        isolation: Isolation,
    ) -> Result<u64, TabaError> {
        let start = self.first_offset(p);
        let end = p.readable_end(isolation);
        Ok(match reset {
            Reset::Earliest => start,
            Reset::Latest => end,
            Reset::Offset(o) => o.clamp(start, end),
            Reset::Time(t) => p
                .log
                .offset_for_time(t)
                .map_err(|e| self.io_failed(&e))?
                .unwrap_or(end)
                .clamp(start, end),
        })
    }

    /// Commits `offset` (the next record to process) for the group, if `generation` is still its lease (D309).
    pub async fn group_commit(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        generation: u64,
        offset: u64,
    ) -> Result<(), TabaError> {
        let call = StreamCall::GroupCommit {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
            group: group.to_owned(),
            generation,
            offset,
        };
        self.call_primary(topic_id, partition, call)
            .await
            .map(|_| ())
    }

    pub(super) async fn group_commit_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        generation: u64,
        offset: u64,
    ) -> Result<(), TabaError> {
        let p = self.primary_partition(topic, topic_id, partition)?;
        {
            let mut state = p.lock();
            let epoch = u64::from(state.leader_epoch.unwrap_or(0));
            let lease_generation = generation & 0xffff_ffff;
            if generation >> 32 != epoch
                || !state
                    .groups
                    .is_current(group, lease_generation, Instant::now())
            {
                return Err(stale());
            }
            let end = p.committed();
            if offset > end {
                return Err(out_of_range(
                    offset.saturating_sub(1),
                    self.first_offset(&p),
                    end,
                ));
            }
            state.groups.commit(group, offset, self.clock.now_millis());
        }
        self.wait_group_offset(&p, group).await
    }

    /// Whether a transaction may still move the group's offset in the partition; an error when it could not be found out.
    async fn offsets_pending(&self, p: &super::Partition, group: &str) -> Result<bool, TabaError> {
        if !self.internal_in_use().await {
            return Ok(false);
        }
        match self.transactions() {
            Some(transactions) => Box::pin(transactions.pending_offsets(group))
                .await
                .map(|pending| pending.has(&p.key.topic_id, p.key.partition)),
            None => Ok(false),
        }
    }

    /// Checks that `generation` is the lease of the group and that it can go to `offset`, and renews the lease: nobody
    /// else reads the partition while the transaction that will move it is decided.
    pub async fn group_hold(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        generation: u64,
        offset: u64,
    ) -> Result<(), TabaError> {
        let call = StreamCall::GroupHold {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
            group: group.to_owned(),
            generation,
            offset,
        };
        self.call_primary(topic_id, partition, call)
            .await
            .map(|_| ())
    }

    pub(super) fn group_hold_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        generation: u64,
        offset: u64,
    ) -> Result<(), TabaError> {
        let p = self.primary_partition(topic, topic_id, partition)?;
        let mut state = p.lock();
        let epoch = u64::from(state.leader_epoch.unwrap_or(0));
        let now = Instant::now();
        if generation >> 32 != epoch
            || !state.groups.renew(
                group,
                generation & 0xffff_ffff,
                self.rules.lease_timeout,
                now,
            )
        {
            return Err(stale());
        }
        let end = p.committed();
        if offset > end {
            return Err(out_of_range(
                offset.saturating_sub(1),
                self.first_offset(&p),
                end,
            ));
        }
        Ok(())
    }

    /// Moves a group's offset as a transaction decided, and waits for the quorum. Idempotent.
    pub async fn group_move(&self, moved: OffsetMove) -> Result<(), TabaError> {
        let (topic_id, partition) = (moved.topic_id.clone(), moved.partition);
        self.call_primary(&topic_id, partition, StreamCall::GroupMove(moved))
            .await
            .map(|_| ())
    }

    pub(super) async fn group_move_local(&self, moved: &OffsetMove) -> Result<(), TabaError> {
        let p = self.primary_partition(&moved.topic, &moved.topic_id, moved.partition)?;
        let offset = self.reset_offset(&p, Reset::Offset(moved.offset), Isolation::Uncommitted)?;
        {
            let mut state = p.lock();
            let now_ms = self.clock.now_millis();
            let known = state.groups.committed(&moved.group).map(|c| c.offset);
            if moved.back && known.is_some_and(|known| known > offset) {
                state.groups.reset(&moved.group, offset, now_ms);
            } else {
                state.groups.commit(&moved.group, offset, now_ms);
            }
        }
        self.wait_group_offset(&p, &moved.group).await
    }

    /// Moves the group to `to` on the partition (also backwards) and ends its lease. Returns the new offset.
    pub async fn group_reset(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        to: Reset,
    ) -> Result<u64, TabaError> {
        let call = StreamCall::GroupReset {
            topic: topic.to_owned(),
            topic_id: topic_id.to_owned(),
            partition,
            group: group.to_owned(),
            to,
        };
        match self.call_primary(topic_id, partition, call).await? {
            StreamReply::Offset { offset } => Ok(offset),
            _ => Err(unexpected_reply()),
        }
    }

    pub(super) async fn group_reset_local(
        &self,
        topic: &str,
        topic_id: &str,
        partition: u32,
        group: &str,
        to: Reset,
    ) -> Result<u64, TabaError> {
        let p = self.primary_partition(topic, topic_id, partition)?;
        // An instant may be before what the disk still has: it is looked up in the bucket too.
        let to = match to {
            Reset::Time(t) => Reset::Offset(self.offset_at(&p, t).await?),
            other => other,
        };
        // A position the caller chose stays: a group may be past an open transaction.
        let isolation = match to {
            Reset::Offset(_) => Isolation::Uncommitted,
            _ => Isolation::Committed,
        };
        let offset = self.reset_offset(&p, to, isolation)?;
        p.lock()
            .groups
            .reset(group, offset, self.clock.now_millis());
        self.wait_group_offset(&p, group).await?;
        Ok(offset)
    }
}
