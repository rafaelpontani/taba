//! Transactions in the interface (doc 55). Two things: the **draft** — a transaction being put together with the same
//! keys as always (`a`, `v`, `p`), begun, reviewed and committed with `T` on any tab — and the Transactions tab, which
//! shows the ones of the whole cluster. With no draft open nothing else in the interface changes. This file is the
//! state and the keys; `view.rs` draws it.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use taba_client::json;

use crate::tui::api::{
    ApiCall, PublishSpec, Severity, TxnInfo, TxnItems, TxnOutcome, TxnSettle, TxnStatus,
};
use crate::tui::effect::Effect;
use crate::tui::history::{Point, Ring};
use crate::tui::keymap::Action;
use crate::tui::model::{
    Confirm, Fail, Feed, Input, InputPurpose, Modal, Model, Pending, Received, Tab,
};
use crate::tui::prom::{self, Metrics};
use crate::tui::screens::cluster::moved;
use crate::tui::update::run;

pub mod view;

/// How long the messages of a draft are held: longer than a plain reading, to have time to put it together.
pub const HOLD_SECS: u32 = 120;

/// How many transactions of this session are remembered.
const MAX_MINE: usize = 50;

/// What the transaction does to a message that was received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Ack,
    Release,
    DeadLetter,
}

impl Fate {
    /// The fate the server names.
    pub fn of_wire(text: &str) -> Fate {
        match text {
            "release" => Fate::Release,
            "deadLetter" => Fate::DeadLetter,
            _ => Fate::Ack,
        }
    }

    fn wire(self) -> &'static str {
        match self {
            Fate::Ack => "ack",
            Fate::Release => "release",
            Fate::DeadLetter => "deadLetter",
        }
    }

    /// The last part of its catalog keys.
    pub fn word(self) -> &'static str {
        match self {
            Fate::Ack => "ack",
            Fate::Release => "release",
            Fate::DeadLetter => "dead",
        }
    }
}

/// A received message in the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settle {
    pub topic: String,
    pub id: String,
    pub receipt: String,
    pub fate: Fate,
    pub body: String,
    /// When its hold ends (ms since the app opened): after it the transaction can no longer take it.
    pub held_until: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Being put together: nothing was sent.
    Editing,
    Sending,
    /// The commit got no answer: only repeating it, with the same `id`, tells what became of it.
    Unknown,
}

/// The transaction being put together. It is only here, in memory, until it is committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: String,
    pub settle: Vec<Settle>,
    pub publish: Vec<PublishSpec>,
    pub phase: Phase,
    /// The item under the cursor in the review: the received messages first, then the publications.
    pub selected: usize,
    /// Why the last commit did not go through, and the item it names.
    pub error: Option<String>,
    pub wrong: Option<usize>,
    /// A commit with this `id` got no answer: it may have been applied, so only an answer that decides it frees the
    /// draft, however many times it is repeated.
    doubt: bool,
}

impl Draft {
    fn new(id: String) -> Draft {
        Draft {
            id,
            settle: Vec::new(),
            publish: Vec::new(),
            phase: Phase::Editing,
            selected: 0,
            error: None,
            wrong: None,
            doubt: false,
        }
    }

