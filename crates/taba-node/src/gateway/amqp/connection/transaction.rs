//! The transactions of a channel (doc 39, "AMQP transactions"): after `tx.select`, what the channel publishes and
//! acknowledges is kept here, and `tx.commit` sends all of it as **one transaction of the client API** (doc 55). All of
//! it takes effect or none does, which is more than RabbitMQ promises. `tx.commit-ok` goes out once it was applied.
//!
//! A publication to a queue that does not exist, and the acknowledgement of a message whose queue was deleted, have no
//! effect in RabbitMQ and do not fail the transaction: they are left out of it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use axum::http::Method;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{Conn, Queued, from_stream, out, send, send_content, send_method};
use crate::core::id;
use crate::engine::txn::summary::Origin;
use crate::gateway::amqp::codec::{FRAME_HEARTBEAT, Frame, Writer};
use crate::gateway::amqp::resources::{Api, Names, transaction_item};
use crate::gateway::amqp::{Amqp, AmqpError, code};
use crate::gateway::backend::{Call, Caller, Failure, GatewayCall, Reply};
use crate::gateway::connection::session::InFlight;

/// The pause between two calls about the same transaction, doubled up to the last one.
const AGAIN: (Duration, Duration) = (Duration::from_millis(50), Duration::from_secs(1));
/// How many times a transaction is sent again because a queue or an exchange of it was deleted meanwhile.
const GONE_MAX: usize = 5;

/// What the channel did since `tx.select` or the end of the last transaction.
#[derive(Default)]
pub(super) struct Transaction {
    publish: Vec<Publication>,
    bytes: u64,
    /// By delivery tag: a rollback gives them back to the channel, where they can be acknowledged again.
    settle: Vec<(u64, Settlement)>,
}

impl Transaction {
    /// The deliveries acknowledged in it, which are still the channel's until the commit.
    pub(super) fn deliveries(&self) -> impl Iterator<Item = &InFlight> {
        self.settle.iter().map(|(_, s)| &s.item)
    }
}

struct Publication {
    /// The AMQP exchange (empty: straight to a queue) and the topic it goes to.
    exchange: String,
    topic: String,
    /// `ch` and `seq` mean nothing here: a transactional channel has no confirms.
    message: Queued,
}

#[derive(Clone)]
struct Settlement {
    item: InFlight,
    action: &'static str,
}

/// A publication as the commit sends it.
struct Item {
    exchange: String,
    topic: String,
    json: Vec<u8>,
}

fn not_transactional() -> AmqpError {
    AmqpError::channel(
        code::PRECONDITION_FAILED,
        "PRECONDITION_FAILED - channel is not transactional",
    )
}

impl Conn {
    pub(super) async fn tx_select(&mut self, ch: u16) -> Result<(), AmqpError> {
        if let Some(channel) = self.channels.get_mut(&ch) {
            if channel.confirm {
                return Err(AmqpError::channel(
                    code::PRECONDITION_FAILED,
                    "PRECONDITION_FAILED - cannot switch from confirm to tx mode",
                ));
            }
            channel.transaction.get_or_insert_default();
        }
        send_method(&mut self.out, ch, Writer::method(90, 11)).await;
        Ok(())
    }

    pub(super) fn is_transactional(&self, ch: u16) -> bool {
        self.channels
            .get(&ch)
            .is_some_and(|c| c.transaction.is_some())
    }

