//! The consumer groups of a partition (STR-06, D293, D309), kept by its primary:
//!
//! - **Committed offsets**: per group, the offset it will start from (everything before it was processed). Moved by
//!   the ack (cumulative), written to `groups.json` in the partition folder every `stream.commit.interval` and sent to
//!   the replicas in the fetch. Every move takes the next [`OffsetsVersion`]: a replica copies the primary's offsets as
//!   they are (also when one goes back) and says which version it has, which is how the primary knows a quorum has a
//!   move; a new primary keeps, for each group, the newest among the members of the table.
//! - **Leases**: per group, the member that reads the partition now, the lease's generation (inside the
//!   `receiptToken`, so the ack of a member that lost the partition is `409 message.stale-receipt`) and the cursor
//!   (what was already delivered; only in memory: a lost cursor starts again from the committed offset).
//! - **Members** (only on the primary of partition 0, the one place every member of a group passes through): who asked
//!   for records lately. The partitions are divided by position in the sorted list of live members.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

/// The file with the committed offsets of a partition's groups.
pub const GROUPS_FILE: &str = "groups.json";
/// How often a replica writes down that a group of its primary is still there.
const SEEN_WRITE_MS: u64 = 60 * 60 * 1000;

/// When an offset was moved, in the order of the moves of a partition: the leader epoch, then a count inside it. Zero:
/// before the versions existed (a file or a node of an earlier release).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub struct OffsetsVersion {
    pub epoch: u32,
    pub seq: u64,
}

impl OffsetsVersion {
    fn is_zero(&self) -> bool {
        *self == Self::default()
    }

    fn next(self) -> Self {
        Self {
            seq: self.seq + 1,
            ..self
        }
    }
}

/// A group's committed offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Committed {
    pub offset: u64,
    /// When it was last moved (ms): a group with no lease and no commit for `stream.group.retention` is forgotten.
    pub at_ms: u64,
    /// The move that left it there.
    #[serde(default, skip_serializing_if = "OffsetsVersion::is_zero")]
    pub version: OffsetsVersion,
}

/// A group's committed offset between nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupOffset {
    pub group: String,
    pub offset: u64,
    pub version: OffsetsVersion,
}

/// A partition lent to a member of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub member: String,
    pub generation: u64,
    /// The next offset to deliver.
    pub cursor: u64,
    pub until: Instant,
}

#[derive(Debug, Default)]
pub struct Groups {
    committed: HashMap<String, Committed>,
    /// The last move of any group here.
    version: OffsetsVersion,
    /// The offsets are a copy of the primary's, which decides when a group is forgotten.
    copy: bool,
    dirty: bool,
    leases: HashMap<String, Lease>,
    members: HashMap<String, HashMap<String, Instant>>,
    generation: u64,
}

