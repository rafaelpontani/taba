//! The tests' event collector (doc 25, "Waiting for a signal, not for a time"): a test waits for the
//! event the node emits when it decides or finishes something, never for a fixed time.
//!
//! ```ignore
//! let log = events();
//! let mark = log.cursor();
//! act().await;
//! log.wait_after(mark, "taba.volatile.deleted", &[("messaging.destination.name", "orders")]).await;
//! ```
//!
//! One collector per test binary, installed under the node's own logging (`init_logging_with`). It
//! keeps only the records with an `event.name` (the events of doc 13) and those of the
//! [`EVENT_TARGET`] target, of any level, so it costs nothing on the other log points. It always
//! captures; the log lines are printed only with `TABA_TEST_LOG` (the CI stays quiet).
//!
//! The cursor is taken **before** acting: an event that arrives between the action and the wait is
//! not lost, and an event of an earlier step (or of another test of the same process) does not
//! count. Several clusters run in the same process, so a wait names the node (`node`, its id).

use std::collections::BTreeMap;
use std::sync::{Mutex, Once};
use std::time::Duration;

use taba_node::telemetry::{EVENT_TARGET, ExtraLayer, init_logging_with};
use tokio::sync::Notify;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::filter_fn;

/// The deadline of a wait. It is a safety net so a test that already failed does not hang, not the
/// criterion: the normal path ends when the event arrives.
pub const SAFETY_NET: Duration = Duration::from_secs(60);

/// How many of the latest events a failed wait prints.
const SHOWN_ON_FAILURE: usize = 20;

/// A captured event: the level, the target and the fields as text (`%` and `?` values as printed).
#[derive(Debug, Clone)]
pub struct Event {
    pub level: tracing::Level,
    pub target: String,
    pub fields: BTreeMap<String, String>,
}

impl Event {
    pub fn name(&self) -> &str {
        self.field("event.name")
    }

    pub fn field(&self, name: &str) -> &str {
        self.fields.get(name).map_or("", String::as_str)
    }

    fn matches(&self, name: &str, fields: &[(&str, &str)]) -> bool {
        self.name() == name && fields.iter().all(|(k, v)| self.field(k) == *v)
    }
}

/// Accepts the event of a pass that read the node's clock at `ms` or later (its `now` field): a pass
/// that was already running when the test advanced the manual clock does not count.
pub fn saw_clock(ms: u64) -> impl Fn(&Event) -> bool + Sync {
    move |e| e.field("now").parse::<u64>().is_ok_and(|now| now >= ms)
}

impl std::fmt::Display for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.level, self.name())?;
        for (k, v) in &self.fields {
            if k != "event.name" {
                write!(f, " {k}={v}")?;
            }
        }
        Ok(())
    }
}

/// A position in the collector: what came before it does not count for a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor(usize);

/// Every event captured since the collector was installed, in arrival order.
pub struct EventLog {
    events: Mutex<Vec<Event>>,
    arrived: Notify,
}

/// The process's collector, installed on first use. Whoever arrives while it is being installed waits
/// for the end: an event emitted before the subscriber exists would be lost.
pub fn events() -> &'static EventLog {
    static LOG: EventLog = EventLog {
        events: Mutex::new(Vec::new()),
        arrived: Notify::const_new(),
    };
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| install(&LOG));
    &LOG
}

/// Installs the process's logging with the collector under it. The level of the printed lines is
/// `TABA_TEST_LOG` (`debug`, or `taba_node=trace,hyper=warn,...`); without it nothing is printed.
pub fn install_logging() {
    events();
}

fn install(log: &'static EventLog) {
    let level = std::env::var("TABA_TEST_LOG").unwrap_or_else(|_| "off".to_owned());
    let collector: ExtraLayer = Collector(log)
        .with_filter(filter_fn(|metadata| {
            metadata.is_event()
                && (metadata.target() == EVENT_TARGET
                    || metadata.fields().field("event.name").is_some())
        }))
        .boxed();
    init_logging_with(
        Some(&level),
        taba_node::config::LogFormat::Text,
        false,
        Some(collector),
    );
    // The first subscriber of the process wins: if someone installed another before (a bare
    // `init_logging`), the collector would see nothing and every wait would end at the deadline.
    tracing::debug!(target: EVENT_TARGET, { "event.name" = "taba.test.installed" }, "event collector installed");
    assert!(
        log.lock().iter().any(|e| e.name() == "taba.test.installed"),
        "the event collector is not the process's subscriber: call common::events::install_logging() \
         instead of telemetry::init_logging in the tests"
    );
}

impl EventLog {
    /// The current end: a wait after it only sees what arrives from now on.
    pub fn cursor(&self) -> Cursor {
        Cursor(self.lock().len())
    }

