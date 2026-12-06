use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::core::content::Body;
use crate::core::error::ErrorCode;

/// A source of text messages kept in memory, one list per queue.
#[derive(Default)]
struct Memory {
    queues: Mutex<HashMap<String, VecDeque<String>>>,
    notifies: Mutex<HashMap<String, Arc<Notify>>>,
    listening: AtomicUsize,
    waits: AtomicUsize,
}

impl Memory {
    fn publish(&self, topic: &str, body: &str) {
        self.queues
            .lock()
            .unwrap()
            .entry(topic.into())
            .or_default()
            .push_back(body.into());
        self.notify(topic).notify_one();
    }
}

struct Wait;
impl Waiting for Wait {
    fn finish(self: Box<Self>, _delivered: bool, _expired: bool) {}
}

fn message(body: String) -> Delivered {
    Delivered {
        id: body.clone(),
        body: Body::Text(body),
        content_type: "text/plain".into(),
        group_id: None,
        deduplication_id: None,
        receipt_token: String::new(),
        delivery_count: 1,
        published_ms: 0,
        invisible_until_ms: 0,
        dead_lettered_ms: None,
        dead_letter_reason: None,
    }
}

impl Source for Memory {
    fn notify(&self, topic: &str) -> Arc<Notify> {
        self.notifies
            .lock()
            .unwrap()
            .entry(topic.into())
            .or_default()
            .clone()
    }

    fn take(
        self: Arc<Self>,
        topic: String,
        max: usize,
        _visibility_secs: u64,
    ) -> BoxFuture<'static, Result<Taken, TabaError>> {
        Box::pin(async move {
            let mut queues = self.queues.lock().unwrap();
            let Some(queue) = queues.get_mut(&topic) else {
                return Err(TabaError::new(ErrorCode::TopicNotFound, "gone"));
            };
            let count = max.min(queue.len());
            let delivered = queue.drain(..count).map(message).collect();
            Ok(Taken {
                delivered,
                failures: 0,
                next_visible_ms: None,
                more_ready: !queue.is_empty(),
            })
        })
    }

    fn listen(&self, _topic: &str) -> Option<Box<dyn Any + Send>> {
        self.listening.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(()))
    }

    fn draining(&self) -> bool {
        false
    }

    fn now_millis(&self) -> u64 {
        0
    }

    fn begin_wait(&self) -> Box<dyn Waiting + '_> {
        self.waits.fetch_add(1, Ordering::SeqCst);
        Box::new(Wait)
    }
}

fn source(queues: &[&str]) -> Arc<Memory> {
    let memory = Memory::default();
    for queue in queues {
        memory
            .queues
            .lock()
            .unwrap()
            .insert((*queue).into(), VecDeque::new());
    }
    Arc::new(memory)
}

fn bodies(outcome: &Outcome) -> Vec<String> {
    outcome
        .deliveries
        .iter()
        .map(|d| d.message.id.clone())
        .collect()
}

fn soon() -> Option<Instant> {
    Some(Instant::now() + Duration::from_secs(5))
}

/// UC: UC-ENT-033
#[tokio::test(start_paused = true)]
async fn a_subscription_never_gets_more_than_its_credit() {
    let memory = source(&["q"]);
    for n in 0..5 {
        memory.publish("q", &n.to_string());
    }
    let session = Session::new(memory.clone());
    let sub = session.subscribe("q", 30, 2);
    assert_eq!(bodies(&session.next(soon()).await), ["0", "1"]);
    // No credit: the turn waits to the deadline and returns empty, with messages still in the queue.
    assert!(session.next(soon()).await.deliveries.is_empty());
    session.add_credit(sub, 1);
    assert_eq!(bodies(&session.next(soon()).await), ["2"]);
    session.set_credit(sub, 10);
    assert_eq!(bodies(&session.next(soon()).await), ["3", "4"]);
}

/// UC: UC-ENT-033
#[tokio::test]
async fn one_session_wakes_for_a_message_in_any_of_its_queues() {
    let memory = source(&["a", "b", "c"]);
    let session = Session::new(memory.clone());
    let subs: Vec<u64> = ["a", "b", "c"]
        .iter()
        .map(|q| session.subscribe(q, 30, 10))
        .collect();
    let (tx, mut rx) = mpsc::channel(4);
    let task = session.clone().spawn(tx);
    // The session registers its interest only once it waits.
    while memory.listening.load(Ordering::SeqCst) < 3 {
        tokio::task::yield_now().await;
    }
    memory.publish("c", "late");
    let outcome = rx.recv().await.unwrap();
    assert_eq!(bodies(&outcome), ["late"]);
    assert_eq!(outcome.deliveries[0].subscription, subs[2]);
    assert_eq!(outcome.deliveries[0].topic, "c");

    // A credit given from another task wakes it too.
    session.set_credit(subs[0], 0);
    memory.publish("a", "held");
    session.add_credit(subs[0], 1);
    assert_eq!(bodies(&rx.recv().await.unwrap()), ["held"]);

    session.close();
    assert!(rx.recv().await.unwrap().closed);
    task.await.unwrap();
}

/// UC: UC-ENT-033
#[tokio::test(start_paused = true)]
async fn a_cancelled_subscription_takes_nothing_and_a_deleted_queue_ends_its_own() {
    let memory = source(&["q", "gone"]);
    let session = Session::new(memory.clone());
    let sub = session.subscribe("q", 30, 10);
    let doomed = session.subscribe("gone", 30, 10);
    memory.queues.lock().unwrap().remove("gone");
    let outcome = session.next(soon()).await;
    assert_eq!(outcome.ended.len(), 1);
    assert_eq!(outcome.ended[0].0, doomed);
    assert_eq!(session.subscriptions(), 1);

    assert!(session.cancel(sub));
    memory.publish("q", "x");
    assert!(session.next(soon()).await.deliveries.is_empty());
    assert_eq!(memory.queues.lock().unwrap()["q"].len(), 1);
}

/// UC: UC-ENT-033
#[tokio::test(start_paused = true)]
async fn the_long_poll_is_one_subscription_with_a_deadline() {
    let memory = source(&["q"]);
    // Empty: it waits the whole `waitTime` and counts as a long polling call.
    let outcome = long_poll(memory.clone(), "q", 10, 30, Duration::from_secs(20))
        .await
        .unwrap();
    assert!(outcome.deliveries.is_empty());
    assert_eq!(memory.waits.load(Ordering::SeqCst), 1);
    // Ready messages: answered right away, without waiting nor telling anyone of the interest.
    let listening = memory.listening.load(Ordering::SeqCst);
    memory.publish("q", "1");
    memory.publish("q", "2");
    let outcome = long_poll(memory.clone(), "q", 10, 30, Duration::from_secs(20))
        .await
        .unwrap();
    assert_eq!(bodies(&outcome), ["1", "2"]);
    assert_eq!(memory.waits.load(Ordering::SeqCst), 1);
    assert_eq!(memory.listening.load(Ordering::SeqCst), listening);
    // A queue that does not exist is the error of the `GET`.
    let error = long_poll(memory, "none", 10, 30, Duration::ZERO)
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::TopicNotFound);
}
