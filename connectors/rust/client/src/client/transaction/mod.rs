//! Transactions (doc 55): messages to acknowledge and messages to publish that take effect **all or none**, in one call.
//!
//! A [`Transaction`] lives only in memory until [`Transaction::commit`]: a process that stops before it left nothing
//! behind. It is born with its `id`, so a commit that got no answer is sent again, by the connector or by the caller,
//! and is applied once.
//!
//! ```no_run
//! # fn main() -> Result<(), taba_client::Error> {
//! # let client = taba_client::Client::new(taba_client::Config::new("http://localhost:8080"))?;
//! # let options = taba_client::ConsumeOptions::default();
//! for message in client.consume("orders", &options)? {
//!     let mut tx = client.transaction();
//!     tx.ack("orders", &message);
//!     tx.publish("invoices", &taba_client::BatchMessage::new("{\"order\":42}"));
//!     tx.commit()?;
//! }
//! # Ok(())
//! # }
//! ```

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::stream::{Record, StreamMessage};
use super::{bad_response, segment, BatchMessage, Call, Client, Error, Message};
use crate::json::{self, Fields};

/// What became of a transaction that was not refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus {
    /// Committed and applied.
    Committed,
    /// Committed, and still being applied by the server, which goes on by itself. Not an error.
    Committing,
    /// Nothing of it was applied. Only [`Client::transaction_status`] answers it: a commit fails with
    /// `transaction.aborted`.
    Aborted,
}

/// Where a publication of the transaction went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionItem {
    pub topic: String,
    /// The message `id` (queues; on a FIFO queue or a stream, once it was applied).
    pub id: Option<String>,
    /// FIFO queue only.
    pub duplicate: Option<bool>,
    /// Stream only.
    pub partition: Option<u32>,
    /// Stream only, once it was applied.
    pub offset: Option<u64>,
    /// Distributor only: one per queue and stream the message reached.
    pub deliveries: Vec<TransactionItem>,
}