    pub fn len(&self) -> usize {
        self.settle.len() + self.publish.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn count(&self, fate: Fate) -> usize {
        self.settle.iter().filter(|s| s.fate == fate).count()
    }

    /// When the first of its holds ends.
    pub fn held_until(&self) -> Option<u64> {
        self.settle.iter().map(|s| s.held_until).min()
    }

    /// What the server says is in it, when it is asked.
    fn items(&self, status: TxnStatus) -> TxnItems {
        TxnItems {
            settle: self
                .settle
                .iter()
                .map(|s| TxnSettle {
                    topic: s.topic.clone(),
                    id: s.id.clone(),
                    action: s.fate.wire().to_owned(),
                })
                .collect(),
            publish: match status {
                TxnStatus::Aborted => self.publish.iter().map(|p| p.topic.clone()).collect(),
                _ => Vec::new(),
            },
            offsets: Vec::new(),
        }
    }

    /// The body of `POST /transactions`. The bodies go in base64, as the connectors send them.
    fn to_json(&self) -> String {
        let settle: Vec<String> = self
            .settle
            .iter()
            .map(|s| {
                format!(
                    "{{\"topic\":{},\"id\":{},\"receiptToken\":{},\"action\":\"{}\"}}",
                    json::quote(&s.topic),
                    json::quote(&s.id),
                    json::quote(&s.receipt),
                    s.fate.wire()
                )
            })
            .collect();
        let publish: Vec<String> = self.publish.iter().map(publication).collect();
        format!(
            "{{\"id\":{},\"settle\":[{}],\"publish\":[{}]}}",
            json::quote(&self.id),
            settle.join(","),
            publish.join(",")
        )
    }

    /// The index of an item of the request (`settle[1]`, `publish[0]`) among the ones of the review.
    fn place_of(&self, item: &str) -> Option<usize> {
        let (kind, rest) = item.split_once('[')?;
        let at: usize = rest.split(']').next()?.parse().ok()?;
        match kind {
            "settle" => (at < self.settle.len()).then_some(at),
            "publish" => (at < self.publish.len()).then_some(self.settle.len() + at),
            _ => None,
        }
    }
}

fn publication(spec: &PublishSpec) -> String {
    let mut out = format!(
        "{{\"topic\":{},\"body\":\"{}\",\"bodyEncoding\":\"base64\",\"contentType\":{}",
        json::quote(&spec.topic),
        taba_client::base64::encode(&spec.body),
        json::quote(&spec.content_type)
    );
    for (name, value) in [
        ("groupId", &spec.group_id),
        ("deduplicationId", &spec.deduplication_id),
    ] {
        if let Some(value) = value {
            out.push_str(&format!(",\"{name}\":{}", json::quote(value)));
        }
    }
    if let Some(partition) = spec.partition {
        out.push_str(&format!(",\"partition\":{partition}"));
    }
    if !spec.headers.is_empty() {
        let headers = crate::tui::api::headers_json(&spec.headers);
        out.push_str(&format!(",\"headers\":{headers}"));
    }
    out.push('}');
    out
}

/// A transaction this session sent, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mine {
    pub info: TxnInfo,
    pub outcome: TxnOutcome,
    /// The beginning of each body, which only who sent them has: the messages received and the publications.
    pub settled: Vec<String>,
    pub published: Vec<String>,
}

/// How much of a body is remembered.
const KEPT_BODY: usize = 200;

/// The open detail of one transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    pub id: String,
    pub info: Option<TxnInfo>,
    pub outcome: Option<TxnOutcome>,
    /// The call that reads it is on its way.
    pub reading: Option<u64>,
    pub fail: Option<Fail>,
    /// The item under the cursor.
    pub selected: usize,
}

/// The counters of one node, for the chart.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeCount {
    pub feed: Feed<()>,
    /// The last reading: when, committed and aborted.
    pub last: Option<(u64, f64, f64)>,
    rate: Option<(f64, f64)>,
}

/// The Transactions tab, and the draft that follows the person through the others.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TransactionsScreen {
    pub draft: Option<Draft>,
    /// The ones this session sent, the newest first.
    pub mine: Vec<Mine>,
    /// The reading of one of `mine` that was still being applied.
    pub watch: Feed<()>,
    pub list: Feed<Vec<TxnInfo>>,
    /// The list follows the cluster (`Space`). Until it is asked for, it is the one of the moment the tab was opened,
    /// so nothing moves under who scrolls.
    pub live: bool,
    /// The row under the cursor, by id; the first one while nothing was chosen.
    pub selected: Option<String>,
    pub nodes: std::collections::BTreeMap<String, NodeCount>,
    /// Committed and aborted per second, in the whole cluster.
    pub committed: Option<Ring>,
    pub aborted: Option<Ring>,
    last_sample: Option<u64>,
}