impl Groups {
    /// The committed offsets in `groups.json` of the partition folder; none when there is no file.
    pub fn load(dir: &Path) -> Self {
        let committed = std::fs::read(dir.join(GROUPS_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<HashMap<String, Committed>>(&bytes).ok())
            .unwrap_or_default();
        let version = committed
            .values()
            .map(|c| c.version)
            .max()
            .unwrap_or_default();
        Self {
            committed,
            version,
            ..Self::default()
        }
    }

    /// Writes `groups.json` (temporary file and rename).
    pub fn save(&mut self, dir: &Path) {
        if !dir.exists() {
            return;
        }
        let tmp = dir.join(format!("{GROUPS_FILE}.tmp"));
        let result = serde_json::to_vec(&self.committed)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, dir.join(GROUPS_FILE)));
        match result {
            Ok(()) => self.dirty = false,
            Err(e) => {
                tracing::warn!(error = %e, dir = %dir.display(), "could not write the groups' offsets")
            }
        }
    }

    pub fn save_if_dirty(&mut self, dir: &Path) {
        if self.dirty {
            self.save(dir);
        }
    }

    pub fn committed(&self, group: &str) -> Option<Committed> {
        self.committed.get(group).copied()
    }

    /// Whether no group has an offset here.
    pub fn is_empty(&self) -> bool {
        self.committed.is_empty()
    }

    /// The last move of any group here.
    pub fn version(&self) -> OffsetsVersion {
        self.version
    }

    fn moved(&mut self) -> OffsetsVersion {
        self.version = self.version.next();
        self.dirty = true;
        self.version
    }

    /// This node starts to lead the partition in `epoch`: its moves come after every one before, and the replicas copy
    /// what it has.
    pub fn lead(&mut self, epoch: u32) {
        let start = OffsetsVersion { epoch, seq: 0 };
        self.version = self.version.max(start).next();
        self.copy = false;
        for entry in self.committed.values_mut() {
            if entry.version.is_zero() {
                entry.version = self.version;
                self.dirty = true;
            }
        }
    }

    /// Every group's committed offset with its version (what goes to the nodes).
    pub fn versioned(&self) -> Vec<GroupOffset> {
        let mut out: Vec<GroupOffset> = self
            .committed
            .iter()
            .map(|(group, c)| GroupOffset {
                group: group.clone(),
                offset: c.offset,
                version: c.version,
            })
            .collect();
        out.sort_by(|a, b| a.group.cmp(&b.group));
        out
    }

    /// The primary's offsets at `version`, on a replica: they replace the ones here, unless they are older.
    pub fn adopt(&mut self, offsets: &[GroupOffset], version: OffsetsVersion, now_ms: u64) {
        if version < self.version {
            return;
        }
        self.committed = offsets
            .iter()
            .map(|o| {
                (
                    o.group.clone(),
                    Committed {
                        offset: o.offset,
                        at_ms: now_ms,
                        version: o.version,
                    },
                )
            })
            .collect();
        self.version = version;
        self.copy = true;
        self.dirty = true;
    }

    /// The offsets another member has, when this node takes the partition over: for each group the latest move stays
    /// (without versions, the offset furthest ahead).
    pub fn merge_versioned(&mut self, offsets: &[GroupOffset], now_ms: u64) {
        for o in offsets {
            if self
                .committed
                .get(&o.group)
                .is_none_or(|known| (known.version, known.offset) < (o.version, o.offset))
            {
                self.committed.insert(
                    o.group.clone(),
                    Committed {
                        offset: o.offset,
                        at_ms: now_ms,
                        version: o.version,
                    },
                );
                self.dirty = true;
            }
            self.version = self.version.max(o.version);
        }
    }

    /// Every group's committed offset (what goes to a replica of an earlier release).
    pub fn offsets_snapshot(&self) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = self
            .committed
            .iter()
            .map(|(g, c)| (g.clone(), c.offset))
            .collect();
        out.sort();
        out
    }

    /// Every group's committed offset with when it moved (what goes to the bucket).
    pub fn committed_all(&self) -> Vec<(String, Committed)> {
        let mut out: Vec<(String, Committed)> = self
            .committed
            .iter()
            .map(|(g, c)| (g.clone(), *c))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// The offsets read back from the bucket: for the groups this node does not know and, with `forward` (the
    /// partition here was behind the bucket), for those it knows at an earlier offset. They count as moved now, so a
    /// restore long after the stop does not forget them at once.
    pub fn restore(&mut self, offsets: &[(String, Committed)], forward: bool, now_ms: u64) {
        for (group, saved) in offsets {
            if self
                .committed
                .get(group)
                .is_none_or(|known| forward && known.offset < saved.offset)
            {
                let restored = Committed {
                    offset: saved.offset,
                    at_ms: now_ms,
                    version: OffsetsVersion::default(),
                };
                self.committed.insert(group.clone(), restored);
                self.dirty = true;
            }
        }
    }

    /// The offsets of a primary of an earlier release, on a replica: only forward. A group the primary still has is alive: it counts as seen
    /// now, so the replica does not forget it and, if it takes over, keeps it for a whole `stream.group.retention`.
    pub fn merge_offsets(&mut self, offsets: &[(String, u64)], now_ms: u64) {
        for (group, offset) in offsets {
            let entry = self.committed.entry(group.clone()).or_insert_with(|| {
                self.dirty = true;
                Committed {
                    offset: 0,
                    at_ms: now_ms,
                    version: OffsetsVersion::default(),
                }
            });
            // The time alone is not worth a write at every fetch: once an hour is enough.
            if *offset > entry.offset || now_ms.saturating_sub(entry.at_ms) >= SEEN_WRITE_MS {
                entry.offset = entry.offset.max(*offset);
                entry.at_ms = now_ms;
                self.dirty = true;
            }
        }
    }

    /// Moves a group's committed offset forward (an ack: cumulative, a smaller one is ignored). Returns whether it moved.
    pub fn commit(&mut self, group: &str, offset: u64, now_ms: u64) -> bool {
        if let Some(entry) = self.committed.get_mut(group) {
            entry.at_ms = now_ms;
            if offset <= entry.offset {
                return false;
            }
        }
        let version = self.moved();
        self.committed.insert(
            group.to_owned(),
            Committed {
                offset,
                at_ms: now_ms,
                version,
            },
        );
        true
    }

    /// Sets a group's offset (the reset of `PUT /topics/{topic}/offsets`), also backwards, and ends its lease.
    pub fn reset(&mut self, group: &str, offset: u64, now_ms: u64) {
        let version = self.moved();
        self.committed.insert(
            group.to_owned(),
            Committed {
                offset,
                at_ms: now_ms,
                version,
            },
        );
        self.leases.remove(group);
    }

    pub fn lease(&self, group: &str) -> Option<&Lease> {
        self.leases.get(group)
    }

    /// Whether `member` already has the partition.
    pub fn holds(&self, group: &str, member: &str, now: Instant) -> bool {
        self.leases
            .get(group)
            .is_some_and(|lease| lease.member == member && lease.until > now)
    }

    /// Renews the lease until `now + timeout`, if `generation` is still it.
    pub fn renew(&mut self, group: &str, generation: u64, timeout: Duration, now: Instant) -> bool {
        let current = self.is_current(group, generation, now);
        if current && let Some(lease) = self.leases.get_mut(group) {
            lease.until = lease.until.max(now + timeout);
        }
        current
    }

    /// Lends the partition to `member` (or renews its lease) until `now + timeout`. A lease of another member that
    /// has not expired is not taken: `Err` with it. A new lease starts its cursor at `start`.
    pub fn acquire(
        &mut self,
        group: &str,
        member: &str,
        timeout: Duration,
        now: Instant,
        start: u64,
    ) -> Result<&mut Lease, Lease> {
        let until = now + timeout;
        let expired_or_mine = self
            .leases
            .get(group)
            .is_none_or(|lease| lease.member == member || lease.until <= now);
        if !expired_or_mine {
            return Err(self.leases.get(group).cloned().expect("checked above"));
        }
        let renew = self
            .leases
            .get(group)
            .is_some_and(|lease| lease.member == member && lease.until > now);
        if !renew {
            self.generation += 1;
            self.leases.insert(
                group.to_owned(),
                Lease {
                    member: member.to_owned(),
                    generation: self.generation,
                    cursor: start,
                    until,
                },
            );
        }
        let lease = self.leases.get_mut(group).expect("inserted above");
        lease.until = until;
        Ok(lease)
    }

    /// Moves the cursor of the member's lease (what it was just given).
    pub fn set_cursor(&mut self, group: &str, member: &str, cursor: u64) {
        if let Some(lease) = self.leases.get_mut(group)
            && lease.member == member
        {
            lease.cursor = cursor;
        }
    }

    /// Whether `generation` is still the lease of `group` (an ack with an older one is stale).
    pub fn is_current(&self, group: &str, generation: u64, now: Instant) -> bool {
        self.leases
            .get(group)
            .is_some_and(|lease| lease.generation == generation && lease.until > now)
    }

    /// Gives the partition back (the member left or no longer has it in its share).
    pub fn release(&mut self, group: &str, member: &str) {
        if self
            .leases
            .get(group)
            .is_some_and(|lease| lease.member == member)
        {
            self.leases.remove(group);
        }
    }

    /// Registers a member's request (partition 0's primary) and returns the live members, sorted.
    pub fn heartbeat(
        &mut self,
        group: &str,
        member: &str,
        timeout: Duration,
        now: Instant,
    ) -> Vec<String> {
        let members = self.members.entry(group.to_owned()).or_default();
        members.insert(member.to_owned(), now + timeout);
        members.retain(|_, until| *until > now);
        let mut live: Vec<String> = members.keys().cloned().collect();
        live.sort();
        live
    }

    /// The live members of each group that has any, by group name, each list sorted.
    pub fn live_members(&self, now: Instant) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = self
            .members
            .iter()
            .map(|(group, members)| {
                let mut live: Vec<String> = members
                    .iter()
                    .filter(|(_, until)| **until > now)
                    .map(|(m, _)| m.clone())
                    .collect();
                live.sort();
                (group.clone(), live)
            })
            .filter(|(_, live)| !live.is_empty())
            .collect();
        out.sort();
        out
    }

    /// The member left the group.
    pub fn leave(&mut self, group: &str, member: &str) {
        if let Some(members) = self.members.get_mut(group) {
            members.remove(member);
        }
        self.release(group, member);
    }

    /// Forgets the groups with no lease, no member and no commit for `retention`. A copy of a primary's offsets waits
    /// for the primary to do it.
    pub fn expire(&mut self, now: Instant, now_ms: u64, retention: Duration) {
        if self.copy {
            return;
        }
        let retention_ms = u64::try_from(retention.as_millis()).unwrap_or(u64::MAX);
        let before = self.committed.len();
        let leases = &self.leases;
        let members = &self.members;
        self.committed.retain(|group, c| {
            leases.get(group).is_some_and(|l| l.until > now)
                || members
                    .get(group)
                    .is_some_and(|m| m.values().any(|until| *until > now))
                || now_ms.saturating_sub(c.at_ms) < retention_ms
        });
        if self.committed.len() != before {
            self.moved();
        }
    }

    /// The groups this partition knows (committed or leased).
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .committed
            .keys()
            .chain(self.leases.keys())
            .cloned()
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

/// The partitions of `member` when the live members, sorted, divide `partitions` by position: the member at index
/// `i` of `n` gets every partition `p` with `p % n == i`; a member not in the list gets none.
pub fn share(partitions: u32, members: &[String], member: &str) -> Vec<u32> {
    let Some(index) = members.iter().position(|m| m == member) else {
        return Vec::new();
    };
    let n = members.len() as u32;
    (0..partitions).filter(|p| p % n == index as u32).collect()
}
