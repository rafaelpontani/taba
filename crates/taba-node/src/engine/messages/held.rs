//! The messages a transaction **holds** (D378): between the decision and the ack nobody else may receive them. The hold
//! lives in the `receiptToken`, `txn:<transaction>:<receipt of the delivery>`, which is stored and replicated like any
//! other: an ack or a change with the consumer's receipt is refused as stale, and the format on disk is the same.
//!
//! A held message whose deadline passed is not delivered nor sent to the dead-letter: the owner sets it aside and asks
//! whoever coordinates the transaction ([`HeldJob`]). The `ttl` still applies.

use bytes::Bytes;

use super::{MessageInfo, Messages, Place, TopicState, lock, message_not_found};
use crate::core::error::TabaError;
use crate::storage::messages::MessageMeta;

const PREFIX: &str = "txn:";

/// The held receipt of a delivery.
pub fn held_token(transaction: &str, receipt: &str) -> String {
    format!("{PREFIX}{transaction}:{receipt}")
}

/// The transaction and the delivery's receipt inside a held one; `None` for any other receipt.
pub fn parts_of(token: &str) -> Option<(&str, &str)> {
    token.strip_prefix(PREFIX)?.split_once(':')
}

/// The receipt of the delivery, held or not.
pub fn receipt_of(token: &str) -> &str {
    parts_of(token).map_or(token, |(_, receipt)| receipt)
}

/// A held message set aside until its transaction says what happens to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldJob {
    pub topic: String,
    pub id: String,
    /// The held receipt.
    pub token: String,
}

impl Messages {
    /// Whether somebody already consumed the message: `404` when the log of excluded messages has it and the message is
    /// not here (D375).
    pub fn check_not_consumed(&self, topic: &str, id: &str) -> Result<(), TabaError> {
        if self.message_info(topic, id)?.is_none() && self.is_excluded(topic, id) {
            return Err(message_not_found());
        }
        Ok(())
    }

    /// The commit of a publication a transaction decided: nothing when somebody already consumed it.
    pub fn apply_publish_once(
        &self,
        topic: &str,
        meta: MessageMeta,
        body: Bytes,
    ) -> Result<(), TabaError> {
        self.publish_applied(topic, meta, body, false, true)
            .map(|_| ())
    }

    /// The commit of a hold: `token` takes the place of the receipt it has inside, and nothing else changes. Nothing on
    /// a copy that already consumed the message.
    pub fn apply_hold(&self, topic: &str, id: &str, token: &str) -> Result<(), TabaError> {
        let now = self.clock.now_millis();
        let state = self.state_of(topic);
        let mut state = lock(&state);
        let Some(info) = self.info_held(topic, &mut state, id)? else {
            drop(state);
            if self.consumed_on_the_copy(topic, id, token) {
                return Ok(());
            }
            return Err(message_not_found());
        };
        let MessageInfo { mut meta, owned } = info;
        let late = owned && meta.invisible_until_ms <= now;
        meta.receipt_token = Some(token.to_owned());
        let place = place_of(&state, id);
        self.save_meta(&mut state, topic, &meta, place)?;
        if late {
            self.set_aside(topic, &mut state, id, token, now);
            self.ready_changed(topic, &mut state);
        }
        Ok(())
    }

    /// The commit of giving a held message back: the receipt of the delivery is the message's again, with the deadline
    /// it had or `until_ms`. Nothing when the message is no longer held with `token`.
    pub fn apply_unhold(
        &self,
        topic: &str,
        id: &str,
        token: &str,
        until_ms: Option<u64>,
    ) -> Result<(), TabaError> {
        let now = self.clock.now_millis();
        let state = self.state_of(topic);
        let mut state = lock(&state);
        let Some(info) = self.info_held(topic, &mut state, id)? else {
            return Ok(());
        };
        if info.meta.receipt_token.as_deref() != Some(token) {
            return Ok(());
        }
        let until = until_ms.unwrap_or(info.meta.invisible_until_ms);
        let released = self.visibility_held(
            topic,
            &mut state,
            id,
            until,
            None,
            Some(receipt_of(token)),
            now,
        );
        self.ready_changed(topic, &mut state);
        drop(state);
        if released? {
            self.wake(topic, 1);
        }
        Ok(())
    }

    /// The held receipt of a message, or `None` when no transaction holds it.
    pub fn held_receipt(&self, topic: &str, id: &str) -> Result<Option<String>, TabaError> {
        Ok(self
            .message_info(topic, id)?
            .and_then(|info| info.meta.receipt_token)
            .filter(|token| parts_of(token).is_some()))
    }

    /// Takes a held message out of the ready ones and asks about its transaction, once.
    pub(super) fn set_aside(
        &self,
        topic: &str,
        state: &mut TopicState,
        id: &str,
        token: &str,
        now: u64,
    ) {
        let Some(hooks) = self.cluster.get() else {
            return;
        };
        self.know(topic, state, id);
        state.index.set_until(id, u64::MAX / 2, now);
        if state.held_asked.insert(id.to_owned()) {
            let _ = hooks.held.send(HeldJob {
                topic: topic.to_owned(),
                id: id.to_owned(),
                token: token.to_owned(),
            });
        }
    }

    /// The question about a held message ended (the message was settled, given back or is no longer this node's).
    pub fn held_done(&self, topic: &str, id: &str) {
        let state = self.state_of(topic);
        lock(&state).held_asked.remove(id);
    }

    /// Leaves in `ids` the messages no transaction holds; the held ones are set aside.
    pub(super) fn without_held(
        &self,
        topic: &str,
        state: &mut TopicState,
        ids: Vec<String>,
        now: u64,
    ) -> Vec<String> {
        ids.into_iter()
            .filter(|id| {
                let token = self
                    .info_held(topic, state, id)
                    .ok()
                    .flatten()
                    .and_then(|info| info.meta.receipt_token)
                    .filter(|token| parts_of(token).is_some());
                match token {
                    Some(token) => {
                        self.set_aside(topic, state, id, &token, now);
                        false
                    }
                    None => true,
                }
            })
            .collect()
    }
}

fn place_of(state: &TopicState, id: &str) -> Place {
    if state.memory.contains_key(id) {
        Place::Memory
    } else {
        Place::Disk
    }
}
