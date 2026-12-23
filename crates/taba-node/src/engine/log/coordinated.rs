//! Groups whose leader member divides the work (D367): Kafka's classic group protocol for the protocol types that are
//! not `consumer`, as Kafka Connect's workers (`connect`) and Schema Registry's leader election (`sr`) use it. The
//! stream engine does not read what the members say; it keeps who they are, elects the leader and hands each member
//! the assignment the leader computed.
//!
//! * **One node keeps a group, in memory:** the primary of partition 0 of the position the group's name gives (the
//!   gateway calls it with [`Streams::coordinate`]). When the ring moves it to another node, the new one does not know
//!   the members: their heartbeats get `UnknownMember` and they join again.
//! * **A join** registers the member with its protocols and their metadata until `session_ms` passes without a
//!   heartbeat. The live members, sorted, give the leader (the first), the protocol (the first of the leader's that
//!   every member has) and the **generation**: here a hash of the members, the protocol and their metadata, so a member
//!   whose metadata changed (a Connect worker that read a new configuration) starts a new one. The leader's answer
//!   carries every member with its metadata. The member does not see the hash: the coordinator gives each new one the
//!   next number (D381, [`Transactions::coordinate`](crate::engine::txn::Transactions)).
//! * **A sync** of the leader keeps its assignments for the generation; a follower waits for them (up to `wait_ms`)
//!   and gets its own. A sync, a heartbeat or a join of an older generation is `Rebalance`: the member joins again.
//!   A new generation forgets the assignments of the old one.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

/// What a member asks of its group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "op")]
pub enum CoordinateRequest {
    Join {
        group: String,
        member: String,
        protocol_type: String,
        /// Each protocol the member speaks, with its metadata, in its order of preference.
        protocols: Vec<Protocol>,
        session_ms: u64,
    },
    Sync {
        group: String,
        member: String,
        generation: i32,
        /// What the leader computed: each member and its assignment (empty from a follower).
        assignments: Vec<Assignment>,
        /// How long a follower waits for the leader's assignments.
        wait_ms: u64,
    },
    Heartbeat {
        group: String,
        member: String,
        generation: i32,
    },
    Leave {
        group: String,
        member: String,
    },
}

impl CoordinateRequest {
    pub fn group(&self) -> &str {
        match self {
            Self::Join { group, .. }
            | Self::Sync { group, .. }
            | Self::Heartbeat { group, .. }
            | Self::Leave { group, .. } => group,
        }
    }

    /// How long the call may wait on the node that keeps the group.
    pub fn wait(&self) -> Duration {
        match self {
            Self::Sync { wait_ms, .. } => Duration::from_millis(*wait_ms),
            _ => Duration::ZERO,
        }
    }
}

/// A protocol of a member and its metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Protocol {
    pub name: String,
    #[serde(with = "super::serde_bytes_base64")]
    pub metadata: Vec<u8>,
}

/// The assignment of one member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub member: String,
    #[serde(with = "super::serde_bytes_base64")]
    pub assignment: Vec<u8>,
}

/// The answer of the node that keeps the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
pub enum CoordinateReply {
    Joined {
        generation: i32,
        protocol: String,
        leader: String,
        /// Every member with the metadata of the chosen protocol, only in the leader's answer.
        members: Vec<Protocol>,
    },
    Synced {
        #[serde(with = "super::serde_bytes_base64")]
        assignment: Vec<u8>,
    },
    Done,
    /// The member is not in the group (it expired, left, or the group moved to another node).
    UnknownMember,
    /// The generation changed: the member joins again.
    Rebalance,
    /// The member's protocol type is not the group's, or no protocol is common to every member.
    InconsistentProtocol,
}

#[derive(Debug, Clone)]
struct MemberState {
    protocol_type: String,
    protocols: Vec<Protocol>,
    session: Duration,
    until: Instant,
}

#[derive(Debug, Default)]
struct GroupState {
    members: HashMap<String, MemberState>,
    /// The generation the assignments are for, and each member's.
    assigned: Option<(i32, HashMap<String, Vec<u8>>)>,
}

/// What a generation is: the leader, the protocol and the members with their metadata of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct View {
    generation: i32,
    leader: String,
    protocol: String,
    members: Vec<Protocol>,
}

impl GroupState {
    fn expire(&mut self, now: Instant) {
        self.members.retain(|_, m| m.until > now);
    }

    /// The current generation of the live members; `None` with no member or no common protocol.
    fn view(&self) -> Option<View> {
        let mut names: Vec<&String> = self.members.keys().collect();
        names.sort();
        let leader = (*names.first()?).clone();
        let protocol = self.members[&leader]
            .protocols
            .iter()
            .map(|p| p.name.clone())
            .find(|name| {
                self.members
                    .values()
                    .all(|m| m.protocols.iter().any(|p| &p.name == name))
            })?;
        let members: Vec<Protocol> = names
            .iter()
            .map(|name| Protocol {
                name: (*name).clone(),
                metadata: self.members[*name]
                    .protocols
                    .iter()
                    .find(|p| p.name == protocol)
                    .map(|p| p.metadata.clone())
                    .unwrap_or_default(),
            })
            .collect();
        Some(View {
            generation: generation(&protocol, &members),
            leader,
            protocol,
            members,
        })
    }

    /// The assignments of an older generation are forgotten.
    fn settle(&mut self) -> Option<View> {
        let view = self.view();
        let current = view.as_ref().map(|v| v.generation);
        if self.assigned.as_ref().map(|(g, _)| *g) != current {
            self.assigned = None;
        }
        view
    }
}