impl TransactionItem {
    fn parse_all(raw: Option<&str>) -> Result<Vec<Self>, Error> {
        json::array_items(raw.unwrap_or("[]"))
            .map_err(|e| bad_response("results", e))?
            .into_iter()
            .map(|item| {
                let f = Fields::parse(item).map_err(|e| bad_response("results", e))?;
                Ok(Self {
                    topic: f.string("topic").unwrap_or_default(),
                    id: f.string("id"),
                    duplicate: f.boolean("duplicate"),
                    partition: f.unsigned("partition").and_then(|p| u32::try_from(p).ok()),
                    offset: f.unsigned("offset"),
                    deliveries: Self::parse_all(f.raw("deliveries"))?,
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionResult {
    pub id: String,
    pub status: TransactionStatus,
    /// One per publication, in the order they were added.
    pub results: Vec<TransactionItem>,
    pub raw: String,
}

impl TransactionResult {
    fn parse(raw: &str) -> Result<Self, Error> {
        let f = Fields::parse(raw).map_err(|e| bad_response("transaction", e))?;
        Ok(Self {
            id: f.string("id").unwrap_or_default(),
            status: match f.string("status").as_deref() {
                Some("committed") => TransactionStatus::Committed,
                Some("aborted") => TransactionStatus::Aborted,
                _ => TransactionStatus::Committing,
            },
            results: TransactionItem::parse_all(f.raw("results"))?,
            raw: raw.to_owned(),
        })
    }
}

/// Where a consumer group goes on: the furthest record of each partition.
struct Position {
    topic: String,
    group: String,
    partition: u32,
    offset: u64,
    receipt: String,
}

/// A transaction being put together: see the module.
pub struct Transaction<'a> {
    client: &'a Client,
    id: String,
    settle: Vec<String>,
    publish: Vec<String>,
    offsets: Vec<Position>,
}

impl<'a> Transaction<'a> {
    fn new(client: &'a Client) -> Self {
        Self {
            client,
            id: new_id(),
            settle: Vec::new(),
            publish: Vec::new(),
            offsets: Vec::new(),
        }
    }

    /// GUID v7. The server remembers what became of it for `transactions.retention` (1 h).
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_empty(&self) -> bool {
        self.settle.is_empty() && self.publish.is_empty() && self.offsets.is_empty()
    }

    /// The message leaves the queue.
    pub fn ack(&mut self, topic: &str, message: &Message) -> &mut Self {
        self.settle(topic, message, "ack")
    }

    /// The message goes back to the queue, ready at once.
    pub fn release(&mut self, topic: &str, message: &Message) -> &mut Self {
        self.settle(topic, message, "release")
    }

    /// The message goes to the queue's dead-letter. Not on a FIFO queue.
    pub fn dead_letter(&mut self, topic: &str, message: &Message) -> &mut Self {
        self.settle(topic, message, "deadLetter")
    }

    fn settle(&mut self, topic: &str, message: &Message, action: &str) -> &mut Self {
        self.settle.push(format!(
            "{{\"topic\":{},\"id\":{},\"receiptToken\":{},\"action\":\"{action}\"}}",
            json::quote(topic),
            json::quote(&message.id),
            json::quote(&message.receipt_token)
        ));
        self
    }

    /// Publishes on a queue, a FIFO queue or a distributor.
    pub fn publish(&mut self, topic: &str, message: &BatchMessage) -> &mut Self {
        self.push(topic, message.to_json())
    }

    pub fn publish_json(&mut self, topic: &str, json_text: &str) -> &mut Self {
        self.publish(topic, &BatchMessage::new(json_text))
    }

    pub fn publish_text(&mut self, topic: &str, text: &str) -> &mut Self {
        self.publish(topic, &BatchMessage::text(text))
    }

    /// Publishes a record on a stream.
    pub fn publish_record(&mut self, topic: &str, record: &Record) -> &mut Self {
        self.push(topic, record.to_json())
    }

    /// Serializes `value` to JSON now: what changes in it later does not change the message.
    #[cfg(feature = "serde")]
    pub fn publish_object<T: serde::Serialize>(
        &mut self,
        topic: &str,
        value: &T,
    ) -> Result<&mut Self, Error> {
        let json = serde_json::to_vec(value)
            .map_err(|e| Error::client("client.invalid-request", format!("object: {e}")))?;
        Ok(self.publish(topic, &BatchMessage::new(json)))
    }

    fn push(&mut self, topic: &str, item: String) -> &mut Self {
        self.publish
            .push(format!("{{\"topic\":{},{}", json::quote(topic), &item[1..]));
        self
    }

    /// Moves `consumer_group` past `record`, which it read, in the partition of the record. Of several records of one
    /// partition, the furthest counts.
    pub fn commit_offset(
        &mut self,
        topic: &str,
        consumer_group: &str,
        record: &StreamMessage,
    ) -> &mut Self {
        let next = Position {
            topic: topic.to_owned(),
            group: consumer_group.to_owned(),
            partition: record.partition,
            offset: record.offset + 1,
            receipt: record.receipt_token.clone().unwrap_or_default(),
        };
        let same = self.offsets.iter_mut().find(|p| {
            p.topic == next.topic && p.group == next.group && p.partition == next.partition
        });
        match same {
            Some(known) if known.offset < next.offset => *known = next,
            Some(_) => {}
            None => self.offsets.push(next),
        }
        self
    }

    fn to_json(&self) -> String {
        let offsets: Vec<String> = self
            .offsets
            .iter()
            .map(|p| {
                format!(
                    "{{\"topic\":{},\"partition\":{},\"consumerGroup\":{},\"receiptToken\":{},\"offset\":{}}}",
                    json::quote(&p.topic),
                    p.partition,
                    json::quote(&p.group),
                    json::quote(&p.receipt),
                    p.offset
                )
            })
            .collect();
        format!(
            "{{\"id\":\"{}\",\"settle\":[{}],\"publish\":[{}],\"offsets\":[{}]}}",
            self.id,
            self.settle.join(","),
            self.publish.join(","),
            offsets.join(",")
        )
    }

    /// `POST /transactions`. A `503`, a `502`, a `504` and a failure of the network are retried with the same `id`, up to
    /// `max_attempts`, and calling it again after an error is safe while the server remembers the `id`.
    /// `409 transaction.aborted` says that nothing was applied: a message was no longer this consumer's.
    pub fn commit(&self) -> Result<TransactionResult, Error> {
        let mut call = Call::new("POST", "/transactions").json_body(self.to_json());
        call.retry_gateway = true;
        let max = self.client.config.max_attempts.max(1);
        let mut attempt = 1;
        loop {
            match self.client.call(&call) {
                // The answer was lost after the request went out: only the same `id` makes sending it again safe.
                Err(e)
                    if attempt < max
                        && matches!(e.code.as_str(), "client.network" | "client.timeout") =>
                {
                    (self.client.sleeper)(Duration::from_secs(1 << (attempt - 1).min(6)));
                    attempt += 1;
                }
                reply => return TransactionResult::parse(&reply?.text()),
            }
        }
    }
}

impl Client {
    /// A transaction to put together and commit: see [`Transaction`].
    pub fn transaction(&self) -> Transaction<'_> {
        Transaction::new(self)
    }

    /// `GET /transactions/{id}`: what became of a transaction this token sent.
    pub fn transaction_status(&self, id: &str) -> Result<TransactionResult, Error> {
        let call = Call::new("GET", format!("/transactions/{}", segment(id)));
        TransactionResult::parse(&self.call(&call)?.text())
    }
}

/// A GUID v7: the instant, and 74 bits of the random keys of the standard library's hash maps.
fn new_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let random = || {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(ms);
        hasher.finish()
    };
    let (a, b) = (random(), random());
    format!(
        "{:08x}-{:04x}-7{:03x}-{:04x}-{:012x}",
        ms >> 16,
        ms & 0xffff,
        a & 0xfff,
        0x8000 | ((a >> 16) & 0x3fff),
        b & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests;
