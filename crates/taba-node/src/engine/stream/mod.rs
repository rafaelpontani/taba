//! The stream core (doc 12, "Pushed delivery"): the one way a node waits for messages and hands them out.
//!
//! A **subscription** is a queue, the visibility each delivery gets and a **credit** (how many messages it may still
//! receive). A **session** holds any number of subscriptions and wakes when any of their queues gets a message, when a
//! credit grows or when a subscription is added or cancelled. While a subscription has credit, the session takes
//! messages for it (the same `take` the `GET` always did, local and, in a cluster, remote), registers the delivery
//! (invisibility, `deliveryCount`, `receiptToken`) and returns it; without credit or without messages, it waits.
//!
//! The long polling of `GET .../messages` is the particular case of one subscription with the `maxMessages` as credit
//! and the `waitTime` as deadline ([`long_poll`]); a gateway with long connections (AMQP, and MQTT later) keeps a
//! session per connection, without deadline, and gives credit back as the client acknowledges ([`Session::spawn`]).
//!
//! Where the messages come from is a [`Source`]: the engine of a single node and the cluster's messages each implement
//! it. Authentication, permissions and rate limits stay outside: whoever opens the subscription checks them.

use std::any::Any;
use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;
use tokio::sync::{Notify, mpsc};
use tokio::time::Instant;

use crate::core::error::TabaError;
use crate::engine::messages::Delivered;

/// What one `take` on a queue returned.
#[derive(Debug, Default)]
pub struct Taken {
    pub delivered: Vec<Delivered>,
    /// Messages chosen whose delivery did not close (the quorum of a cluster); they stay with the queue.
    pub failures: usize,
    /// When the next invisible message becomes deliverable again, on the node's clock.
    pub next_visible_ms: Option<u64>,
    /// A ready message is still left after this take: the next waiter of the queue should wake.
    pub more_ready: bool,
}

/// Marks a call that is waiting (the long polling metrics). `finish` says how the wait ended; dropped without it, the
/// caller went away.
pub trait Waiting: Send {
    fn finish(self: Box<Self>, delivered: bool, expired: bool);
}

/// Where a session takes messages from.
pub trait Source: Send + Sync + 'static {
    /// The `Notify` that wakes a waiter of the queue (one `notify_one` per message that arrives).
    fn notify(&self, topic: &str) -> Arc<Notify>;
    /// Takes up to `max` messages of the queue now, without waiting.
    fn take(
        self: Arc<Self>,
        topic: String,
        max: usize,
        visibility_secs: u64,
    ) -> BoxFuture<'static, Result<Taken, TabaError>>;
    /// Keeps the interest of this node in the queue known while the returned value lives (in a cluster, the other
    /// nodes notify this one of their messages). `None` when there is nobody to tell.
    fn listen(&self, topic: &str) -> Option<Box<dyn Any + Send>>;
    /// In the drain a call still takes what is ready but does not wait for more.
    fn draining(&self) -> bool;
    fn now_millis(&self) -> u64;
    /// Counts a long polling call that started waiting.
    fn begin_wait(&self) -> Box<dyn Waiting + '_>;
}

/// One message handed out, with the subscription it was taken for.
#[derive(Debug)]
pub struct Delivery {
    pub subscription: u64,
    pub topic: String,
    pub message: Delivered,
}

/// What one turn of a session produced.
#[derive(Debug, Default)]
pub struct Outcome {
    pub deliveries: Vec<Delivery>,
    /// Subscriptions that ended because their queue answered an error (deleted, for example); they are gone.
    pub ended: Vec<(u64, TabaError)>,
    /// Messages whose delivery did not close in this turn; with nothing delivered, the caller decides (the `GET`
    /// answers `503`, a long session tries again).
    pub failures: usize,
    /// The session was closed.
    pub closed: bool,
}

struct Subscription {
    topic: String,
    visibility_secs: u64,
    credit: usize,
    /// Registered the first time the session waits for this queue (a call that finds messages right away tells nobody).
    listening: Option<Box<dyn Any + Send>>,
}

#[derive(Default)]
struct State {
    subscriptions: BTreeMap<u64, Subscription>,
    next_id: u64,
    /// Where the next turn starts, so no subscription is always the last one served.
    cursor: u64,
    closed: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Notify,
}

