//! The deliveries in flight of a connection (doc 39, "Delivery session"): each delivery has a local number (the
//! `delivery_tag` of an AMQP channel, the packet id of MQTT) that points to the queue, the message `id` and its
//! `receiptToken`. The protocol settles them in batches through the client API: ack, give back (visibility `0`),
//! renew the visibility while the application works, or send to the dead-letter now.

use std::collections::BTreeMap;

use axum::http::Method;
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::gateway::backend::{Backend, Caller, Failure};

/// One delivery the client has not settled yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InFlight {
    pub topic: String,
    pub id: String,
    pub receipt: String,
    /// When it was handed to the client (the consumer timeout counts from here).
    pub since: Instant,
    /// The subscription of the stream session it came from; `None` for a single get.
    pub subscription: Option<u64>,
}

/// The deliveries of one channel or session, by their local number, which only grows.
#[derive(Debug, Default)]
pub struct Deliveries {
    items: BTreeMap<u64, InFlight>,
    last: u64,
}

impl Deliveries {
    /// Records a delivery and returns its number (1, 2, 3...).
    pub fn add(&mut self, delivery: InFlight) -> u64 {
        self.last += 1;
        self.items.insert(self.last, delivery);
        self.last
    }

    /// The next number, without using it (for a delivery that is settled at once).
    pub fn next_number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    pub fn contains(&self, number: u64) -> bool {
        self.items.contains_key(&number)
    }

    pub fn take(&mut self, number: u64) -> Option<InFlight> {
        self.items.remove(&number)
    }

    /// Every delivery up to `number`, included (the `multiple` of AMQP).
    pub fn take_up_to(&mut self, number: u64) -> Vec<InFlight> {
        self.take_numbered(number)
            .into_iter()
            .map(|(_, delivery)| delivery)
            .collect()
    }

    /// [`Self::take_up_to`] with the number of each one, for [`Self::put_back`].
    pub fn take_numbered(&mut self, last: u64) -> Vec<(u64, InFlight)> {
        let rest = match last.checked_add(1) {
            Some(next) => self.items.split_off(&next),
            None => BTreeMap::new(),
        };
        std::mem::replace(&mut self.items, rest)
            .into_iter()
            .collect()
    }

    /// A delivery that was taken is in flight again, with the number it had.
    pub fn put_back(&mut self, number: u64, delivery: InFlight) {
        self.items.insert(number, delivery);
    }

    pub fn take_all(&mut self) -> Vec<InFlight> {
        std::mem::take(&mut self.items).into_values().collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &InFlight> {
        self.items.values()
    }

    /// The oldest delivery, for the consumer timeout.
    pub fn oldest(&self) -> Option<Instant> {
        self.items.values().map(|d| d.since).min()
    }
}

/// What to do with a set of deliveries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    Ack,
    /// Back to the queue now (visibility `0`): a requeue, a cancelled consumer, a closed channel.
    Release,
    /// The visibility again, in seconds from now, while the client still works on them.
    Renew(u64),
    /// To the queue's dead-letter now, with the reason (`rejected`).
    DeadLetter(&'static str),
}

/// The largest batch of one call (`api.batch.max-messages` default).
const BATCH: usize = 1000;

/// Settles the deliveries, one batch call per queue (and per thousand). The items each answer on their own; one that
/// fails (a receipt that went stale because the visibility ended) does not stop the others. Only a failure of a
/// whole call is returned.
pub async fn settle<'a>(
    backend: &Backend,
    caller: &Caller,
    deliveries: impl IntoIterator<Item = &'a InFlight>,
    how: Settle,
) -> Result<(), Failure> {
    let mut by_topic: BTreeMap<&str, Vec<&InFlight>> = BTreeMap::new();
    for d in deliveries {
        by_topic.entry(d.topic.as_str()).or_default().push(d);
    }
    for (topic, items) in by_topic {
        for chunk in items.chunks(BATCH) {
            let (path, body) = request(topic, chunk, how);
            let reply = backend
                .json(caller, Method::POST, &path, Some(&body))
                .await?;
            if !reply.is_success() {
                return Err(reply.failure());
            }
        }
    }
    Ok(())
}

fn request(topic: &str, items: &[&InFlight], how: Settle) -> (String, Value) {
    let item = |d: &&InFlight| json!({ "id": d.id, "receiptToken": d.receipt });
    match how {
        Settle::Ack => (
            format!("/topics/{topic}/messages/ack"),
            json!({ "messages": items.iter().map(item).collect::<Vec<_>>() }),
        ),
        Settle::Release | Settle::Renew(_) => {
            let seconds = match how {
                Settle::Renew(s) => s,
                _ => 0,
            };
            (
                format!("/topics/{topic}/messages/visibility"),
                json!({ "messages": items.iter().map(|d| json!({
                    "id": d.id, "receiptToken": d.receipt, "visibilityTimeout": seconds
                })).collect::<Vec<_>>() }),
            )
        }
        Settle::DeadLetter(reason) => (
            format!("/topics/{topic}/messages/dead-letter"),
            json!({ "messages": items.iter().map(item).collect::<Vec<_>>(), "reason": reason }),
        ),
    }
}

#[cfg(test)]
mod tests;
