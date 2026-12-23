//! The internal stream (D376): a compacted stream outside the topic registry, with what the coordinators of the
//! transactions and of the consumer groups remember ([`crate::engine::txn`]). It replicates, compacts and changes hands
//! like any other, and never shows up in a list, a metric or the bucket. Its name has a dot, which a topic name cannot.
//!
//! It exists only from its **first use** on, and only when every member of the table runs a version that knows it
//! ([`Streams::probe_internal`]): a cluster that never coordinates anything has none of its partitions. Whoever uses it
//! first tells the others, and a node that joins (or missed it) finds out from any member.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tokio::time::Instant;

use super::{
    Acks, Batches, JsonRecord, ProduceRequest, Records, StreamCall, StreamReply, Streams,
    encode_json_records, primary_unavailable,
};
use crate::core::error::{ErrorCode, TabaError};
use crate::core::topic::{CleanupPolicy, Spec, StreamSpec, TopicDefinition};

/// The name and the id of the internal stream.
pub const INTERNAL_TOPIC: &str = "taba.transactions";
/// Fixed: another number would send each key to another coordinator.
pub const INTERNAL_PARTITIONS: u32 = 16;
/// The largest segment of the internal stream: only closed segments are compacted.
pub(super) const INTERNAL_SEGMENT_BYTES: u64 = 16 * 1024 * 1024;

/// The definition of the internal stream.
pub fn internal_definition() -> Arc<TopicDefinition> {
    Arc::new(TopicDefinition {
        id: INTERNAL_TOPIC.into(),
        name: INTERNAL_TOPIC.into(),
        created_ms: 0,
        tags: BTreeMap::new(),
        spec: Spec::Stream(StreamSpec {
            partitions: INTERNAL_PARTITIONS,
            max_message_bytes: None,
            ttl: None,
            max_bytes: None,
            cleanup: CleanupPolicy::Compact,
            local_ttl: None,
            local_max_bytes: None,
        }),
    })
}

impl Streams {
    /// Whether every member of the table knows the internal stream (it stays so once it was).
    pub fn internal_on(&self) -> bool {
        self.internal.load(Ordering::Acquire)
    }

    /// Turns the internal stream on, here and on every member, if they all know it; `false` when one does not or did not
    /// answer. A member of an earlier release does not understand the question, which is the answer.
    pub async fn probe_internal(&self) -> bool {
        self.internal_on() || self.probe(true).await
    }

    /// The periodic side of [`Self::probe_internal`]: asks whether somebody already uses the internal stream, once per
    /// member table, and turns it on here if so.
    pub(super) async fn follow_internal(&self) {
        let wanted = self.internal_wanted.load(Ordering::Acquire);
        if !self.internal_on() && (wanted || self.members_changed()) {
            self.probe(wanted).await;
        }
    }

    /// Whether somebody in the cluster uses the internal stream, as far as this node can tell.
    pub(crate) async fn internal_in_use(&self) -> bool {
        self.follow_internal().await;
        self.internal_on()
    }

    fn members_changed(&self) -> bool {
        let members = self.placement().members();
        !members.is_empty()
            && *self.probed.lock().unwrap_or_else(|e| e.into_inner()) != Some(members)
    }

    /// Another member uses the internal stream: this node turns it on too.
    pub(super) fn want_internal(&self) {
        if !self.internal_on() && !self.internal_wanted.swap(true, Ordering::AcqRel) {
            self.topics_changed();
        }
    }

    async fn probe(&self, wanted: bool) -> bool {
        let _one = self.probing.lock().await;
        if self.internal_on() {
            return true;
        }
        let members = self.placement().members();
        if members.is_empty() {
            return false;
        }
        let table = members.clone();
        let asked = futures_util::future::join_all(
            members
                .into_iter()
                .map(|node| self.call_node(node, StreamCall::Features { wanted })),
        )
        .await;
        let all = asked.iter().all(|reply| {
            matches!(
                reply,
                Ok(StreamReply::Features {
                    transactions: true,
                    ..
                })
            )
        });
        let used = asked
            .iter()
            .any(|reply| matches!(reply, Ok(StreamReply::Features { active: true, .. })));
        if asked.iter().all(Result::is_ok) {
            *self.probed.lock().unwrap_or_else(|e| e.into_inner()) = Some(table);
        }
        let on = all && (wanted || used || self.internal_wanted.load(Ordering::Acquire));
        if on {
            self.internal.store(true, Ordering::Release);
            tracing::info!(
                event.name = "taba.transaction.enabled",
                "every node knows the transactions: they are on"
            );
            self.topics_changed();
        }
        on
    }