impl TransactionsScreen {
    /// A reading of the metrics of one node: its counters become rates, and once per interval the sum of the nodes
    /// becomes a point of the chart.
    pub fn sample(&mut self, node: &str, metrics: &Metrics, now: u64, every: u64, cap: usize) {
        let of = |outcome: &str| {
            metrics
                .samples
                .iter()
                .filter(|s| s.name == "taba_transactions_total")
                .filter(|s| s.label("taba_outcome") == Some(outcome))
                .map(|s| s.value)
                .sum::<f64>()
        };
        let (committed, aborted) = (of("committed"), of("aborted"));
        let count = self.nodes.entry(node.to_owned()).or_default();
        count.rate = count.last.and_then(|(then, c, a)| {
            let secs = now.saturating_sub(then) as f64 / 1000.0;
            prom::rate(c, committed, secs).zip(prom::rate(a, aborted, secs))
        });
        count.last = Some((now, committed, aborted));
        count.feed.ok(now, (), every);
        if self.last_sample.is_some_and(|t| now < t + every) {
            return;
        }
        let rates: Vec<(f64, f64)> = self.nodes.values().filter_map(|n| n.rate).collect();
        if rates.is_empty() {
            return;
        }
        self.last_sample = Some(now);
        let partial = self.nodes.values().any(|n| n.feed.error.is_some());
        let point = |value: f64| Point {
            at: now,
            value,
            partial,
        };
        let sum = |pick: fn(&(f64, f64)) -> f64| rates.iter().map(pick).sum::<f64>();
        self.committed
            .get_or_insert_with(|| Ring::new(cap))
            .push(point(sum(|r| r.0)));
        self.aborted
            .get_or_insert_with(|| Ring::new(cap))
            .push(point(sum(|r| r.1)));
    }

    /// Committed and aborted since the nodes started.
    pub fn totals(&self) -> Option<(f64, f64)> {
        let read: Vec<(u64, f64, f64)> = self.nodes.values().filter_map(|n| n.last).collect();
        (!read.is_empty()).then(|| {
            read.iter()
                .fold((0.0, 0.0), |(c, a), (_, dc, da)| (c + dc, a + da))
        })
    }
}

/// A GUID v7 at `ms`: the random part comes from the keys of the standard library's hash maps.
pub fn random_id(ms: i64) -> String {
    let ms = u64::try_from(ms).unwrap_or(0);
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

pub fn draft(m: &Model) -> Option<&Draft> {
    m.transactions.draft.as_ref()
}

/// The draft while it can still be changed.
fn editing(m: &mut Model) -> Option<&mut Draft> {
    m.transactions
        .draft
        .as_mut()
        .filter(|d| d.phase == Phase::Editing)
}

/// What the draft does to a message, if it is in it.
pub fn fate_of(m: &Model, topic: &str, id: &str) -> Option<Fate> {
    draft(m)?
        .settle
        .iter()
        .find(|s| s.topic == topic && s.id == id)
        .map(|s| s.fate)
}

/// Why the draft cannot be changed now, as a catalog key.
pub fn locked(m: &Model) -> Option<&'static str> {
    draft(m)
        .filter(|d| d.phase != Phase::Editing)
        .map(|_| "gate.transaction-sent")
}

fn refuse(m: &mut Model, key: &str) -> Vec<Effect> {
    let text = m.tx().t(key);
    m.notify(Severity::Warning, text);
    Vec::new()
}

/// `T`, on any tab: begins a transaction, or opens the one being put together.
pub fn begin_or_review(m: &mut Model) -> Vec<Effect> {
    let Some(me) = &m.me.data else {
        return refuse(m, "gate.me-unknown");
    };
    if m.transactions.draft.is_none() {
        if !me.can("publish") && !me.can("consume") {
            return refuse(m, "gate.need-transaction");
        }
        let id = (m.new_id)(m.wall_ms);
        m.transactions.draft = Some(Draft::new(id));
    }
    m.modal = Some(Modal::Transaction);
    Vec::new()
}

/// Puts a received message in the draft. The same fate again takes it out; another one replaces it.
pub fn toggle(m: &mut Model, topic: &str, row: &Received, fate: Fate) {
    let Some(draft) = editing(m) else { return };
    draft.error = None;
    draft.wrong = None;
    let at = draft
        .settle
        .iter()
        .position(|s| s.topic == topic && s.id == row.id);
    match at {
        Some(at) if draft.settle[at].fate == fate => {
            draft.settle.remove(at);
        }
        Some(at) => draft.settle[at].fate = fate,
        None => draft.settle.push(Settle {
            topic: topic.to_owned(),
            id: row.id.clone(),
            receipt: row.receipt.clone(),
            fate,
            body: row.body.clone(),
            held_until: row.held_until.unwrap_or(0),
        }),
    }
}

