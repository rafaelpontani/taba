//! The Kafka consumer groups on top of the stream's groups (D293, D321).
//!
//! A Kafka member that joins group `g` subscribed to topics `t1..tn` becomes a member of the Taba group `g` of each
//! topic (the member list kept by the primary of its partition 0, the same an HTTP member joins). Its share of each
//! topic is the one an HTTP member would get: the live members sorted, partition `p` to the member at `p % n`. So the
//! assignment does not depend on the node the member talks to, and Kafka and HTTP members can share a group.
//!
//! The Kafka protocol still elects a leader that computes the assignment: here every member is told it is the leader
//! of a group of one, and its `SyncGroup` gets the Taba share instead of what it computed. A client whose assignors are
//! all its own (Kafka Streams keeps its tasks in the assignment) is in a group led by a member instead
//! ([`shares`], [`coordinated`](super::apis)), and does not share it with HTTP members.
//!
//! The **view** is a hash of the member lists (and partition counts) of a member's topics; the **generation** is the
//! number the group's coordinator gives each new view ([`crate::engine::txn`], D381), always the next one, so a member that
//! left and came back is never in the generation it left. A member whose heartbeat finds another view or another
//! generation is told `REBALANCE_IN_PROGRESS` and joins again; an `OffsetCommit` of another generation is refused. While
//! a node of an earlier release is in the cluster, the generation is the hash itself and commits are not checked. What
//! this node remembers of a member (its topics and generation) is only a cache: a heartbeat that reaches another node
//! gets `UNKNOWN_MEMBER_ID`, and the member joins again there.

use std::collections::HashMap;
use std::sync::Mutex;

use super::codec::{Reader, Result, Writer};

/// A topic a member subscribes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicRef {
    /// The name the Kafka client uses.
    pub name: String,
    /// The Taba topic it maps to.
    pub topic: String,
    pub id: String,
    pub partitions: u32,
}

/// What this node knows of a member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub topics: Vec<TopicRef>,
    pub view: i32,
    pub generation: i32,
    pub protocol: String,
}

/// The members known by this node, by group and member id.
#[derive(Debug, Default)]
pub struct Members {
    known: Mutex<HashMap<(String, String), Member>>,
}

impl Members {
    pub fn get(&self, group: &str, member: &str) -> Option<Member> {
        self.known
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(group.to_owned(), member.to_owned()))
            .cloned()
    }

    pub fn put(&self, group: &str, member: &str, value: Member) {
        self.known
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((group.to_owned(), member.to_owned()), value);
    }

    pub fn remove(&self, group: &str, member: &str) -> Option<Member> {
        self.known
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&(group.to_owned(), member.to_owned()))
    }

    /// The topics the members of `group` known here subscribe to (for an `OffsetFetch` of every topic).
    pub fn topics_of(&self, group: &str) -> Vec<TopicRef> {
        let known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        let mut topics: Vec<TopicRef> = known
            .iter()
            .filter(|((g, _), _)| g == group)
            .flat_map(|(_, m)| m.topics.iter().cloned())
            .collect();
        topics.sort_by(|a, b| a.name.cmp(&b.name));
        topics.dedup_by(|a, b| a.name == b.name);
        topics
    }
}

/// The assignors whose result the Taba share replaces: the ones of the Kafka clients, which only divide partitions.
const SHARED: [&str; 4] = ["range", "roundrobin", "sticky", "cooperative-sticky"];

/// Whether the Taba share stands in for this assignor.
pub fn shares(assignor: &str) -> bool {
    SHARED.contains(&assignor)
}

/// Every member of the views, sorted.
pub fn members(views: &[(TopicRef, Vec<String>)]) -> Vec<String> {
    let mut all: Vec<String> = views.iter().flat_map(|(_, m)| m.iter().cloned()).collect();
    all.sort();
    all.dedup();
    all
}

/// The view of a group: a hash (FNV-1a) of each topic's name, partition count and sorted live members, positive
/// and never `0` or `-1`.
pub fn view(views: &[(TopicRef, Vec<String>)]) -> i32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    };
    let mut sorted: Vec<&(TopicRef, Vec<String>)> = views.iter().collect();
    sorted.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    for (topic, members) in sorted {
        feed(topic.name.as_bytes());
        feed(&topic.partitions.to_be_bytes());
        for member in members {
            feed(&[0]);
            feed(member.as_bytes());
        }
        feed(&[1]);
    }
    let value = i32::try_from(hash & 0x7fff_ffff).unwrap_or(1);
    value.max(1)
}

/// The topics of a `ConsumerProtocolSubscription` (the metadata a consumer sends in `JoinGroup`, any version: the
/// version, the topics, then fields the gateway does not need).
pub fn subscription_topics(metadata: &[u8]) -> Result<Vec<String>> {
    let mut r = Reader::new(metadata);
    let _version = r.i16()?;
    r.array(false, |r| r.string(false))
}

/// A `ConsumerProtocolAssignment` v0: the partitions of each topic, no user data.
pub fn assignment(partitions: &[(String, Vec<u32>)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.i16(0);
    w.array(partitions, false, |w, (topic, list)| {
        w.string(topic, false);
        w.array(list, false, |w, p| {
            w.i32(i32::try_from(*p).unwrap_or(i32::MAX));
        });
    });
    w.nullable_bytes(None, false);
    w.buf
}