    /// Which leadership of the internal partition this node is in, after taking it over if it had not; an error when
    /// another node leads it.
    pub async fn internal_term(&self, partition: u32) -> Result<u64, TabaError> {
        if !self.internal_on() {
            return Err(not_yet());
        }
        if self.primary_of(INTERNAL_TOPIC, partition).as_deref() != Some(self.node_id().as_str()) {
            return Err(primary_unavailable());
        }
        let p = self.open(INTERNAL_TOPIC, INTERNAL_TOPIC, partition)?;
        self.ensure_ready(&p).await?;
        let mut state = p.lock();
        self.ensure_leader(&p, &mut state)?;
        Ok(state.term)
    }

    /// Every key and value of the internal partition, in order, once the quorum has the whole log.
    pub async fn internal_replay(
        &self,
        partition: u32,
        mut each: impl FnMut(&str, Option<&str>),
    ) -> Result<(), TabaError> {
        let p = self.open(INTERNAL_TOPIC, INTERNAL_TOPIC, partition)?;
        let end = p.log.end_offset();
        let deadline = Instant::now() + self.rules.commit_timeout;
        if end > 0 && !p.wait_committed_past(end - 1, deadline).await {
            return Err(not_confirmed());
        }
        let mut offset = p.log.start_offset();
        while offset < end {
            let read = p
                .log
                .read(offset, 1 << 20, end)
                .map_err(|e| self.io_failed(&e))?;
            if read.bytes.is_empty() {
                break;
            }
            for item in Batches::new(&read.bytes) {
                let (_, bytes) = item.map_err(super::corrupt)?;
                for record in Records::of_batch(bytes) {
                    let record = record.map_err(super::corrupt)?;
                    let key = String::from_utf8_lossy(record.key.unwrap_or_default());
                    let value = record.value.map(String::from_utf8_lossy);
                    each(&key, value.as_deref());
                }
            }
            offset = read.next_offset;
        }
        Ok(())
    }

    /// Writes one key of the internal partition (`None` removes it) and waits for the quorum. `term` is the leadership the
    /// caller read the state in: a write of an earlier one is refused before it reaches the log.
    pub async fn internal_append(
        &self,
        partition: u32,
        key: &str,
        value: Option<&str>,
        term: Option<u64>,
    ) -> Result<(), TabaError> {
        if term != Some(self.internal_term(partition).await?) {
            return Err(primary_unavailable());
        }
        let record = JsonRecord {
            body: value.unwrap_or_default().as_bytes().to_vec(),
            group_id: Some(key.to_owned()),
            tombstone: value.is_none(),
            ..JsonRecord::default()
        };
        let now = i64::try_from(self.clock.now_millis()).unwrap_or(i64::MAX);
        self.produce_local(
            ProduceRequest {
                topic: INTERNAL_TOPIC.into(),
                topic_id: INTERNAL_TOPIC.into(),
                partition,
                batches: encode_json_records(&[record], now),
                acks: Acks::Quorum,
                require_key: true,
                transactional_id: None,
                find_from_ms: None,
            },
            &[],
        )
        .await
        .map(|_| ())
    }
}

/// `409`: a member of the cluster does not know the transactions yet.
pub fn not_yet() -> TabaError {
    TabaError::new(
        ErrorCode::ClusterConflict,
        "Transactions work only when every node runs a version that knows them; finish the upgrade and repeat.",
    )
    .with_retry_after(5)
}

fn not_confirmed() -> TabaError {
    TabaError::new(
        ErrorCode::ClusterQuorumUnavailable,
        "The replicas of the coordinator did not confirm its state in time.",
    )
    .with_retry_after(1)
}