    /// The events that arrived after `after`.
    pub fn after(&self, after: Cursor) -> Vec<Event> {
        self.lock()[after.0..].to_vec()
    }

    /// Waits for the first event named `name` after `after` whose fields have the given values
    /// (`("node", id)` names the node). Fails, after [`SAFETY_NET`], with the latest events of the
    /// same node (or of everyone, without `node`) so the message says what happened instead.
    pub async fn wait_after(&self, after: Cursor, name: &str, fields: &[(&str, &str)]) -> Event {
        self.wait_within(after, name, fields, SAFETY_NET).await
    }

    /// The same, and the event must also pass `accept` (a field compared as a number, [`saw_clock`]).
    pub async fn wait_after_where(
        &self,
        after: Cursor,
        name: &str,
        fields: &[(&str, &str)],
        accept: impl Fn(&Event) -> bool + Sync,
    ) -> Event {
        self.wait_until(after, name, fields, &accept, SAFETY_NET)
            .await
    }

    /// The same with another deadline (only the collector's own test uses a short one).
    pub async fn wait_within(
        &self,
        after: Cursor,
        name: &str,
        fields: &[(&str, &str)],
        deadline: Duration,
    ) -> Event {
        self.wait_until(after, name, fields, &|_| true, deadline)
            .await
    }

    async fn wait_until(
        &self,
        after: Cursor,
        name: &str,
        fields: &[(&str, &str)],
        accept: &(dyn Fn(&Event) -> bool + Sync),
        deadline: Duration,
    ) -> Event {
        let until = tokio::time::Instant::now() + deadline;
        loop {
            // Registered before looking, so an event that arrives in between wakes it.
            let arrived = self.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            if let Some(found) = self.find(after, name, fields, accept) {
                return found;
            }
            if tokio::time::timeout_at(until, arrived).await.is_err() {
                if let Some(found) = self.find(after, name, fields, accept) {
                    return found;
                }
                panic!("{}", self.failure(after, name, fields, deadline));
            }
        }
    }

    fn find(
        &self,
        after: Cursor,
        name: &str,
        fields: &[(&str, &str)],
        accept: &(dyn Fn(&Event) -> bool + Sync),
    ) -> Option<Event> {
        self.lock()[after.0..]
            .iter()
            .find(|e| e.matches(name, fields) && accept(e))
            .cloned()
    }

    /// The message of a wait that did not end: what was awaited and the latest events of the node.
    fn failure(
        &self,
        after: Cursor,
        name: &str,
        fields: &[(&str, &str)],
        deadline: Duration,
    ) -> String {
        let node = fields.iter().find(|(k, _)| *k == "node").map(|(_, v)| *v);
        let wanted: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let seen: Vec<Event> = self.lock()[after.0..]
            .iter()
            .filter(|e| node.is_none_or(|n| e.field("node") == n))
            .cloned()
            .collect();
        let mut out = format!(
            "waited {} s for the event {name} {}; ",
            deadline.as_secs(),
            wanted.join(" ")
        );
        let whose = node.map_or_else(|| "every node".to_owned(), |n| format!("node {n}"));
        out.push_str(&tail(&seen, &whose));
        out
    }

    /// The latest events of every node after `after`, for the message of a wait on a state that did
    /// not end (`eventually`): what the nodes decided meanwhile.
    pub fn latest(&self, after: Cursor) -> String {
        tail(&self.lock()[after.0..], "every node")
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Event>> {
        // A test that panicked while holding it does not take the others down.
        self.events.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The last [`SHOWN_ON_FAILURE`] of `seen`, one per line, or a line saying there were none.
fn tail(seen: &[Event], whose: &str) -> String {
    if seen.is_empty() {
        return format!("no event of {whose} after the cursor");
    }
    let mut out = format!(
        "the latest events of {whose} after the cursor ({} in all):",
        seen.len()
    );
    for event in &seen[seen.len().saturating_sub(SHOWN_ON_FAILURE)..] {
        out.push_str(&format!("\n  {event}"));
    }
    out
}

/// The layer that feeds the [`EventLog`].
struct Collector(&'static EventLog);

impl<S: tracing::Subscriber> Layer<S> for Collector {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let mut visitor = FieldVisitor::default();
        event.record(&mut visitor);
        self.0.lock().push(Event {
            level: *event.metadata().level(),
            target: event.metadata().target().to_owned(),
            fields: visitor.0,
        });
        self.0.arrived.notify_waiters();
    }
}

#[derive(Default)]
struct FieldVisitor(BTreeMap<String, String>);

impl tracing::field::Visit for FieldVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name().to_owned(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.to_owned());
    }
}