/// A hash (FNV-1a) of the protocol and each member with its metadata, positive and never `0`.
fn generation(protocol: &str, members: &[Protocol]) -> i32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    };
    feed(protocol.as_bytes());
    for member in members {
        feed(&[0]);
        feed(member.name.as_bytes());
        feed(&[1]);
        feed(&member.metadata);
    }
    i32::try_from(hash & 0x7fff_ffff).unwrap_or(1).max(1)
}

/// The groups this node keeps.
#[derive(Debug, Default)]
pub struct Coordinated {
    groups: Mutex<HashMap<String, GroupState>>,
    /// Woken when a leader hands in its assignments.
    assigned: tokio::sync::Notify,
}

impl Coordinated {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, GroupState>> {
        self.groups.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The members of the group, sorted.
    pub fn members(&self, group: &str) -> Vec<String> {
        let mut names: Vec<String> = self
            .lock()
            .get(group)
            .map(|state| state.members.keys().cloned().collect())
            .unwrap_or_default();
        names.sort();
        names
    }

    /// Runs one request at `now`; a follower's sync waits for the leader.
    pub async fn handle(&self, request: CoordinateRequest) -> CoordinateReply {
        match request {
            CoordinateRequest::Sync {
                group,
                member,
                generation,
                assignments,
                wait_ms,
            } => {
                let deadline = Instant::now() + Duration::from_millis(wait_ms);
                loop {
                    let waiting = self.assigned.notified();
                    if let Some(reply) =
                        self.sync(&group, &member, generation, &assignments, Instant::now())
                    {
                        return reply;
                    }
                    if tokio::time::timeout_at(deadline, waiting).await.is_err() {
                        // The leader did not hand in the assignments: the member joins again.
                        return CoordinateReply::Rebalance;
                    }
                }
            }
            other => self.handle_now(other, Instant::now()),
        }
    }

    /// Every request but a sync, at `now`.
    pub fn handle_now(&self, request: CoordinateRequest, now: Instant) -> CoordinateReply {
        match request {
            CoordinateRequest::Join {
                group,
                member,
                protocol_type,
                protocols,
                session_ms,
            } => self.join(&group, &member, protocol_type, protocols, session_ms, now),
            CoordinateRequest::Heartbeat {
                group,
                member,
                generation,
            } => {
                let mut groups = self.lock();
                let Some(state) = groups.get_mut(&group) else {
                    return CoordinateReply::UnknownMember;
                };
                state.expire(now);
                let Some(known) = state.members.get_mut(&member) else {
                    return CoordinateReply::UnknownMember;
                };
                known.until = now + known.session;
                match state.settle() {
                    Some(view) if view.generation == generation => CoordinateReply::Done,
                    _ => CoordinateReply::Rebalance,
                }
            }
            CoordinateRequest::Leave { group, member } => {
                let mut groups = self.lock();
                let left = groups
                    .get_mut(&group)
                    .and_then(|state| state.members.remove(&member));
                if groups.get(&group).is_some_and(|s| s.members.is_empty()) {
                    groups.remove(&group);
                }
                match left {
                    Some(_) => CoordinateReply::Done,
                    None => CoordinateReply::UnknownMember,
                }
            }
            CoordinateRequest::Sync {
                group,
                member,
                generation,
                assignments,
                ..
            } => self
                .sync(&group, &member, generation, &assignments, now)
                .unwrap_or(CoordinateReply::Rebalance),
        }
    }

    fn join(
        &self,
        group: &str,
        member: &str,
        protocol_type: String,
        protocols: Vec<Protocol>,
        session_ms: u64,
        now: Instant,
    ) -> CoordinateReply {
        let mut groups = self.lock();
        let state = groups.entry(group.to_owned()).or_default();
        state.expire(now);
        if state
            .members
            .iter()
            .any(|(name, m)| name != member && m.protocol_type != protocol_type)
        {
            return CoordinateReply::InconsistentProtocol;
        }
        let session = Duration::from_millis(session_ms.max(1));
        state.members.insert(
            member.to_owned(),
            MemberState {
                protocol_type,
                protocols,
                session,
                until: now + session,
            },
        );
        let Some(view) = state.settle() else {
            state.members.remove(member);
            return CoordinateReply::InconsistentProtocol;
        };
        let members = if view.leader == member {
            view.members
        } else {
            Vec::new()
        };
        CoordinateReply::Joined {
            generation: view.generation,
            protocol: view.protocol,
            leader: view.leader,
            members,
        }
    }

    /// `None` while a follower waits for the leader's assignments.
    fn sync(
        &self,
        group: &str,
        member: &str,
        generation: i32,
        assignments: &[Assignment],
        now: Instant,
    ) -> Option<CoordinateReply> {
        let mut groups = self.lock();
        let Some(state) = groups.get_mut(group) else {
            return Some(CoordinateReply::UnknownMember);
        };
        state.expire(now);
        let Some(known) = state.members.get_mut(member) else {
            return Some(CoordinateReply::UnknownMember);
        };
        known.until = now + known.session;
        let view = match state.settle() {
            Some(view) if view.generation == generation => view,
            _ => return Some(CoordinateReply::Rebalance),
        };
        if view.leader == member {
            let all: HashMap<String, Vec<u8>> = assignments
                .iter()
                .map(|a| (a.member.clone(), a.assignment.clone()))
                .collect();
            state.assigned = Some((generation, all));
            self.assigned.notify_waiters();
        }
        let (_, all) = state.assigned.as_ref()?;
        Some(CoordinateReply::Synced {
            assignment: all.get(member).cloned().unwrap_or_default(),
        })
    }
}