/// Puts a publication in the draft; `false` when there is none that can be changed.
pub fn add_publication(m: &mut Model, spec: PublishSpec) -> bool {
    let Some(draft) = editing(m) else {
        return false;
    };
    draft.publish.push(spec);
    draft.error = None;
    draft.wrong = None;
    true
}

/// The hold of a message was changed: the draft follows it, and one given back leaves the draft.
pub fn hold_changed(m: &mut Model, id: &str, secs: u32) {
    let until = m.now + u64::from(secs) * 1000;
    let Some(draft) = &mut m.transactions.draft else {
        return;
    };
    if secs == 0 {
        draft.settle.retain(|s| s.id != id);
    } else if let Some(settle) = draft.settle.iter_mut().find(|s| s.id == id) {
        settle.held_until = until;
    }
}

/// The hold of a message could not be changed: it is over.
pub fn hold_lost(m: &mut Model, id: &str) {
    if let Some(draft) = &mut m.transactions.draft {
        if let Some(settle) = draft.settle.iter_mut().find(|s| s.id == id) {
            settle.held_until = 0;
        }
    }
}

/// The keys of the review.
pub fn review_key(m: &mut Model, event: KeyEvent) -> Vec<Effect> {
    let Some(draft) = &mut m.transactions.draft else {
        m.modal = None;
        return Vec::new();
    };
    match event.code {
        KeyCode::Esc | KeyCode::Char('q' | 'T') => m.modal = None,
        KeyCode::Up | KeyCode::Char('k') => {
            draft.selected = moved(draft.selected, -1, draft.len());
        }
        KeyCode::Down | KeyCode::Char('j') => {
            draft.selected = moved(draft.selected, 1, draft.len());
        }
        KeyCode::Enter | KeyCode::Char('c') => return commit(m),
        KeyCode::Char('d') => return discard(m),
        KeyCode::Delete | KeyCode::Char('x') => remove_selected(m),
        KeyCode::Char('e') => return extend(m),
        _ => {}
    }
    Vec::new()
}

fn remove_selected(m: &mut Model) {
    if let Some(key) = locked(m) {
        refuse(m, key);
        return;
    }
    let Some(draft) = editing(m) else { return };
    let (at, received) = (draft.selected, draft.settle.len());
    if at < received {
        draft.settle.remove(at);
    } else if at < draft.len() {
        draft.publish.remove(at - received);
    }
    draft.selected = at.min(draft.len().saturating_sub(1));
    draft.error = None;
    draft.wrong = None;
}

/// `e`: holds every message of the draft for longer, one call for each.
fn extend(m: &mut Model) -> Vec<Effect> {
    if let Some(key) = locked(m) {
        return refuse(m, key);
    }
    let calls: Vec<ApiCall> = draft(m)
        .map(|d| {
            d.settle
                .iter()
                .map(|s| {
                    ApiCall::Visibility(s.topic.clone(), s.id.clone(), s.receipt.clone(), HOLD_SECS)
                })
                .collect()
        })
        .unwrap_or_default();
    if calls.is_empty() {
        return refuse(m, "gate.transaction-no-hold");
    }
    calls
        .into_iter()
        .map(|call| Effect::Call {
            id: m.id(),
            generation: m.generation,
            call,
        })
        .collect()
}

/// Sends the draft, or sends it again with the same `id` when the last time got no answer.
fn commit(m: &mut Model) -> Vec<Effect> {
    if m.busy.is_some() {
        return refuse(m, "gate.busy");
    }
    let Some(draft) = &mut m.transactions.draft else {
        return Vec::new();
    };
    if draft.is_empty() {
        return refuse(m, "gate.transaction-empty");
    }
    draft.phase = Phase::Sending;
    draft.error = None;
    draft.wrong = None;
    let call = ApiCall::TransactionCommit(draft.id.clone(), draft.to_json());
    run(m, call)
}

/// `d`: an empty draft just goes; one with something asks first.
fn discard(m: &mut Model) -> Vec<Effect> {
    match draft(m) {
        Some(d) if d.phase == Phase::Sending => return refuse(m, "gate.busy"),
        Some(d) if !d.is_empty() => {
            m.modal = Some(Modal::Confirm(Confirm {
                pending: Pending::DiscardTransaction,
                typed: None,
                ok_focused: false,
            }));
        }
        _ => {
            discarded(m);
        }
    }
    Vec::new()
}

