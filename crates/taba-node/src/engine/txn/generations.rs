//! The generation of each consumer group (D381): a number that goes up by one whenever the members (or what they
//! subscribe to) are not the ones of the last generation, kept in the [state log](super::log) under `g:<group>`. A member that left
//! and came back is in a later generation than the one it left, even with the same members: what it still has in hand
//! from before is refused.

use serde::{Deserialize, Serialize};

use super::log::Entry;
use crate::core::error::TabaError;

pub(super) const PREFIX: &str = "g:";

/// The last generation of a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Generation {
    pub generation: i32,
    /// What the members and their subscriptions were, as whoever computed it writes it.
    pub view: String,
    pub members: Vec<String>,
    /// When the generation started, or was last seen in use (ms).
    pub at_ms: u64,
    /// When it is forgotten, if nobody uses it until then.
    #[serde(default)]
    pub due_ms: Option<u64>,
}

impl Generation {
    /// The same generation, seen in use: `None` while the last time is recent enough not to be worth a write.
    fn seen(&self, now_ms: u64) -> Option<Self> {
        let life = self.due_ms?.saturating_sub(self.at_ms);
        (now_ms.saturating_sub(self.at_ms) > life / 7).then(|| Self {
            at_ms: now_ms,
            due_ms: Some(now_ms.saturating_add(life)),
            ..self.clone()
        })
    }
}

/// What a check of a member found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    Current,
    /// The group is in another generation.
    Illegal,
    /// The member is not in the group's last generation.
    Unknown,
}

pub(super) fn key(group: &str) -> String {
    format!("{PREFIX}{group}")
}

/// The generation of `view`: the last one when nothing changed, the next one otherwise.
pub(super) async fn enter(
    entry: &Entry<'_>,
    view: String,
    members: Vec<String>,
    now_ms: u64,
    expiration_ms: u64,
) -> Result<i32, TabaError> {
    let last: Option<Generation> = entry.get();
    if let Some(last) = &last
        && last.view == view
    {
        if let Some(seen) = last.seen(now_ms) {
            entry.put(Some(&seen)).await?;
        }
        return Ok(last.generation);
    }
    let generation = last.map_or(1, |l| l.generation.checked_add(1).unwrap_or(1));
    entry
        .put(Some(&Generation {
            generation,
            view,
            members,
            at_ms: now_ms,
            due_ms: Some(now_ms.saturating_add(expiration_ms)),
        }))
        .await?;
    Ok(generation)
}

/// Whether `member` is in the group's last generation and that is `generation`.
pub(super) async fn check(
    entry: &Entry<'_>,
    member: &str,
    generation: i32,
    now_ms: u64,
) -> Standing {
    match entry.get::<Generation>() {
        None => Standing::Unknown,
        Some(last) if !last.members.iter().any(|m| m == member) => Standing::Unknown,
        Some(last) if last.generation != generation => Standing::Illegal,
        Some(last) => {
            if let Some(seen) = last.seen(now_ms) {
                let _ = entry.put(Some(&seen)).await;
            }
            Standing::Current
        }
    }
}