    /// One more operation: refused where the transaction passes the limits of the client API, instead of at its commit.
    fn within_limits(&self, transaction: &Transaction) -> Result<(), AmqpError> {
        let rules = &self.amqp.settings.transactions;
        if transaction.publish.len() + transaction.settle.len() > rules.max_operations {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - a transaction has at most {} operations (transactions.max-operations)",
                    rules.max_operations
                ),
            ));
        }
        if transaction.bytes > rules.max_bytes {
            return Err(AmqpError::channel(
                code::PRECONDITION_FAILED,
                &format!(
                    "PRECONDITION_FAILED - the bodies of a transaction have at most {} bytes together (transactions.max-bytes)",
                    rules.max_bytes
                ),
            ));
        }
        Ok(())
    }

    /// Keeps a publication for the commit. The exchange was already found; the token is checked now, because the errors
    /// of a publication show at once.
    pub(super) fn tx_publish(
        &mut self,
        ch: u16,
        exchange: String,
        topic: String,
        message: Queued,
    ) -> Result<(), AmqpError> {
        if !self.identity.may_publish(&topic) {
            return Err(AmqpError::channel(
                code::ACCESS_REFUSED,
                &format!("ACCESS_REFUSED - the token may not publish to '{topic}'"),
            ));
        }
        if let Some(t) = self
            .channels
            .get_mut(&ch)
            .and_then(|c| c.transaction.as_mut())
        {
            t.bytes += message.out.stored.body.len() as u64;
            t.publish.push(Publication {
                exchange,
                topic,
                message,
            });
        }
        self.check_limits(ch)
    }

    fn check_limits(&self, ch: u16) -> Result<(), AmqpError> {
        self.channels
            .get(&ch)
            .and_then(|c| c.transaction.as_ref())
            .map_or(Ok(()), |t| self.within_limits(t))
    }

    /// Keeps an acknowledgement for the commit: `None` is an ack, and a refusal says whether the message goes back to its
    /// queue. A delivery of a stream has nothing to settle: its credit comes back now, as in any channel.
    pub(super) async fn tx_settle(
        &mut self,
        ch: u16,
        tag: u64,
        multiple: bool,
        requeue: Option<bool>,
    ) -> Result<(), AmqpError> {
        let mut settled = Vec::new();
        for (number, item) in self.take_numbered(ch, tag, multiple)? {
            if from_stream(&item) {
                if let Some(sub) = item.subscription {
                    self.give_credit(sub, 1);
                }
                continue;
            }
            let action = match requeue {
                None => "ack",
                Some(true) => "release",
                Some(false) if self.alias_of(&item.topic).await => "deadLetter",
                Some(false) => "ack",
            };
            settled.push((number, Settlement { item, action }));
        }
        if let Some(t) = self
            .channels
            .get_mut(&ch)
            .and_then(|c| c.transaction.as_mut())
        {
            t.settle.extend(settled);
        }
        self.check_limits(ch)
    }

    /// Drops what the transaction published; what it acknowledged is the channel's again, with the same tags.
    pub(super) async fn tx_rollback(&mut self, ch: u16) -> Result<(), AmqpError> {
        if let Some(channel) = self.channels.get_mut(&ch) {
            let transaction = channel.transaction.as_mut().ok_or_else(not_transactional)?;
            for (number, settled) in std::mem::take(transaction).settle {
                channel.deliveries.put_back(number, settled.item);
            }
        }
        send_method(&mut self.out, ch, Writer::method(90, 31)).await;
        Ok(())
    }

    pub(super) async fn tx_commit(&mut self, ch: u16) -> Result<(), AmqpError> {
        let transaction = self
            .channels
            .get(&ch)
            .and_then(|c| c.transaction.as_ref())
            .ok_or_else(not_transactional)?;
        // What was acknowledged stays in the channel meanwhile: it goes on being renewed, and back to its queue if the
        // commit fails.
        let commit = Commit {
            amqp: self.amqp.clone(),
            caller: self.caller.clone(),
            names: self.names.clone(),
            publish: transaction
                .publish
                .iter()
                .map(|p| Item {
                    exchange: p.exchange.clone(),
                    topic: p.topic.clone(),
                    json: transaction_item(&p.topic, !p.exchange.is_empty(), &p.message.out),
                })
                .collect(),
            settle: transaction.settle.iter().map(|(_, s)| s.clone()).collect(),
        };
        let routed = match self.while_alive(tokio::spawn(commit.run())).await {
            Ok(routed) => routed,
            Err(e) => {
                if e.code == code::NOT_FOUND {
                    self.exchanges.clear();
                }
                return Err(e);
            }
        };
        let Some(channel) = self.channels.get_mut(&ch) else {
            return Ok(());
        };
        let Some(transaction) = channel.transaction.as_mut() else {
            return Ok(());
        };
        let done = std::mem::take(transaction);
        let open = !channel.closing;
        for (_, settled) in done.settle {
            if let Some(sub) = settled.item.subscription {
                self.give_credit(sub, 1);
            }
        }
        if !open {
            return Ok(());
        }
        for (publication, routed) in done.publish.into_iter().zip(routed) {
            let message = publication.message;
            if routed || !message.mandatory {
                continue;
            }
            let method = out::basic_return(
                code::NO_ROUTE,
                "NO_ROUTE",
                &publication.exchange,
                &message.out.routing_key,
            );
            send_content(
                &mut self.out,
                ch,
                self.frame_max,
                method,
                message.properties,
                &message.body,
            )
            .await;
        }
        send_method(&mut self.out, ch, Writer::method(90, 21)).await;
        Ok(())
    }

    /// Waits for the commit without leaving the client in silence: it may take as long as the cluster takes to have a
    /// quorum again. The heartbeats go out and the deliveries of every channel are renewed.
    async fn while_alive(
        &mut self,
        mut commit: tokio::task::JoinHandle<Result<Vec<bool>, AmqpError>>,
    ) -> Result<Vec<bool>, AmqpError> {
        let every = |d: Duration| tokio::time::interval_at(Instant::now() + d, d);
        let mut beat = every(self.heartbeat.unwrap_or(Duration::from_secs(3600)));
        let mut renew = every((self.amqp.settings.visibility / 3).max(Duration::from_secs(1)));
        let result = loop {
            tokio::select! {
                done = &mut commit => break done,
                _ = beat.tick() => {
                    let frame = Frame { kind: FRAME_HEARTBEAT, channel: 0, payload: Vec::new() };
                    send(&mut self.out, frame).await;
                    let _ = tokio::io::AsyncWriteExt::flush(&mut self.out).await;
                }
                _ = renew.tick() => {
                    let _ = self.on_renew().await;
                }
            }
        };
        // Nothing was read meanwhile: the client is not the one that was silent.
        self.last_read = Instant::now();
        result.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "the commit of an AMQP transaction was lost");
            Err(undetermined())
        })
    }
}