/// The draft is thrown away. Nothing is called: what it held goes back when its hold ends.
pub fn discarded(m: &mut Model) -> Vec<Effect> {
    m.transactions.draft = None;
    m.modal = None;
    forget_line(m);
    let text = m.tx().t("transaction.discarded");
    m.notify(Severity::Ok, text);
    Vec::new()
}

/// The commit was answered: it was decided, and applied or being applied.
pub fn committed(m: &mut Model, outcome: TxnOutcome) {
    let Some(draft) = m.transactions.draft.take() else {
        return;
    };
    // The rows on the screen are no longer held.
    if let Some(mon) = &mut m.topics.monitor {
        for row in &mut mon.messages.rows {
            if let Some(settle) = draft
                .settle
                .iter()
                .find(|s| s.topic == mon.name && s.id == row.id)
            {
                row.acked = settle.fate != Fate::Release;
                row.held_until = None;
            }
        }
        mon.feed.refresh_now();
    }
    forget_line(m);
    m.topics.stats.refresh_now();
    let info = info_of(m, &draft, outcome.status, None);
    remember(m, &draft, info, outcome);
}

/// The line under the messages still says what waits in the transaction, and nothing does any more.
fn forget_line(m: &mut Model) {
    if let Some(mon) = &mut m.topics.monitor {
        mon.messages.last = None;
    }
}

/// Keeps what became of a transaction of this session, and opens it.
fn remember(m: &mut Model, draft: &Draft, info: TxnInfo, mut outcome: TxnOutcome) {
    outcome.items = Some(draft.items(outcome.status));
    let detail = Detail {
        id: info.id.clone(),
        info: Some(info.clone()),
        outcome: Some(outcome.clone()),
        reading: None,
        fail: None,
        selected: 0,
    };
    let begin = |body: &str| body.chars().take(KEPT_BODY).collect::<String>();
    let mine = Mine {
        info,
        outcome,
        settled: draft.settle.iter().map(|s| begin(&s.body)).collect(),
        published: draft
            .publish
            .iter()
            .map(|p| {
                begin(&String::from_utf8_lossy(
                    &p.body[..p.body.len().min(4 * KEPT_BODY)],
                ))
            })
            .collect(),
    };
    m.transactions.mine.insert(0, mine);
    m.transactions.mine.truncate(MAX_MINE);
    m.transactions.selected = None;
    m.transactions.list.refresh_now();
    m.transactions.watch = Feed::default();
    if detail.outcome.as_ref().map(|o| o.status) != Some(TxnStatus::Aborted) {
        let status = detail.info.as_ref().map(|i| i.status);
        if in_the_way(m) {
            let word = status.map_or("committed", TxnStatus::word);
            let text = m.tx().t(&format!("transaction.meaning.{word}"));
            m.notify(Severity::Ok, text);
        } else {
            m.modal = Some(Modal::TransactionDetail(Box::new(detail)));
        }
    }
}

/// The answer came while something else is open (a form being filled in): that is not taken away.
fn in_the_way(m: &Model) -> bool {
    !matches!(m.modal, None | Some(Modal::Transaction))
}

/// Shows the draft again, with what its commit got; a line when something else is open.
fn show_draft(m: &mut Model) {
    if !in_the_way(m) {
        m.modal = Some(Modal::Transaction);
    } else if let Some(error) = draft(m).and_then(|d| d.error.clone()) {
        m.notify(Severity::Warning, error);
    }
}

fn info_of(m: &Model, draft: &Draft, status: TxnStatus, reason: Option<String>) -> TxnInfo {
    let mut topics: Vec<String> = draft
        .settle
        .iter()
        .map(|s| s.topic.clone())
        .chain(draft.publish.iter().map(|p| p.topic.clone()))
        .collect();
    topics.sort();
    topics.dedup();
    TxnInfo {
        id: draft.id.clone(),
        origin: "native".to_owned(),
        status,
        started: Some(m.wall_ms),
        expires: None,
        topics,
        settled: Some(draft.settle.len() as u64),
        published: Some(draft.publish.len() as u64),
        reason,
    }
}