/// A set of subscriptions served together. Cloning gives another handle to the same session.
pub struct Session<S: Source + ?Sized> {
    source: Arc<S>,
    shared: Arc<Shared>,
    /// Counts in the long polling metrics while it waits.
    long_poll: bool,
}

impl<S: Source + ?Sized> Clone for Session<S> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
            shared: self.shared.clone(),
            long_poll: self.long_poll,
        }
    }
}

/// When nothing else wakes a session: a ceiling on each wait, for a draining node and after failures.
const IDLE_RETRY: Duration = Duration::from_millis(200);

impl<S: Source + ?Sized> Session<S> {
    pub fn new(source: Arc<S>) -> Self {
        Self {
            source,
            shared: Arc::new(Shared {
                state: Mutex::new(State::default()),
                wake: Notify::new(),
            }),
            long_poll: false,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wake(&self) {
        self.shared.wake.notify_one();
    }

    /// Adds a subscription with an initial credit; returns its id in the session.
    pub fn subscribe(&self, topic: &str, visibility_secs: u64, credit: usize) -> u64 {
        let id = {
            let mut state = self.lock();
            state.next_id += 1;
            let id = state.next_id;
            state.subscriptions.insert(
                id,
                Subscription {
                    topic: topic.to_owned(),
                    visibility_secs,
                    credit,
                    listening: None,
                },
            );
            id
        };
        self.wake();
        id
    }

    /// Gives a subscription `count` more messages (an acknowledgement frees its place in the window).
    pub fn add_credit(&self, subscription: u64, count: usize) {
        if let Some(sub) = self.lock().subscriptions.get_mut(&subscription) {
            sub.credit = sub.credit.saturating_add(count);
        }
        self.wake();
    }

    /// Replaces the credit of a subscription (a new prefetch, a paused flow with `0`).
    pub fn set_credit(&self, subscription: u64, credit: usize) {
        if let Some(sub) = self.lock().subscriptions.get_mut(&subscription) {
            sub.credit = credit;
        }
        self.wake();
    }

    /// Removes a subscription; whatever was already delivered to it stays with the caller.
    pub fn cancel(&self, subscription: u64) -> bool {
        let removed = self.lock().subscriptions.remove(&subscription).is_some();
        self.wake();
        removed
    }

    /// Ends the session: every subscription goes and `next` answers `closed`.
    pub fn close(&self) {
        {
            let mut state = self.lock();
            state.closed = true;
            state.subscriptions.clear();
        }
        self.wake();
    }

    pub fn subscriptions(&self) -> usize {
        self.lock().subscriptions.len()
    }

    /// One turn: returns as soon as something was delivered, a subscription ended, a delivery failed, the session was
    /// closed or the `deadline` passed (then empty). Without a deadline it waits as long as needed.
    pub async fn next(&self, deadline: Option<Instant>) -> Outcome {
        let mut waiting: Option<Box<dyn Waiting + '_>> = None;
        loop {
            let (closed, turn) = {
                let mut state = self.lock();
                let start = state.cursor;
                state.cursor = state.cursor.wrapping_add(1);
                let mut turn: Vec<(u64, String, u64, usize)> = state
                    .subscriptions
                    .iter()
                    .filter(|(_, s)| s.credit > 0)
                    .map(|(id, s)| (*id, s.topic.clone(), s.visibility_secs, s.credit))
                    .collect();
                if !turn.is_empty() {
                    let len = turn.len();
                    turn.rotate_left(usize::try_from(start).unwrap_or(0) % len);
                }
                (state.closed, turn)
            };
            if closed {
                return Outcome {
                    closed: true,
                    ..Outcome::default()
                };
            }
            // Interest is registered before looking, so as not to miss a message that arrives between the look and the
            // wait.
            let notifies: Vec<Arc<Notify>> = turn
                .iter()
                .map(|(_, topic, _, _)| self.source.notify(topic))
                .collect();
            let mut notified: Vec<Pin<Box<tokio::sync::futures::Notified<'_>>>> =
                notifies.iter().map(|n| Box::pin(n.notified())).collect();
            for n in &mut notified {
                n.as_mut().enable();
            }
            let wake = self.shared.wake.notified();
            tokio::pin!(wake);
            wake.as_mut().enable();

            let draining = self.source.draining();
            let mut outcome = Outcome::default();
            let mut next_visible: Option<u64> = None;
            for (position, (id, topic, visibility, credit)) in turn.iter().enumerate() {
                match self
                    .source
                    .clone()
                    .take(topic.clone(), *credit, *visibility)
                    .await
                {
                    Ok(taken) => {
                        if !taken.delivered.is_empty() && taken.more_ready {
                            notifies[position].notify_one();
                        }
                        next_visible = match (next_visible, taken.next_visible_ms) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            (a, b) => a.or(b),
                        };
                        outcome.failures += taken.failures;
                        if !taken.delivered.is_empty() {
                            if let Some(sub) = self.lock().subscriptions.get_mut(id) {
                                sub.credit = sub.credit.saturating_sub(taken.delivered.len());
                            }
                            outcome
                                .deliveries
                                .extend(taken.delivered.into_iter().map(|message| Delivery {
                                    subscription: *id,
                                    topic: topic.clone(),
                                    message,
                                }));
                        }
                    }
                    Err(error) => {
                        self.lock().subscriptions.remove(id);
                        outcome.ended.push((*id, error));
                    }
                }
            }
            let now = Instant::now();
            let expired = deadline.is_some_and(|d| now >= d);
            if !outcome.deliveries.is_empty()
                || !outcome.ended.is_empty()
                || outcome.failures > 0
                || expired
                || (draining && deadline.is_some())
            {
                if let Some(w) = waiting.take() {
                    w.finish(!outcome.deliveries.is_empty(), expired);
                }
                return outcome;
            }
            self.listen_all();
            if self.long_poll && waiting.is_none() {
                waiting = Some(self.source.begin_wait());
            }
            // Sleeps until a message arrives, the session changes, the deadline ends or the next invisible one
            // expires.
            let mut until = deadline.unwrap_or_else(|| now + Duration::from_secs(3600));
            if draining {
                until = until.min(now + IDLE_RETRY);
            }
            if let Some(at) = next_visible {
                let in_ms = at.saturating_sub(self.source.now_millis()).max(10);
                until = until.min(now + Duration::from_millis(in_ms));
            }
            let any_queue = async {
                if notified.is_empty() {
                    std::future::pending::<()>().await;
                } else {
                    futures_util::future::select_all(notified).await;
                }
            };
            tokio::select! {
                () = any_queue => {}
                () = &mut wake => {}
                () = tokio::time::sleep_until(until) => {}
            }
        }
    }

    /// Makes this node's interest known for every subscription that does not have it yet.
    fn listen_all(&self) {
        let missing: Vec<(u64, String)> = self
            .lock()
            .subscriptions
            .iter()
            .filter(|(_, s)| s.listening.is_none())
            .map(|(id, s)| (*id, s.topic.clone()))
            .collect();
        for (id, topic) in missing {
            let Some(listening) = self.source.listen(&topic) else {
                continue;
            };
            if let Some(sub) = self.lock().subscriptions.get_mut(&id) {
                sub.listening = Some(listening);
            }
        }
    }

    /// Runs the session in its own task and sends each turn's outcome to the channel until the session is closed or
    /// the receiver goes away. After failures, it waits a little before trying again. A full channel holds the session
    /// (the receiver is the protocol's send buffer).
    pub fn spawn(self, out: mpsc::Sender<Outcome>) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                let outcome = self.next(None).await;
                let (closed, failed) = (
                    outcome.closed,
                    outcome.deliveries.is_empty() && outcome.failures > 0,
                );
                if out.send(outcome).await.is_err() || closed {
                    return;
                }
                if failed {
                    tokio::time::sleep(IDLE_RETRY).await;
                }
            }
        })
    }
}

/// The long polling of `GET .../messages`: a session of one subscription, with `max` as credit, that answers at the
/// first delivery or at the end of `wait`.
pub async fn long_poll<S: Source + ?Sized>(
    source: Arc<S>,
    topic: &str,
    max: usize,
    visibility_secs: u64,
    wait: Duration,
) -> Result<Outcome, TabaError> {
    let session = Session {
        long_poll: true,
        ..Session::new(source)
    };
    let deadline = Instant::now() + wait;
    session.subscribe(topic, visibility_secs, max);
    let mut outcome = session.next(Some(deadline)).await;
    if let Some((_, error)) = outcome.ended.pop() {
        return Err(error);
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests;
