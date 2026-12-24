//! What the coordinators know of the transactions, in one list for whoever operates the cluster (doc 55): the ones in
//! progress and the last ones that ended, wherever they came from (`GET /transactions`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Transactions, TxnCall, TxnReply, native, open};
use crate::core::error::TabaError;
use crate::core::id;

/// The port a transaction came through.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// `POST /transactions`.
    #[default]
    Native,
    /// The `tx` mode of the AMQP gateway.
    Amqp,
    /// A transactional producer of the Kafka gateway.
    Kafka,
}

impl Origin {
    pub fn is_native(&self) -> bool {
        *self == Self::Native
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Amqp => "amqp",
            Self::Kafka => "kafka",
        }
    }
}

/// Where a transaction is. The order is the one of the list: what is in progress comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// Kafka only: the others are one call, and nothing is open between two.
    Open,
    Committing,
    Aborting,
    Committed,
    Aborted,
}

impl Stage {
    pub fn in_progress(self) -> bool {
        matches!(self, Self::Open | Self::Committing | Self::Aborting)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Committing => "committing",
            Self::Aborting => "aborting",
            Self::Committed => "committed",
            Self::Aborted => "aborted",
        }
    }
}

/// One transaction of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// The `id` of a native transaction, or the `transactional.id` of a Kafka producer.
    pub id: String,
    pub origin: Origin,
    pub stage: Stage,
    pub since_ms: u64,
    /// Open only: when it is aborted if nobody ends it.
    pub expires_ms: Option<u64>,
    pub topics: Vec<String>,
    /// How many messages it settles and publishes; a Kafka producer does not say.
    pub settled: Option<usize>,
    pub published: Option<usize>,
    /// Aborted only: the code of the error of the item that did not pass.
    pub reason: Option<String>,
}

impl Summary {
    /// `None` while the producer has no transaction.
    fn of_producer(transactional_id: String, record: open::Record) -> Option<Self> {
        let stage = match record.state {
            open::State::Empty => return None,
            open::State::Open => Stage::Open,
            open::State::Committing => Stage::Committing,
            open::State::Aborting => Stage::Aborting,
            open::State::Committed => Stage::Committed,
            open::State::Aborted => Stage::Aborted,
        };
        let topics: BTreeSet<String> = record
            .partitions
            .into_iter()
            .map(|target| target.topic)
            .collect();
        Some(Self {
            id: transactional_id,
            origin: Origin::Kafka,
            stage,
            since_ms: record.since_ms,
            expires_ms: (stage == Stage::Open).then_some(record.due_ms),
            topics: topics.into_iter().collect(),
            settled: None,
            published: None,
            reason: None,
        })
    }

    fn of_native(id: String, record: &native::Record) -> Self {
        let since_ms = id::unix_millis_of(&id).unwrap_or(0);
        record.summary(id, since_ms)
    }
}

/// What is in progress first, the oldest on top (it is the one that may be stuck); then what ended, the newest on top.
pub(super) fn sort(found: &mut Vec<Summary>, limit: usize) {
    found.sort_by(|a, b| {
        let running = b.stage.in_progress().cmp(&a.stage.in_progress());
        let age = if a.stage.in_progress() {
            a.since_ms.cmp(&b.since_ms)
        } else {
            b.since_ms.cmp(&a.since_ms)
        };
        running.then(age).then_with(|| a.id.cmp(&b.id))
    });
    found.truncate(limit);
}

impl Transactions {
    /// The transactions in progress and the last ones that ended, at most `limit`, from every coordinator; an error when
    /// one did not answer.
    pub async fn recent(&self, limit: usize) -> Result<Vec<Summary>, TabaError> {
        if !self.streams.internal_in_use().await {
            return Ok(Vec::new());
        }
        let mut all = Vec::new();
        for reply in self
            .ask_all(|partitions| TxnCall::Recent { partitions, limit })
            .await?
        {
            match reply {
                TxnReply::Recent { found } => all.extend(found),
                _ => return Err(crate::engine::log::unexpected_reply()),
            }
        }
        sort(&mut all, limit);
        Ok(all)
    }

    pub(super) async fn recent_here(
        &self,
        partitions: &[u32],
        limit: usize,
    ) -> Result<Vec<Summary>, TabaError> {
        let mut found = Vec::new();
        let now = self.clock.now_millis();
        for partition in partitions {
            let native = self
                .log
                .newest::<native::Record>(*partition, native::PREFIX, limit, now)
                .await?;
            found.extend(native.into_iter().map(|(key, record)| {
                Summary::of_native(key[native::PREFIX.len()..].to_owned(), &record)
            }));
        }
        let producers = self.list_here(partitions).await?;
        found.extend(
            producers
                .into_iter()
                .filter_map(|(id, record)| Summary::of_producer(id, record)),
        );
        sort(&mut found, limit);
        Ok(found)
    }
}