/// The commit was not accepted, or got no answer. The draft stays, to be fixed or repeated.
pub fn refused(m: &mut Model, fail: &Fail) {
    let tx = m.tx();
    let Some(draft) = &mut m.transactions.draft else {
        return;
    };
    let reason = fail.detail.as_deref().cloned();
    let aborted = fail.code == "transaction.aborted";
    let unanswered = fail.is_offline() || fail.status >= 500;
    // Once it is not known, only the answer for the same `id` settles it.
    if unanswered || (draft.doubt && !aborted) {
        draft.phase = Phase::Unknown;
        draft.doubt = true;
        draft.error = Some(fail.message.clone());
        show_draft(m);
        return;
    }
    let sent = draft.clone();
    draft.phase = Phase::Editing;
    draft.doubt = false;
    draft.wrong = reason.as_ref().and_then(|r| draft.place_of(&r.item));
    if let Some(at) = draft.wrong {
        draft.selected = at;
        if let Some(settle) = draft.settle.get_mut(at).filter(|_| aborted) {
            // It is no longer this session's.
            settle.held_until = 0;
        }
    }
    let why = reason
        .as_ref()
        .map_or_else(|| fail.message.clone(), |r| r.message.clone());
    let key = if aborted {
        "transaction.was-aborted"
    } else {
        "transaction.was-refused"
    };
    draft.error = Some(tx.tw(key, &[("why", &why)]));
    // That `id` is answered for: what is sent next is another transaction.
    draft.id = (m.new_id)(m.wall_ms);
    if aborted {
        let code = reason.as_ref().map(|r| r.code.clone());
        let outcome = TxnOutcome {
            id: sent.id.clone(),
            status: TxnStatus::Aborted,
            results: Vec::new(),
            reason,
            items: None,
        };
        let info = info_of(m, &sent, TxnStatus::Aborted, code);
        remember(m, &sent, info, outcome);
    }
    show_draft(m);
}

/// The one of this session that was still being applied, to ask about.
pub fn unfinished(m: &Model) -> Option<String> {
    m.transactions
        .mine
        .iter()
        .find(|t| t.info.status == TxnStatus::Committing)
        .map(|t| t.info.id.clone())
}

/// `GET /transactions/{id}` answered: for the detail that is open, or for one still being applied.
pub fn read(m: &mut Model, call: u64, id: &str, answer: Result<TxnOutcome, Fail>) {
    if m.transactions.watch.in_flight == Some(call) {
        match &answer {
            Ok(_) => m.transactions.watch.ok(m.now, (), 1_000),
            Err(fail) => m.transactions.watch.fail(m.now, fail.clone(), 1_000),
        }
    }
    let mut answer = answer;
    if let Ok(outcome) = &mut answer {
        if let Some(mine) = m.transactions.mine.iter_mut().find(|t| t.info.id == id) {
            if outcome.items.is_none() {
                outcome.items = mine.outcome.items.clone();
            }
            mine.info.status = outcome.status;
            mine.outcome = outcome.clone();
        }
    }
    let Some(Modal::TransactionDetail(detail)) = &mut m.modal else {
        return;
    };
    if detail.id != id {
        return;
    }
    let asked = detail.reading == Some(call);
    if asked {
        detail.reading = None;
    }
    match answer {
        Ok(outcome) => {
            if let Some(info) = &mut detail.info {
                info.status = outcome.status;
            }
            detail.outcome = Some(outcome);
            detail.fail = None;
        }
        Err(fail) if asked => detail.fail = Some(fail),
        Err(_) => {}
    }
}

// ---------- the tab ----------

/// The rows: the list of the cluster with the ones of this session it does not have (or the token may not read it).
/// What is in progress comes first, the oldest on top; then what ended, the newest on top.
pub fn rows(m: &Model) -> Vec<(TxnInfo, bool)> {
    let screen = &m.transactions;
    let is_mine = |id: &str| screen.mine.iter().any(|t| t.info.id == id);
    let mut rows: Vec<(TxnInfo, bool)> = screen
        .list
        .data
        .iter()
        .flatten()
        .map(|info| (info.clone(), is_mine(&info.id)))
        .collect();
    for mine in &screen.mine {
        if !rows.iter().any(|(info, _)| info.id == mine.info.id) {
            rows.push((mine.info.clone(), true));
        }
    }
    rows.sort_by(|(a, _), (b, _)| {
        let running = b.status.in_progress().cmp(&a.status.in_progress());
        let age = if a.status.in_progress() {
            a.started.cmp(&b.started)
        } else {
            b.started.cmp(&a.started)
        };
        running.then(age)
    });
    rows
}