/// The answer when nobody can say whether the transaction committed.
fn undetermined() -> AmqpError {
    AmqpError::connection(
        code::INTERNAL_ERROR,
        "INTERNAL_ERROR - the outcome of the transaction is not known",
    )
}

/// The commit, in a task of its own: a connection that closes in the middle does not stop it.
struct Commit {
    amqp: Arc<Amqp>,
    caller: Caller,
    names: Names,
    publish: Vec<Item>,
    settle: Vec<Settlement>,
}

impl Commit {
    /// Whether each publication reached a queue.
    async fn run(self) -> Result<Vec<bool>, AmqpError> {
        let deadline = Instant::now() + self.amqp.settings.transactions.timeout_default;
        let mut gone: HashSet<String> = HashSet::new();
        for _ in 0..GONE_MAX {
            let sent: Vec<usize> = (0..self.publish.len())
                .filter(|n| !gone.contains(&self.publish[*n].topic))
                .collect();
            let Some(body) = self.body(&sent, &gone) else {
                return Ok(vec![false; self.publish.len()]);
            };
            let reply = self.decide(&body, deadline).await?;
            if reply.is_success() {
                return Ok(self.routed(&sent, &reply.json()));
            }
            if reply.status != 404 || !self.find_gone(&mut gone).await? {
                return Err(refused(reply.failure()));
            }
        }
        Err(AmqpError::channel(
            code::RESOURCE_ERROR,
            "RESOURCE_ERROR - the queues of the transaction keep changing",
        ))
    }