/// The rows shown: those whose id, origin, status or topics have the filter in them.
pub fn visible(m: &Model) -> Vec<(TxnInfo, bool)> {
    let tx = m.tx();
    let mut rows = rows(m);
    rows.retain(|(info, _)| {
        let topics = info.topics.join(" ");
        let word = info.status.word();
        let shown = tx.t(&format!("transaction.status.{word}"));
        let item = [&info.id, &info.origin, word, &shown, &topics];
        m.filters.accepts(Tab::Transactions, &item)
    });
    rows
}

pub fn selected_index(m: &Model, rows: &[(TxnInfo, bool)]) -> usize {
    m.transactions
        .selected
        .as_ref()
        .and_then(|id| rows.iter().position(|(info, _)| info.id == *id))
        .unwrap_or(0)
}

pub fn on_action(m: &mut Model, action: Action) -> Vec<Effect> {
    match action {
        Action::Up => step(m, -1),
        Action::Down => step(m, 1),
        Action::PageUp => step(m, -10),
        Action::PageDown => step(m, 10),
        Action::First => step(m, i32::MIN / 2),
        Action::Last => step(m, i32::MAX / 2),
        Action::Enter => {
            let rows = visible(m);
            let at = selected_index(m, &rows);
            match rows.into_iter().nth(at) {
                Some((info, _)) => return open_detail(m, info.id.clone(), Some(info)),
                None => return refuse(m, "gate.no-transactions"),
            }
        }
        Action::TransactionLive => {
            m.transactions.live = !m.transactions.live;
            if m.transactions.live {
                m.transactions.selected = None;
                m.transactions.list.refresh_now();
            }
        }
        Action::TransactionFind => {
            m.modal = Some(Modal::Input(Input {
                purpose: InputPurpose::TransactionFind,
                value: String::new(),
            }));
        }
        _ => {}
    }
    Vec::new()
}

fn step(m: &mut Model, delta: i32) {
    let rows = visible(m);
    if !rows.is_empty() {
        let next = moved(selected_index(m, &rows), delta, rows.len());
        // On the first row the cursor stays on top, whatever arrives.
        m.transactions.selected = (next > 0).then(|| rows[next].0.id.clone());
    }
}

/// Opens one transaction, and reads what became of it (a Kafka one has nothing more to read).
pub fn open_detail(m: &mut Model, id: String, info: Option<TxnInfo>) -> Vec<Effect> {
    if id.is_empty() {
        return Vec::new();
    }
    let kafka = info.as_ref().is_some_and(|i| i.origin == "kafka");
    let known = m.transactions.mine.iter().find(|t| t.info.id == id);
    let mut detail = Detail {
        id: id.clone(),
        outcome: known.map(|t| t.outcome.clone()),
        info: info.or_else(|| known.map(|t| t.info.clone())),
        reading: None,
        fail: None,
        selected: 0,
    };
    let mut effects = Vec::new();
    if !kafka {
        let call = m.id();
        detail.reading = Some(call);
        effects.push(Effect::Call {
            id: call,
            generation: m.generation,
            call: ApiCall::Transaction(id),
        });
    }
    m.modal = Some(Modal::TransactionDetail(Box::new(detail)));
    effects
}

/// The keys of the open detail: the arrows go through its items.
pub fn detail_key(m: &mut Model, event: KeyEvent) -> Vec<Effect> {
    let Some(Modal::TransactionDetail(detail)) = &mut m.modal else {
        return Vec::new();
    };
    let delta = match event.code {
        KeyCode::Up | KeyCode::Char('k') => -1,
        KeyCode::Down | KeyCode::Char('j') => 1,
        KeyCode::PageUp => -10,
        KeyCode::PageDown => 10,
        KeyCode::Home => i32::MIN / 2,
        KeyCode::End => i32::MAX / 2,
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
            m.modal = None;
            return Vec::new();
        }
        _ => return Vec::new(),
    };
    let count = detail.outcome.as_ref().map_or(0, TxnOutcome::count);
    if count > 0 {
        detail.selected = moved(detail.selected, delta, count);
    }
    Vec::new()
}

#[cfg(test)]
mod tests;