    /// The request, or `None` when there is nothing to do.
    fn body(&self, sent: &[usize], gone: &HashSet<String>) -> Option<(String, Vec<u8>)> {
        let settle: Vec<Value> = self
            .settle
            .iter()
            .filter(|s| !gone.contains(&s.item.topic))
            .map(|s| {
                json!({
                    "topic": s.item.topic, "id": s.item.id, "receiptToken": s.item.receipt, "action": s.action
                })
            })
            .collect();
        if sent.is_empty() && settle.is_empty() {
            return None;
        }
        let id = id::new_at(self.amqp.source.now_millis());
        let mut body = format!(
            "{{\"id\":\"{id}\",\"settle\":{},\"publish\":[",
            Value::from(settle)
        )
        .into_bytes();
        for (n, item) in sent.iter().enumerate() {
            if n > 0 {
                body.push(b',');
            }
            body.extend_from_slice(&self.publish[*item].json);
        }
        body.extend_from_slice(b"]}");
        Some((id, body))
    }

    /// Sends the transaction until it is applied or refused. What was decided is never sent with another `id`.
    async fn decide(
        &self,
        (id, body): &(String, Vec<u8>),
        deadline: Instant,
    ) -> Result<Reply, AmqpError> {
        let mut pause = AGAIN.0;
        let mut decided = false;
        loop {
            let reply = if decided {
                let path = format!("/transactions/{id}");
                self.amqp
                    .backend
                    .json(&self.caller, Method::GET, &path, None)
                    .await
            } else {
                self.amqp
                    .backend
                    .request(
                        &self.caller,
                        Call {
                            method: Method::POST,
                            path_and_query: "/transactions",
                            content_type: Some("application/json"),
                            accept: None,
                            body: body.clone(),
                            gateway: Some(GatewayCall {
                                origin: Origin::Amqp,
                                ..GatewayCall::default()
                            }),
                        },
                    )
                    .await
            };
            match reply {
                Ok(reply) if reply.status == 202 => decided = true,
                Ok(reply) if reply.is_success() && reply.json()["status"] == "committing" => {}
                Ok(reply) if !decided && !matches!(reply.status, 429 | 500..) => return Ok(reply),
                Ok(reply) if decided && reply.is_success() => return Ok(reply),
                // No answer, or none that says what happened: the same `id` again tells.
                _ => {}
            }
            if Instant::now() + pause > deadline {
                return Err(undetermined());
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(AGAIN.1);
        }
    }

    /// The queues of the transaction that no longer exist, added to `gone`: whether there is a new one. An exchange that
    /// does not exist fails the transaction.
    async fn find_gone(&self, gone: &mut HashSet<String>) -> Result<bool, AmqpError> {
        let api = Api {
            backend: &self.amqp.backend,
            caller: &self.caller,
            names: &self.names,
        };
        let mut exchange_of: HashMap<&str, &str> = HashMap::new();
        for p in &self.publish {
            exchange_of.insert(&p.topic, &p.exchange);
        }
        for s in &self.settle {
            exchange_of.entry(&s.item.topic).or_insert("");
        }
        let before = gone.len();
        for (topic, exchange) in exchange_of {
            if gone.contains(topic) || api.topic(topic).await?.is_some() {
                continue;
            }
            if !exchange.is_empty() {
                return Err(AmqpError::channel(
                    code::NOT_FOUND,
                    &format!("NOT_FOUND - no exchange '{exchange}' in vhost '/'"),
                ));
            }
            gone.insert(topic.to_owned());
        }
        Ok(gone.len() > before)
    }

    /// A publication on an exchange reached a queue when the distributor delivered it; one left out reached none.
    fn routed(&self, sent: &[usize], answer: &Value) -> Vec<bool> {
        let mut routed = vec![false; self.publish.len()];
        for (at, item) in sent.iter().enumerate() {
            routed[*item] = self.publish[*item].exchange.is_empty()
                || answer["results"][at]["deliveries"]
                    .as_array()
                    .is_some_and(|d| !d.is_empty());
        }
        routed
    }
}

/// A refusal closes the channel, also where the same status of another route would close the connection.
fn refused(failure: Failure) -> AmqpError {
    let e = AmqpError::from(failure);
    if e.connection {
        return AmqpError::channel(
            code::PRECONDITION_FAILED,
            &e.text.replacen("INTERNAL_ERROR", "PRECONDITION_FAILED", 1),
        );
    }
    e
}
