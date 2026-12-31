//! The Messages view of a topic (doc 34, TUI-MSG-*): it is one of the two views of an open topic, next to the
//! charts, so the topic is never asked for again. Publishing, reading (on request), acknowledging, giving back and
//! pruning. The API does not list a queue: the rows are the messages this session received (D-TUI-6).

use crate::tui::api::{
    self, ApiCall, PublishSpec, ResetTarget, Severity, StreamRead, StreamStart, TopicKind,
    RECEIVE_HOLD_SECS, RECEIVE_MAX,
};
use crate::tui::editor::{Editor, Field, Outcome, Purpose};
use crate::tui::effect::Effect;
use crate::tui::keymap::Action;
use crate::tui::model::{
    BodyView, Confirm, Find, Input, InputPurpose, Modal, Model, Pending, Received, TopicMonitor,
    Toward, Typed, MAX_RECEIVED,
};
use crate::tui::screens::cluster::moved;
use crate::tui::screens::transactions::{self, Fate, Phase};
use crate::tui::update::run;

use super::refuse;

pub mod body;
pub mod format;
pub mod view;

/// How much of a body a row keeps (the size shown is always the real one).
const KEPT_BODY: usize = 4096;

/// How many bytes of the body a row keeps as they came, for the open message: a reading of a queue has few rows, and
/// the view of a stream may hold [`MAX_RECEIVED`] of them.
const KEPT_RAW: usize = 1024 * 1024;
const KEPT_RAW_STREAM: usize = 256 * 1024;

fn monitor(m: &Model) -> Option<&TopicMonitor> {
    m.topics.monitor.as_ref()
}

/// A message is held while its time of invisibility has not passed: only then does its receipt still work.
pub fn is_held(row: &Received, now: u64) -> bool {
    !row.acked && row.held_until.is_some_and(|until| until > now)
}

/// Why an action of the view cannot run now, as a catalog key; `None` means it can (TUI-FRM-10, TUI-MSG-08).
pub fn gate(m: &Model, action: Action) -> Option<&'static str> {
    let Some(me) = &m.me.data else {
        return Some("gate.me-unknown");
    };
    let mon = monitor(m)?;
    if m.busy.is_some() {
        return Some("gate.busy");
    }
    match action {
        Action::MsgPublish if mon.dead_letter => Some("gate.topic-read-only"),
        Action::MsgPublish if !me.can("publish") => Some("gate.need-publish"),
        // A stream is read (by partition and offset), but nothing of it is held, acknowledged or emptied.
        Action::MsgReceive if mon.kind == TopicKind::Distributor => no_receive(mon.kind),
        Action::MsgSeek if mon.kind != TopicKind::Stream => Some("gate.seek-stream-only"),
        Action::MsgGroup | Action::MsgReset if mon.kind != TopicKind::Stream => {
            Some("gate.groups-stream-only")
        }
        Action::MsgReset if !me.can("manage") => Some("gate.need-manage-reset"),
        Action::MsgAck
        | Action::MsgAckAll
        | Action::MsgRelease
        | Action::MsgDeadLetter
        | Action::MsgVisibility
        | Action::MsgPrune
            if !mon.has_queue() =>
        {
            no_receive(mon.kind)
        }
        Action::MsgReceive
        | Action::MsgSeek
        | Action::MsgAck
        | Action::MsgAckAll
        | Action::MsgRelease
        | Action::MsgDeadLetter
        | Action::MsgVisibility
            if !me.can("consume") =>
        {
            Some("gate.need-consume")
        }
        Action::MsgDeadLetter if mon.dead_letter => Some("gate.already-dead"),
        Action::MsgDeadLetter if transactions::draft(m).is_none() => Some("gate.no-transaction"),
        Action::MsgAck | Action::MsgAckAll | Action::MsgRelease | Action::MsgDeadLetter
            if transactions::locked(m).is_some() =>
        {
            transactions::locked(m)
        }
        Action::MsgAck | Action::MsgRelease | Action::MsgDeadLetter | Action::MsgVisibility
            if selected_held(m).is_none() =>
        {
            Some("gate.no-held-message")
        }
        Action::MsgAckAll if !mon.messages.rows.iter().any(|r| is_held(r, m.now)) => {
            Some("gate.no-held-message")
        }
        Action::MsgPrune if !me.can("manage") => Some("gate.need-manage"),
        _ => None,
    }
}

/// Why a topic of this kind cannot be acknowledged, given back or emptied: only a queue delivers. A distributor keeps
/// nothing to read; a stream keeps its records, which a read does not move.
pub fn no_receive(kind: TopicKind) -> Option<&'static str> {
    match kind {
        TopicKind::Queue => None,
        TopicKind::Distributor => Some("gate.topic-no-receive"),
        TopicKind::Stream => Some("gate.stream-no-ack"),
    }
}

/// The partitions of a topic, as the list read them.
fn partitions_of(m: &Model, topic: &str) -> Option<u32> {
    m.topics
        .list
        .data
        .as_ref()?
        .iter()
        .find(|t| t.name == topic)?
        .partitions
}

/// What is wrong in a form: the field, the catalog key of the reason and what the text needs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wrong {
    field: &'static str,
    key: &'static str,
    /// The line of an area (from 0) the reason is about.
    line: Option<usize>,
    /// The last partition, for the reasons that give the range.
    last: Option<u32>,
}

impl From<(&'static str, &'static str)> for Wrong {
    fn from((field, key): (&'static str, &'static str)) -> Wrong {
        Wrong {
            field,
            key,
            line: None,
            last: None,
        }
    }
}

/// The selected row, when it is held.
fn selected_held(m: &Model) -> Option<&Received> {
    let mon = monitor(m)?;
    mon.messages
        .rows
        .get(mon.messages.selected)
        .filter(|row| is_held(row, m.now))
}

pub fn on_action(m: &mut Model, action: Action) -> Vec<Effect> {
    let stream = monitor(m).is_some_and(|mon| mon.kind == TopicKind::Stream);
    match action {
        Action::First if stream => to_an_end(m, false),
        Action::Last if stream => to_an_end(m, true),
        Action::Left if stream => other_partition(m, -1),
        Action::Right if stream => other_partition(m, 1),
        Action::MsgLive => live(m),
        Action::MsgFind => {
            let value = monitor(m)
                .and_then(|mon| mon.messages.find.as_ref())
                .map(|find| find.text.clone())
                .unwrap_or_default();
            m.modal = Some(Modal::Input(Input {
                purpose: InputPurpose::MessageFind,
                value,
            }));
            Vec::new()
        }
        Action::MsgFindNext => find_next(m),
        Action::MsgGroup | Action::MsgReset => {
            if let Some(key) = gate(m, action) {
                return refuse(m, key);
            }
            if action == Action::MsgGroup {
                next_group(m);
            } else {
                open_reset(m);
            }
            Vec::new()
        }
        Action::Up => step(m, -1),
        Action::Down => step(m, 1),
        Action::PageUp => step(m, -10),
        Action::PageDown => step(m, 10),
        Action::First => step(m, i32::MIN / 2),
        Action::Last => step(m, i32::MAX / 2),
        // Enter opens the selected message: its body, and what can still be done to it.
        Action::Enter => {
            if let Some(mon) = &mut m.topics.monitor {
                if !mon.messages.rows.is_empty() {
                    // The line of the last result belongs to the list, not to this message.
                    mon.messages.last = None;
                    m.modal = Some(Modal::Message);
                    body::open(m);
                }
            }
            Vec::new()
        }
        Action::MsgPublish
        | Action::MsgReceive
        | Action::MsgSeek
        | Action::MsgAck
        | Action::MsgAckAll
        | Action::MsgRelease
        | Action::MsgDeadLetter
        | Action::MsgPrune => {
            if let Some(key) = gate(m, action) {
                return refuse(m, key);
            }
            carry_out(m, action)
        }
        _ => Vec::new(),
    }
}

fn carry_out(m: &mut Model, action: Action) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    let topic = mon.name.clone();
    let stream = mon.kind == TopicKind::Stream;
    // With a transaction open, what is done to a message waits in it for the commit.
    if transactions::draft(m).is_some() {
        match action {
            Action::MsgAck => return decide(m, &topic, Fate::Ack),
            Action::MsgRelease => return decide(m, &topic, Fate::Release),
            Action::MsgDeadLetter => return decide(m, &topic, Fate::DeadLetter),
            Action::MsgAckAll => return decide_all(m, &topic),
            _ => {}
        }
    }
    match action {
        Action::MsgPublish if stream => {
            open_stream_publish(m, topic);
            Vec::new()
        }
        Action::MsgPublish => {
            open_publish(m, topic);
            Vec::new()
        }
        // Reading a stream is this screen: the partition is read again from its newest records.
        Action::MsgReceive if stream => browse(m),
        Action::MsgSeek => {
            open_stream_read(m, topic);
            Vec::new()
        }
        Action::MsgReceive => {
            open_receive(m, topic);
            Vec::new()
        }
        Action::MsgPrune => {
            let typed = Typed {
                expected: topic.clone(),
                input: String::new(),
            };
            confirm(m, Pending::Prune(topic), Some(typed));
            Vec::new()
        }
        Action::MsgAck => match selected_held(m).map(|r| (r.id.clone(), r.receipt.clone())) {
            Some((id, receipt)) => run(m, ApiCall::Ack(topic, id, receipt)),
            None => Vec::new(),
        },
        Action::MsgRelease => match selected_held(m).map(|r| (r.id.clone(), r.receipt.clone())) {
            Some((id, receipt)) => run(m, ApiCall::Visibility(topic, id, receipt, 0)),
            None => Vec::new(),
        },
        Action::MsgAckAll => ack_all(m, &topic),
        _ => Vec::new(),
    }
}

/// Puts the selected message in the open transaction, or takes it out when it was there for the same thing.
fn decide(m: &mut Model, topic: &str, fate: Fate) -> Vec<Effect> {
    let Some(row) = selected_held(m).cloned() else {
        return Vec::new();
    };
    transactions::toggle(m, topic, &row, fate);
    let tx = m.tx();
    let id = short(&row.id);
    let line = match transactions::fate_of(m, topic, &row.id) {
        Some(fate) => {
            let what = tx.t(&format!("transaction.fate.{}", fate.word()));
            tx.tw("transaction.added", &[("id", &id), ("what", &what)])
        }
        None => tx.tw("transaction.removed", &[("id", &id)]),
    };
    say(m, Severity::Ok, line);
    Vec::new()
}

/// Every message still held that is not in the open transaction yet goes in, to be acknowledged.
fn decide_all(m: &mut Model, topic: &str) -> Vec<Effect> {
    let rows: Vec<Received> = monitor(m)
        .map(|mon| {
            mon.messages
                .rows
                .iter()
                .filter(|row| is_held(row, m.now))
                .filter(|row| transactions::fate_of(m, topic, &row.id).is_none())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for row in &rows {
        transactions::toggle(m, topic, row, Fate::Ack);
    }
    let line = m.tx().tw("transaction.added-all", &[("n", &rows.len())]);
    say(m, Severity::Ok, line);
    Vec::new()
}

/// The box of a publication form that says whether it waits for the open transaction; none without one.
fn transaction_box(m: &Model) -> Option<Field> {
    transactions::draft(m)
        .filter(|d| d.phase == Phase::Editing)
        .map(|_| Field::check("transaction", "editor.field.transaction", true))
}

fn confirm(m: &mut Model, pending: Pending, typed: Option<Typed>) {
    m.modal = Some(Modal::Confirm(Confirm {
        pending,
        typed,
        ok_focused: false,
    }));
}

/// One acknowledgement for each message still held, sent together; each reply marks its own row.
fn ack_all(m: &mut Model, topic: &str) -> Vec<Effect> {
    let now = m.now;
    let calls: Vec<ApiCall> = monitor(m)
        .map(|mon| {
            mon.messages
                .rows
                .iter()
                .filter(|row| is_held(row, now))
                .map(|row| ApiCall::Ack(topic.to_owned(), row.id.clone(), row.receipt.clone()))
                .collect()
        })
        .unwrap_or_default();
    calls
        .into_iter()
        .map(|call| Effect::Call {
            id: m.id(),
            generation: m.generation,
            call,
        })
        .collect()
}

fn step(m: &mut Model, delta: i32) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let rows = mon.messages.rows.len();
    if rows > 0 {
        mon.messages.selected = moved(mon.messages.selected, delta, rows);
    }
    if mon.kind == TopicKind::Stream {
        return near_an_edge(m, delta);
    }
    Vec::new()
}

// ---------- browsing a partition of a stream (D343) ----------

/// How many records one page of the browsing of a partition takes.
pub const PAGE: u64 = 100;

/// How close to an end of the rows the cursor gets before the next page is asked for.
const MARGIN: usize = 10;

/// The partitions of the open stream: the last reading of `/partitions`, or the count of the list before it.
fn partition_count(m: &Model) -> usize {
    let Some(mon) = monitor(m) else { return 0 };
    match &mon.partitions {
        Some(partitions) if !partitions.is_empty() => partitions.len(),
        _ => partitions_of(m, &mon.name).map_or(0, |n| n as usize),
    }
}

/// Where the partition being browsed starts and ends, when its primary answered the last reading.
fn bounds(mon: &TopicMonitor) -> Option<(u64, u64)> {
    let partition = mon
        .partitions
        .as_ref()?
        .iter()
        .find(|p| p.partition as usize == mon.partition)?;
    Some((partition.start_offset?, partition.end_offset?))
}

/// The offsets of the newest row (the first: the rows go from the newest down) and of the oldest one (the last).
fn shown(mon: &TopicMonitor) -> Option<(u64, u64)> {
    let newest = mon.messages.rows.first()?.position?.1;
    let oldest = mon.messages.rows.last()?.position?.1;
    Some((newest, oldest))
}

/// The rows of a page, newest first.
fn newest_first(records: Vec<taba_client::stream::StreamMessage>, now: u64) -> Vec<Received> {
    records
        .into_iter()
        .rev()
        .map(|record| record_row(record, now))
        .collect()
}

/// Starts over on the newest records of the partition under the cursor. What is appended comes in on top only when
/// that was asked for (`follow`). Reading a stream moves nothing, so this is done without asking (D333). The end of the partition comes from
/// the reading of the partitions; before the first one, that reading is asked for now and the page follows it.
pub fn browse(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.kind != TopicKind::Stream {
        return Vec::new();
    }
    let msgs = &mut mon.messages;
    msgs.rows.clear();
    msgs.selected = 0;
    msgs.next_read = None;
    msgs.page = None;
    msgs.select_last = false;
    // A filter (D346) starts over on the newest records too, but does not follow the end: its rows are only the
    // records that have the text.
    msgs.live = msgs.follow && msgs.find.is_none();
    msgs.waiting = false;
    if let Some(find) = &mut msgs.find {
        *find = Find {
            text: std::mem::take(&mut find.text),
            ..Find::default()
        };
    }
    match bounds(mon) {
        Some((start, end)) => {
            let from = end.saturating_sub(PAGE).max(start);
            ask_page(m, StreamStart::Offset(from), end - from, Toward::Start)
        }
        None if mon.partitions.is_some() => oldest_first(m),
        None => {
            mon.messages.waiting = true;
            ask_partitions(m)
        }
    }
}

/// The partition did not say where it ends (its primary did not answer): it is read from its first record.
fn oldest_first(m: &mut Model) -> Vec<Effect> {
    if let Some(mon) = &mut m.topics.monitor {
        mon.messages.live = false;
        mon.messages.waiting = false;
    }
    ask_page(m, StreamStart::Earliest, PAGE, Toward::Start)
}

/// The reading of the partitions, now, unless one is on its way.
fn ask_partitions(m: &mut Model) -> Vec<Effect> {
    let id = m.id();
    let generation = m.generation;
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.feed.in_flight.is_some() {
        return Vec::new();
    }
    mon.feed.in_flight = Some(id);
    vec![Effect::Call {
        id,
        generation,
        call: ApiCall::TopicPartitions(mon.name.clone()),
    }]
}

fn ask_page(m: &mut Model, start: StreamStart, max: u64, toward: Toward) -> Vec<Effect> {
    let id = m.id();
    let generation = m.generation;
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let max = u32::try_from(max.clamp(1, PAGE)).unwrap_or(1);
    mon.messages.page = Some((id, toward, max));
    vec![Effect::Call {
        id,
        generation,
        call: ApiCall::StreamPage(StreamRead {
            topic: mon.name.clone(),
            partition: Some(u32::try_from(mon.partition).unwrap_or(0)),
            start,
            max,
        }),
    }]
}

/// The newer records the partition has past the rows: from where the rows end to its end, when it is known.
fn newer_ones(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    let Some((_, next)) = mon.messages.next_read else {
        return Vec::new();
    };
    if bounds(mon).is_some_and(|(_, end)| end <= next) {
        return Vec::new();
    }
    ask_page(m, StreamStart::Offset(next), PAGE, Toward::Newer)
}

/// The older records the partition keeps below the rows.
fn older_ones(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    let start = bounds(mon).map_or(0, |(start, _)| start);
    // A filter goes on below the oldest record it read, which is not the oldest row: most records it read are not
    // shown.
    let oldest = match &mon.messages.find {
        Some(find) => find.oldest,
        None => shown(mon).map(|(_, oldest)| oldest),
    };
    match oldest {
        Some(oldest) if oldest > start => {
            let from = oldest.saturating_sub(PAGE).max(start);
            ask_page(m, StreamStart::Offset(from), oldest - from, Toward::Older)
        }
        _ => Vec::new(),
    }
}

/// The cursor came near an end of the rows: going down reads the older records, going up the newer ones, unless a
/// page is on its way.
fn near_an_edge(m: &mut Model, delta: i32) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    let msgs = &mon.messages;
    if msgs.page.is_some() || msgs.rows.is_empty() {
        return Vec::new();
    }
    if delta > 0 && msgs.selected + MARGIN >= msgs.rows.len() {
        if msgs.find.is_some() {
            return fill(m, true);
        }
        return older_ones(m);
    }
    if delta < 0 && msgs.selected < MARGIN {
        return newer_ones(m);
    }
    Vec::new()
}

/// `Home` goes to the newest records, `End` to the oldest the partition keeps; when the rows already
/// reach that end, the cursor only moves.
fn to_an_end(m: &mut Model, oldest: bool) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    if mon.messages.find.is_some() {
        // A filter: `Home` ends it and goes back to every record; `End` goes to its last row, which reads
        // further back.
        if oldest {
            return step(m, i32::MAX / 2);
        }
        return end_filter(m);
    }
    let edges = bounds(mon);
    let seen = shown(mon);
    if !oldest {
        let caught_up = match (mon.messages.next_read, edges) {
            (Some((_, next)), Some((_, end))) => next >= end,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if caught_up {
            return step(m, i32::MIN / 2);
        }
        return browse(m);
    }
    let start = edges.map_or(0, |(start, _)| start);
    if seen.is_some_and(|(_, last)| last <= start) {
        return step(m, i32::MAX / 2);
    }
    if let Some(mon) = &mut m.topics.monitor {
        let msgs = &mut mon.messages;
        msgs.rows.clear();
        msgs.selected = 0;
        msgs.next_read = None;
        msgs.select_last = true;
    }
    oldest_first(m)
}

/// `←` and `→` choose the partition, which is shown from its newest records.
fn other_partition(m: &mut Model, delta: i32) -> Vec<Effect> {
    let count = partition_count(m);
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let wanted = moved(mon.partition, delta, count);
    if wanted == mon.partition && !mon.messages.rows.is_empty() {
        return Vec::new();
    }
    mon.partition = wanted;
    browse(m)
}

/// `Space` goes to the newest records and follows them, or stops.
fn live(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.kind != TopicKind::Stream {
        return Vec::new();
    }
    if mon.messages.live {
        mon.messages.live = false;
        mon.messages.follow = false;
        return Vec::new();
    }
    mon.messages.follow = true;
    if mon.messages.find.is_some() {
        return end_filter(m);
    }
    browse(m)
}

/// Whether the open stream is filtered by a text (D346).
pub fn filtering(m: &Model) -> bool {
    monitor(m).is_some_and(|mon| mon.kind == TopicKind::Stream && mon.messages.find.is_some())
}

/// `Esc` on a filtered stream: the filter ends, the dialog stays open.
pub fn clear_filter(m: &mut Model) -> Vec<Effect> {
    end_filter(m)
}

/// The filter of a stream ends: every record again, from the newest.
fn end_filter(m: &mut Model) -> Vec<Effect> {
    if let Some(mon) = &mut m.topics.monitor {
        mon.messages.find = None;
    }
    let line = m.tx().t("messages.find-off");
    say(m, Severity::Ok, line);
    browse(m)
}

/// A reading of the partitions came: the browsing that waited for the end of its partition starts, and a live view
/// reads what was appended since its newest row.
pub fn on_partitions(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = monitor(m) else {
        return Vec::new();
    };
    if mon.kind != TopicKind::Stream
        || mon.tab != crate::tui::model::TopicTab::Messages
        || mon.messages.page.is_some()
    {
        return Vec::new();
    }
    if mon.messages.next_read.is_none() {
        // Opened before the end of the partition was known: start now (a partition that did not answer is read
        // from its first record).
        if !mon.messages.waiting && !(mon.messages.rows.is_empty() && mon.messages.live) {
            return Vec::new();
        }
        return match bounds(mon) {
            Some(_) => browse(m),
            None => oldest_first(m),
        };
    }
    if mon.messages.live {
        return newer_ones(m);
    }
    Vec::new()
}

/// A row of the view for a record of a stream: nothing of it is held.
fn record_row(record: taba_client::stream::StreamMessage, now: u64) -> Received {
    Received {
        size: record.body.len(),
        body: String::from_utf8_lossy(&record.body)
            .chars()
            .take(KEPT_BODY)
            .collect(),
        raw: record.body.iter().take(KEPT_RAW_STREAM).copied().collect(),
        id: record.id,
        group: record.group_id,
        deliveries: 0,
        content_type: record.content_type,
        receipt: String::new(),
        at: now,
        held_until: None,
        acked: false,
        position: Some((record.partition, record.offset)),
        headers: record.headers,
        published: crate::tui::i18n::parse_instant(&record.published_at),
    }
}

/// A page of the browsing came back. A new start replaces the rows; newer records go on top (the cursor stays on
/// the newest while live and on the top row, or else on the record it was on); older ones go below. The rows are kept
/// at most [`MAX_RECEIVED`] by dropping the far end. A reply that is not the page awaited is dropped. Under a filter
/// (D346) only the records with the text become rows, and the filter goes on reading older pages until it is filled.
pub fn stream_page(m: &mut Model, id: u64, outcome: Result<String, String>) -> Vec<Effect> {
    let now = m.now;
    let tx = m.tx();
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let Some((_, toward, _)) = mon.messages.page.filter(|(awaited, ..)| *awaited == id) else {
        return Vec::new();
    };
    mon.messages.page = None;
    let page = match outcome.and_then(|text| api::parse_stream_page(&text)) {
        Ok(page) => page,
        Err(e) => {
            if let Some(find) = &mut mon.messages.find {
                find.pending = false;
            }
            let line = tx.tw("messages.page-failed", &[("error", &e)]);
            say(m, Severity::Warning, line);
            return Vec::new();
        }
    };
    let mut fresh = newest_first(page.messages, now);
    let count = fresh.len();
    let msgs = &mut mon.messages;
    let filtering = msgs.find.is_some();
    if let Some(find) = &mut msgs.find {
        find.pending = false;
        find.read += count;
        if toward != Toward::Newer {
            find.scanned += count;
            if let Some((_, oldest)) = fresh.last().and_then(|row| row.position) {
                find.oldest = Some(oldest);
            }
        }
        fresh.retain(|row| row_matches(row, &find.text));
    }
    let kept = fresh.len();
    match toward {
        Toward::Start => {
            msgs.rows = fresh;
            msgs.selected = if msgs.select_last {
                msgs.rows.len().saturating_sub(1)
            } else {
                0
            };
            msgs.select_last = false;
            msgs.next_read = Some((page.partition, page.next_offset));
            if filtering {
                return fill(m, false);
            }
        }
        Toward::Newer => {
            if count == 0 {
                return Vec::new();
            }
            let following = msgs.live && msgs.selected == 0;
            let mut rows = fresh;
            rows.append(&mut msgs.rows);
            msgs.rows = rows;
            if !following {
                msgs.selected += kept;
            }
            msgs.next_read = Some((page.partition, page.next_offset));
            msgs.rows.truncate(MAX_RECEIVED);
            msgs.selected = msgs.selected.min(msgs.rows.len().saturating_sub(1));
        }
        Toward::Older => {
            msgs.rows.extend(fresh);
            let extra = msgs.rows.len().saturating_sub(MAX_RECEIVED);
            if extra > 0 {
                // The newest rows go: the view no longer reaches the end, so it stops following it.
                msgs.rows.drain(..extra);
                msgs.selected = msgs.selected.saturating_sub(extra);
                msgs.live = false;
                if let Some((_, newest)) = msgs.rows.first().and_then(|r| r.position) {
                    msgs.next_read = Some((page.partition, newest + 1));
                }
            }
            if filtering {
                return fill(m, false);
            }
        }
    }
    Vec::new()
}

// ---------- the group shown as a reference (D345) ----------

/// The consumer groups the last reading of the partitions found, by name.
fn group_names(mon: &TopicMonitor) -> Vec<String> {
    let mut names: Vec<String> = mon
        .partitions
        .iter()
        .flatten()
        .flat_map(|p| p.groups.iter().map(|(name, ..)| name.clone()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Where the group of reference is in the partition being browsed: its committed offset (the next record it reads)
/// and how many records it is behind.
pub fn group_at(mon: &TopicMonitor) -> Option<(&str, u64, u64)> {
    let group = mon.messages.group.as_deref()?;
    let partition = mon
        .partitions
        .as_ref()?
        .iter()
        .find(|p| p.partition as usize == mon.partition)?;
    partition
        .groups
        .iter()
        .find(|(name, ..)| name == group)
        .map(|(_, committed, lag)| (group, *committed, *lag))
}

/// `c`: the next group as the reference, and after the last none again. Nothing is read as the group: it only marks
/// which records it has not processed yet.
fn next_group(m: &mut Model) {
    let tx = m.tx();
    let Some(mon) = &mut m.topics.monitor else {
        return;
    };
    let names = group_names(mon);
    if names.is_empty() {
        mon.messages.group = None;
        return say(m, Severity::Warning, tx.t("messages.no-groups"));
    }
    let next = match &mon.messages.group {
        None => names.first().cloned(),
        Some(current) => names
            .iter()
            .position(|n| n == current)
            .and_then(|i| names.get(i + 1))
            .cloned(),
    };
    mon.messages.group = next.clone();
    let line = match next {
        Some(group) => tx.tw("messages.group-on", &[("group", &group)]),
        None => tx.t("messages.group-off"),
    };
    say(m, Severity::Ok, line);
}

// ---------- looking for a text (D346) ----------

/// Whether a row has the text, in any case: its key or group, id, place, headers or body.
pub fn row_matches(row: &Received, text: &str) -> bool {
    let wanted = text.to_lowercase();
    let has = |s: &str| s.to_lowercase().contains(&wanted);
    row.group.as_deref().is_some_and(has)
        || has(&row.id)
        || row.position.is_some_and(|(p, o)| has(&format!("{p}:{o}")))
        || row
            .headers
            .iter()
            .any(|(name, value)| has(name) || value.as_deref().is_some_and(has))
        || has(&row.body)
}

/// The text of the `f` prompt; an empty text ends the search. In a queue it goes to the next row with the text, from
/// the row under the cursor down. In a stream it is a filter: the rows become the records that have the text, the
/// view stops following the end, and older records are read until it is filled (D346).
pub fn find(m: &mut Model, text: String) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let stream = mon.kind == TopicKind::Stream;
    if text.is_empty() {
        if stream && mon.messages.find.is_some() {
            return end_filter(m);
        }
        mon.messages.find = None;
        let line = m.tx().t("messages.find-off");
        say(m, Severity::Ok, line);
        return Vec::new();
    }
    if !stream {
        mon.messages.find = Some(Find {
            text,
            ..Find::default()
        });
        let from = mon.messages.selected;
        return search_from(m, from);
    }
    if mon.messages.find.is_some() {
        // Another text: the rows of the old filter do not have every record, so it starts over on the newest ones.
        mon.messages.find = Some(Find {
            text,
            ..Find::default()
        });
        return browse(m);
    }
    let oldest = shown(mon).map(|(_, oldest)| oldest);
    let msgs = &mut mon.messages;
    let read = msgs.rows.len();
    msgs.rows.retain(|row| row_matches(row, &text));
    msgs.selected = 0;
    msgs.live = false;
    msgs.find = Some(Find {
        text,
        read,
        oldest,
        ..Find::default()
    });
    fill(m, false)
}

/// `n`: in a queue, the next row with the text, below the cursor; in a stream, the filter reads further back.
fn find_next(m: &mut Model) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.messages.find.is_none() {
        return refuse(m, "gate.no-find");
    }
    if mon.kind == TopicKind::Stream {
        return fill(m, true);
    }
    let from = mon.messages.selected + 1;
    search_from(m, from)
}

/// A queue: the next row with the text from a row down.
fn search_from(m: &mut Model, from: usize) -> Vec<Effect> {
    let tx = m.tx();
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let Some(find) = mon.messages.find.clone() else {
        return Vec::new();
    };
    let msgs = &mut mon.messages;
    if let Some(i) = msgs
        .rows
        .iter()
        .skip(from)
        .position(|row| row_matches(row, &find.text))
    {
        msgs.selected = from + i;
        let line = tx.tw("messages.found", &[("text", &find.text)]);
        say(m, Severity::Ok, line);
        return Vec::new();
    }
    let line = tx.tw("messages.not-found", &[("text", &find.text)]);
    say(m, Severity::Warning, line);
    Vec::new()
}

/// How many rows a filter wants below the cursor before it stops reading older records by itself.
const FILL: usize = 50;

/// The filter of a stream reads the next older page while it has fewer than [`FILL`] rows below the cursor and has
/// read fewer than [`MAX_RECEIVED`] records in this round; `asked` (`n`, or `↓` at the end of the rows) starts a new
/// round. It stops at the first record of the partition, and at [`MAX_RECEIVED`] rows. The status line says how many
/// records have the text and how many were read.
fn fill(m: &mut Model, asked: bool) -> Vec<Effect> {
    let tx = m.tx();
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let Some(find) = mon.messages.find.clone() else {
        return Vec::new();
    };
    if mon.messages.page.is_some() {
        // A page is on its way: the filter goes on when it comes.
        return Vec::new();
    }
    let start = bounds(mon).map_or(0, |(start, _)| start);
    let more = find.oldest.is_some_and(|oldest| oldest > start);
    let found = mon.messages.rows.len();
    let full = found >= MAX_RECEIVED;
    let filled = found >= mon.messages.selected + FILL;
    let round_left = asked || find.scanned < MAX_RECEIVED;
    let args: [(&str, &dyn std::fmt::Display); 3] =
        [("text", &find.text), ("n", &found), ("read", &find.read)];
    if more && !full && round_left && (asked || !filled) {
        if let Some(f) = &mut mon.messages.find {
            if asked {
                f.scanned = 0;
            }
            f.pending = true;
        }
        let line = tx.tw("messages.filtering", &args);
        say(m, Severity::Ok, line);
        return older_ones(m);
    }
    let (severity, key) = match (more && !full, found) {
        (true, _) => (Severity::Ok, "messages.filtered"),
        (false, 0) => (Severity::Warning, "messages.filter-none"),
        (false, _) => (Severity::Ok, "messages.filter-done"),
    };
    let line = tx.tw(key, &args);
    say(m, severity, line);
    Vec::new()
}

// ---------- moving a consumer group (D347) ----------

/// `R`: the form that moves a group, with the group of reference (or the first one) and the offset under the cursor.
fn open_reset(m: &mut Model) {
    let Some(mon) = monitor(m) else { return };
    let group = mon
        .messages
        .group
        .clone()
        .or_else(|| group_names(mon).into_iter().next())
        .unwrap_or_default();
    let to = mon
        .messages
        .rows
        .get(mon.messages.selected)
        .and_then(|row| row.position)
        .map_or_else(|| "earliest".to_owned(), |(_, offset)| offset.to_string());
    let purpose = Purpose::ResetOffsets {
        topic: mon.name.clone(),
        partition: u32::try_from(mon.partition).unwrap_or(0),
    };
    let fields = vec![
        Field::text("group", "editor.field.consumer-group", &group),
        Field::text("to", "editor.field.reset-to", &to),
    ];
    m.modal = Some(Modal::Editor(Editor::new(purpose, fields)));
}

fn build_reset(
    editor: &Editor,
    partition: u32,
    wall_ms: i64,
) -> Result<(String, ResetTarget), Wrong> {
    let group = editor.text("group");
    if group.is_empty() {
        return Err(("group", "editor.error.consumer-group").into());
    }
    let to = editor.text("to");
    let target = match to.to_ascii_lowercase().as_str() {
        "earliest" => ResetTarget::Earliest,
        "latest" => ResetTarget::Latest,
        _ => match to.parse::<u64>() {
            Ok(offset) => ResetTarget::Offset(partition, offset),
            Err(_) => match instant_of(to, wall_ms) {
                Some(instant) => ResetTarget::Time(instant),
                None => return Err(("to", "editor.error.reset-to").into()),
            },
        },
    };
    Ok((group.to_owned(), target))
}

/// The group was moved: where it is now in each partition, and the partitions are read again to show it.
pub fn offsets_reset(m: &mut Model, topic: &str, group: &str, text: &str) -> Vec<Effect> {
    let tx = m.tx();
    let line = match api::parse_reset(text) {
        Ok(offsets) => {
            let places: Vec<String> = offsets.iter().map(|(p, o)| format!("p{p}→{o}")).collect();
            (
                Severity::Ok,
                tx.tw(
                    "messages.reset-done",
                    &[("group", &group), ("offsets", &places.join(" · "))],
                ),
            )
        }
        Err(e) => (
            Severity::Warning,
            tx.tw("notice.bad-reply", &[("error", &e)]),
        ),
    };
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.name != topic {
        return Vec::new();
    }
    // The group moved is the one shown, so its new place is seen in the rows.
    mon.messages.group = Some(group.to_owned());
    say(m, line.0, line.1);
    ask_partitions(m)
}

// ---------- where a read or a reset starts ----------

/// A moment typed in a form, as an RFC 3339 instant: a full instant, a date (its start, UTC), a time of today
/// (`14:05`, UTC, as the rows show it) or a time ago (`15m`, `2h`, `1d`, with or without a `-`).
pub fn instant_of(text: &str, wall_ms: i64) -> Option<String> {
    use crate::tui::i18n::{civil_from_ms, parse_instant};
    use crate::tui::screens::tokens::rfc3339;
    let text = text.trim();
    let ago = text.strip_prefix('-').unwrap_or(text);
    let unit_ms = match ago.chars().last() {
        Some('s') => Some(1000),
        Some('m') => Some(60_000),
        Some('h') => Some(3_600_000),
        Some('d') => Some(86_400_000),
        _ => None,
    };
    if let Some(unit_ms) = unit_ms {
        let amount: i64 = ago[..ago.len() - 1].parse().ok()?;
        return Some(rfc3339(wall_ms - amount.checked_mul(unit_ms)?));
    }
    if !text.contains(['T', 't', ' ']) {
        if text.contains(':') {
            // A time of today, in UTC.
            let c = civil_from_ms(wall_ms);
            let date = format!("{:04}-{:02}-{:02}", c.year, c.month, c.day);
            return parse_instant(&format!("{date}T{text}Z")).map(rfc3339);
        }
        return parse_instant(&format!("{text}T00:00:00Z")).map(rfc3339);
    }
    parse_instant(text).map(rfc3339)
}

// ---------- publishing ----------

fn open_publish(m: &mut Model, topic: String) {
    let mut fields = vec![
        Field::area("body", "editor.field.body", ""),
        Field::text(
            "content-type",
            "editor.field.content-type",
            "application/json",
        ),
        Field::check("base64", "editor.field.base64", false),
        Field::text("group", "editor.field.group", ""),
        Field::text("dedup", "editor.field.dedup", ""),
    ];
    fields.extend(transaction_box(m));
    m.modal = Some(Modal::Editor(Editor::new(
        Purpose::MessagePublish { topic },
        fields,
    )));
}

/// A record of a stream: the body as for a queue, then its key (which chooses the partition), a partition that
/// overrides it and the headers, one `name=value` per line (D337).
fn open_stream_publish(m: &mut Model, topic: String) {
    let mut fields = vec![
        Field::area("body", "editor.field.body", ""),
        Field::text(
            "content-type",
            "editor.field.content-type",
            "application/json",
        ),
        Field::check("base64", "editor.field.base64", false),
        Field::text("key", "editor.field.key", ""),
        Field::text("partition", "editor.field.partition", ""),
        Field::area("headers", "editor.field.headers", ""),
    ];
    fields.extend(transaction_box(m));
    m.modal = Some(Modal::Editor(Editor::new(
        Purpose::StreamPublish { topic },
        fields,
    )));
}

/// Going to an offset of a stream (`/`, D343): a partition, where to start and how many. After a read the form offers
/// where that partition's next read starts.
fn open_stream_read(m: &mut Model, topic: String) {
    let next = monitor(m).and_then(|mon| mon.messages.next_read);
    let (partition, from) = match next {
        Some((partition, offset)) => (partition.to_string(), offset.to_string()),
        None => ("0".to_owned(), "earliest".to_owned()),
    };
    let fields = vec![
        Field::text("partition", "editor.field.partition", &partition),
        Field::text("key", "editor.field.find-key", ""),
        Field::text("from", "editor.field.from", &from),
        Field::text("max", "editor.field.max-records", &RECEIVE_MAX.to_string()),
    ];
    m.modal = Some(Modal::Editor(Editor::new(
        Purpose::StreamRead { topic },
        fields,
    )));
}

/// The most records one read of a stream takes: the view keeps at most [`MAX_RECEIVED`] rows.
pub const STREAM_READ_MAX: u32 = 1000;

/// A partition typed in a form: `None` when empty; out of `0..partitions` is wrong.
fn partition_field(
    editor: &Editor,
    partitions: Option<u32>,
    key: &'static str,
) -> Result<Option<u32>, Wrong> {
    let text = editor.text("partition");
    if text.is_empty() {
        return Ok(None);
    }
    let last = partitions
        .unwrap_or(super::MAX_PARTITIONS)
        .saturating_sub(1);
    match text.parse::<u32>() {
        Ok(p) if p <= last => Ok(Some(p)),
        _ => Err(Wrong {
            last: Some(last),
            ..Wrong::from(("partition", key))
        }),
    }
}

/// Going somewhere in a stream: a key chooses its partition (murmur2, as the server and Kafka's Java client do) over
/// the one typed, and `from` is an offset, `earliest`, `latest` or a moment (D346).
fn build_stream_read(
    editor: &Editor,
    topic: &str,
    partitions: Option<u32>,
    wall_ms: i64,
) -> Result<ApiCall, Wrong> {
    let key = editor.text("key");
    let typed = partition_field(editor, partitions, "editor.error.read-partition");
    let partition = if key.is_empty() {
        typed?
    } else {
        match partitions {
            Some(n) => Some(taba_client::stream::partition_of(key.as_bytes(), n)),
            None => return Err(("key", "editor.error.key-partitions").into()),
        }
    };
    let Some(partition) = partition else {
        let last = partitions
            .unwrap_or(super::MAX_PARTITIONS)
            .saturating_sub(1);
        return Err(Wrong {
            last: Some(last),
            ..Wrong::from(("partition", "editor.error.read-partition"))
        });
    };
    let from = editor.text("from");
    let start = match from.to_ascii_lowercase().as_str() {
        "earliest" => StreamStart::Earliest,
        "latest" => StreamStart::Latest,
        _ => match from.parse::<u64>() {
            Ok(offset) => StreamStart::Offset(offset),
            Err(_) => match instant_of(from, wall_ms) {
                Some(instant) => StreamStart::Time(instant),
                None => return Err(("from", "editor.error.from").into()),
            },
        },
    };
    let max = match editor.text("max").parse::<u32>() {
        Ok(n) if (1..=STREAM_READ_MAX).contains(&n) => n,
        _ => return Err(("max", "editor.error.read-max").into()),
    };
    Ok(ApiCall::ReadStream(StreamRead {
        topic: topic.to_owned(),
        partition: Some(partition),
        start,
        max,
    }))
}

/// The headers of the area: one `name=value` (or `name: value`) per line; blank lines and lines that start with `#`
/// are skipped. The same names the server refuses are refused here, with the line (from 0) that has them.
pub fn parse_headers(text: &str) -> Result<Vec<(String, String)>, (usize, &'static str)> {
    let mut headers: Vec<(String, String)> = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // The first `=` or `:` ends the name, so the value may hold either (`url: http://x?a=1`).
        let Some((name, value)) = line
            .find(['=', ':'])
            .map(|at| (&line[..at], &line[at + 1..]))
        else {
            return Err((i, "editor.error.header-form"));
        };
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() {
            return Err((i, "editor.error.header-form"));
        }
        if name.starts_with(RESERVED_HEADER_PREFIX) {
            return Err((i, "editor.error.header-reserved"));
        }
        if headers.iter().any(|(n, _)| n == name) {
            return Err((i, "editor.error.header-repeated"));
        }
        headers.push((name.to_owned(), value.to_owned()));
    }
    Ok(headers)
}

/// The prefix of the header names the server keeps for itself.
pub const RESERVED_HEADER_PREFIX: &str = "taba.";

/// How many headers the area has, for the count next to its label.
pub fn header_count(text: &str) -> usize {
    text.split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count()
}

/// The bytes of the body of a form: as typed, or decoded from base64 with the box ticked.
fn body_bytes(editor: &Editor) -> Result<Vec<u8>, Wrong> {
    let body = editor.field("body").map_or("", |f| f.value.as_str());
    if body.trim().is_empty() {
        return Err(("body", "editor.error.body").into());
    }
    // With the box ticked the text is base64 and what goes is the bytes it stands for (a binary payload).
    if editor.checked("base64") {
        let compact: String = body.split_whitespace().collect();
        match taba_client::base64::decode(&compact) {
            Some(bytes) if !bytes.is_empty() => Ok(bytes),
            _ => Err(("body", "editor.error.base64").into()),
        }
    } else {
        Ok(body.as_bytes().to_vec())
    }
}

fn build_stream_publish(
    editor: &Editor,
    topic: &str,
    partitions: Option<u32>,
) -> Result<ApiCall, Wrong> {
    let bytes = body_bytes(editor)?;
    let content_type = editor.text("content-type");
    if content_type.is_empty() {
        return Err(("content-type", "editor.error.content-type").into());
    }
    let partition = partition_field(editor, partitions, "editor.error.partition")?;
    let headers_text = editor.field("headers").map_or("", |f| f.value.as_str());
    let headers = parse_headers(headers_text).map_err(|(line, key)| Wrong {
        line: Some(line),
        ..Wrong::from(("headers", key))
    })?;
    let key = editor.text("key");
    Ok(ApiCall::Publish(PublishSpec {
        topic: topic.to_owned(),
        body: bytes,
        content_type: content_type.to_owned(),
        group_id: (!key.is_empty()).then(|| key.to_owned()),
        deduplication_id: None,
        partition,
        headers,
    }))
}

/// Reading asks first how long the messages stay invisible: the form is the confirmation (D-TUI-6).
fn open_receive(m: &mut Model, topic: String) {
    // Putting a transaction together takes longer than looking at a message.
    let hold = match transactions::draft(m) {
        Some(_) => transactions::HOLD_SECS,
        None => RECEIVE_HOLD_SECS,
    };
    let fields = vec![
        Field::text("max", "editor.field.max", &RECEIVE_MAX.to_string()),
        Field::text("hold", "editor.field.hold", &hold.to_string()),
    ];
    m.modal = Some(Modal::Editor(Editor::new(
        Purpose::MessageReceive { topic },
        fields,
    )));
}

/// The seconds of the form, or the field and the catalog key of what is wrong.
fn build_receive(editor: &Editor, topic: &str) -> Result<ApiCall, (&'static str, &'static str)> {
    let max = match editor.text("max").parse::<u32>() {
        Ok(n) if n > 0 => n,
        _ => return Err(("max", "editor.error.max")),
    };
    match editor.text("hold").parse::<u32>() {
        Ok(secs) if secs > 0 => Ok(ApiCall::Receive(topic.to_owned(), secs, max)),
        _ => Err(("hold", "editor.error.hold")),
    }
}

/// A message of the view is held while the hold lasts; the dialog asks for how long it should stay invisible now.
fn open_visibility(m: &mut Model) {
    let Some(mon) = monitor(m) else { return };
    let Some(row) = selected_held(m) else { return };
    let purpose = Purpose::MessageVisibility {
        topic: mon.name.clone(),
        id: row.id.clone(),
        receipt: row.receipt.clone(),
    };
    let fields = vec![Field::text(
        "seconds",
        "editor.field.seconds",
        &RECEIVE_HOLD_SECS.to_string(),
    )];
    m.modal = Some(Modal::Editor(Editor::new(purpose, fields)));
}

fn build_visibility(
    editor: &Editor,
    topic: &str,
    id: &str,
    receipt: &str,
) -> Result<ApiCall, (&'static str, &'static str)> {
    match editor.text("seconds").parse::<u32>() {
        Ok(secs) => Ok(ApiCall::Visibility(
            topic.to_owned(),
            id.to_owned(),
            receipt.to_owned(),
            secs,
        )),
        Err(_) => Err(("seconds", "editor.error.seconds")),
    }
}

/// `f` and `b` switch the way the body is shown; pressing the one in use goes back to the body as sent.
fn set_view(m: &mut Model, wanted: BodyView) -> Vec<Effect> {
    if let Some(mon) = &mut m.topics.monitor {
        mon.messages.view = if mon.messages.view == wanted {
            BodyView::Sent
        } else {
            wanted
        };
    }
    body::reshaped(m);
    Vec::new()
}

/// The keys of the open message: the ones that read its body, `v` changes its time, `d` deletes it, `Esc` closes.
pub fn detail_key(m: &mut Model, event: ratatui::crossterm::event::KeyEvent) -> Vec<Effect> {
    use ratatui::crossterm::event::KeyCode;
    if body::key(m, event) {
        return Vec::new();
    }
    let action = match event.code {
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
            m.modal = None;
            return Vec::new();
        }
        KeyCode::Char('f') => return set_view(m, BodyView::Formatted),
        KeyCode::Char('b') => return set_view(m, BodyView::Base64),
        KeyCode::Char('v') => Action::MsgVisibility,
        KeyCode::Delete | KeyCode::Char('d' | 'a') => Action::MsgAck,
        KeyCode::Char('D') => Action::MsgDeadLetter,
        _ => return Vec::new(),
    };
    if let Some(key) = gate(m, action) {
        return refuse(m, key);
    }
    if action == Action::MsgVisibility {
        open_visibility(m);
        return Vec::new();
    }
    carry_out(m, action)
}

fn build_publish(editor: &Editor, topic: &str) -> Result<ApiCall, Wrong> {
    let bytes = body_bytes(editor)?;
    let content_type = editor.text("content-type");
    if content_type.is_empty() {
        return Err(("content-type", "editor.error.content-type").into());
    }
    let optional = |id: &str| {
        Some(editor.text(id))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Ok(ApiCall::Publish(PublishSpec {
        topic: topic.to_owned(),
        body: bytes,
        content_type: content_type.to_owned(),
        group_id: optional("group"),
        deduplication_id: optional("dedup"),
        partition: None,
        headers: Vec::new(),
    }))
}

/// The keys of the publish form.
pub fn editor_key(m: &mut Model, mut editor: Editor, outcome: Outcome) -> Vec<Effect> {
    match outcome {
        Outcome::Cancel => {
            m.modal = None;
            Vec::new()
        }
        Outcome::Submit => {
            if let Purpose::ResetOffsets { topic, partition } = editor.purpose.clone() {
                return match build_reset(&editor, partition, m.wall_ms) {
                    Ok((group, to)) => {
                        let typed = Typed {
                            expected: group.clone(),
                            input: String::new(),
                        };
                        confirm(m, Pending::ResetOffsets(topic, group, to), Some(typed));
                        Vec::new()
                    }
                    Err(wrong) => {
                        editor.error = Some(m.tx().t(wrong.key));
                        editor.focus_on(wrong.field);
                        m.modal = Some(Modal::Editor(editor));
                        Vec::new()
                    }
                };
            }
            let built = match editor.purpose.clone() {
                Purpose::MessagePublish { topic } => build_publish(&editor, &topic),
                Purpose::MessageReceive { topic } => {
                    build_receive(&editor, &topic).map_err(Wrong::from)
                }
                Purpose::MessageVisibility { topic, id, receipt } => {
                    build_visibility(&editor, &topic, &id, &receipt).map_err(Wrong::from)
                }
                Purpose::StreamPublish { topic } => {
                    build_stream_publish(&editor, &topic, partitions_of(m, &topic))
                }
                Purpose::StreamRead { topic } => {
                    let partitions = partitions_of(m, &topic)
                        .or_else(|| u32::try_from(partition_count(m)).ok().filter(|n| *n > 0));
                    let built = build_stream_read(&editor, &topic, partitions, m.wall_ms);
                    // A key filters the rows: only its records are shown; a read without a key shows them all
                    // (D346).
                    let key = editor.text("key");
                    if built.is_ok() {
                        if let Some(mon) = &mut m.topics.monitor {
                            mon.messages.find = (!key.is_empty()).then(|| Find {
                                text: key.to_owned(),
                                ..Find::default()
                            });
                        }
                    }
                    built
                }
                _ => return Vec::new(),
            };
            match built {
                Err(wrong) => {
                    let tx = m.tx();
                    editor.error = Some(match (wrong.line, wrong.last) {
                        (Some(line), _) => tx.tw(wrong.key, &[("line", &(line + 1))]),
                        (None, Some(last)) => tx.tw(wrong.key, &[("last", &last)]),
                        (None, None) => tx.t(wrong.key),
                    });
                    match wrong.line {
                        Some(line) => editor.focus_on_line(wrong.field, line),
                        None => editor.focus_on(wrong.field),
                    }
                    m.modal = Some(Modal::Editor(editor));
                    Vec::new()
                }
                Ok(ApiCall::Publish(spec)) if editor.checked("transaction") => {
                    let topic = spec.topic.clone();
                    m.modal = None;
                    if transactions::add_publication(m, spec) {
                        let line = m
                            .tx()
                            .tw("transaction.publication-added", &[("topic", &topic)]);
                        say(m, Severity::Ok, line);
                    }
                    Vec::new()
                }
                Ok(call) => {
                    editor.busy = true;
                    editor.error = None;
                    m.modal = Some(Modal::Editor(editor));
                    run(m, call)
                }
            }
        }
        Outcome::Test | Outcome::None => {
            m.modal = Some(Modal::Editor(editor));
            Vec::new()
        }
    }
}

fn say(m: &mut Model, severity: Severity, text: String) {
    if let Some(mon) = &mut m.topics.monitor {
        mon.messages.last = Some((severity, text.clone()));
    }
}

/// The server took the message.
pub fn published(m: &mut Model, text: &str) {
    if matches!(m.modal, Some(Modal::Editor(_))) {
        m.modal = None;
    }
    let tx = m.tx();
    match api::parse_published(text) {
        Ok(done) => {
            let (severity, line) = if done.duplicate {
                (Severity::Warning, tx.t("messages.published-duplicate"))
            } else if let Some(offset) = done.offset {
                let partition = done.partition.unwrap_or(0);
                (
                    Severity::Ok,
                    tx.tw(
                        "messages.published-record",
                        &[("partition", &partition), ("offset", &offset)],
                    ),
                )
            } else if let Some(matched) = done.matched {
                (
                    Severity::Ok,
                    tx.tw("messages.published-matched", &[("n", &matched)]),
                )
            } else {
                let id = done.id.unwrap_or_default();
                (Severity::Ok, tx.tw("messages.published", &[("id", &id)]))
            };
            say(m, severity, line);
        }
        Err(e) => {
            let line = tx.tw("notice.bad-reply", &[("error", &e)]);
            say(m, Severity::Warning, line);
        }
    }
    if let Some(mon) = &mut m.topics.monitor {
        mon.feed.refresh_now();
    }
}

// ---------- receiving ----------

/// A reading came back: the messages go on top of the rows, held for `hold` seconds.
pub fn received(m: &mut Model, topic: &str, hold: u32, text: &str) {
    if matches!(m.modal, Some(Modal::Editor(_))) {
        m.modal = None;
    }
    let tx = m.tx();
    let now = m.now;
    let messages = match api::parse_received(text) {
        Ok(messages) => messages,
        Err(e) => {
            let line = tx.tw("notice.bad-reply", &[("error", &e)]);
            return say(m, Severity::Warning, line);
        }
    };
    let Some(mon) = &mut m.topics.monitor else {
        return;
    };
    if mon.name != topic {
        return;
    }
    let count = messages.len();
    let fresh: Vec<Received> = messages
        .into_iter()
        .map(|message| Received {
            size: message.body.len(),
            body: String::from_utf8_lossy(&message.body)
                .chars()
                .take(KEPT_BODY)
                .collect(),
            raw: message.body.iter().take(KEPT_RAW).copied().collect(),
            id: message.id,
            group: message.group_id,
            deliveries: message.delivery_count,
            content_type: message.content_type,
            receipt: message.receipt_token,
            at: now,
            held_until: Some(now + u64::from(hold) * 1000),
            acked: false,
            position: None,
            headers: Vec::new(),
            published: None,
        })
        .collect();
    // Each reading replaces the list: it shows what that reading brought, not the history of the session.
    let mut rows = fresh;
    rows.truncate(MAX_RECEIVED);
    mon.messages.selected = 0;
    mon.messages.rows = rows;
    mon.feed.refresh_now();
    let line = if count == 0 {
        tx.t("messages.nothing")
    } else {
        tx.tw("messages.received", &[("n", &count), ("secs", &hold)])
    };
    say(m, Severity::Ok, line);
}

/// A plain read of a stream came back: its records replace the rows, and the form will offer where the next read of
/// that partition starts. Nothing is held: the stream keeps them. The cursor goes to the record the read started at
/// (the oldest row). Under a filter (a key asked for is one, D346) only the records with the text stay, the cursor goes
/// to the newest of them, and the filter goes on in the older records.
pub fn stream_read(m: &mut Model, read: &StreamRead, text: &str) -> Vec<Effect> {
    if matches!(m.modal, Some(Modal::Editor(_))) {
        m.modal = None;
    }
    let tx = m.tx();
    let now = m.now;
    let page = match api::parse_stream_page(text) {
        Ok(page) => page,
        Err(e) => {
            let line = tx.tw("notice.bad-reply", &[("error", &e)]);
            say(m, Severity::Warning, line);
            return Vec::new();
        }
    };
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    if mon.name != read.topic {
        return Vec::new();
    }
    let count = page.messages.len();
    // Newest first, as the browsing shows them.
    let mut rows = newest_first(page.messages, now);
    rows.truncate(MAX_RECEIVED);
    let filtering = match &mut mon.messages.find {
        Some(find) => {
            *find = Find {
                text: std::mem::take(&mut find.text),
                read: count,
                scanned: count,
                oldest: rows.last().and_then(|row| row.position).map(|(_, o)| o),
                ..Find::default()
            };
            rows.retain(|row| row_matches(row, &find.text));
            true
        }
        None => false,
    };
    mon.messages.selected = if filtering {
        0
    } else {
        rows.len().saturating_sub(1)
    };
    mon.messages.rows = rows;
    mon.messages.next_read = Some((page.partition, page.next_offset));
    // The read becomes where the browsing is: scrolling goes on from it, in its partition, and a page that was on
    // its way for the rows it replaced is dropped. Having gone somewhere, the view no longer follows the end.
    mon.partition = page.partition as usize;
    mon.messages.page = None;
    mon.messages.select_last = false;
    mon.messages.live = false;
    let args: [(&str, &dyn std::fmt::Display); 3] = [
        ("n", &count),
        ("partition", &page.partition),
        ("next", &page.next_offset),
    ];
    let line = if count == 0 {
        tx.tw("messages.nothing-stream", &args)
    } else {
        tx.tw("messages.read-stream", &args)
    };
    say(m, Severity::Ok, line);
    if filtering {
        return fill(m, false);
    }
    Vec::new()
}

/// A message was acknowledged: it is gone from the queue.
pub fn acked(m: &mut Model, id: &str) {
    if matches!(m.modal, Some(Modal::Message)) {
        m.modal = None;
    }
    if let Some(mon) = &mut m.topics.monitor {
        if let Some(row) = mon.messages.rows.iter_mut().find(|r| r.id == id) {
            row.acked = true;
            row.held_until = None;
        }
        mon.feed.refresh_now();
    }
    let line = m.tx().tw("messages.acked", &[("id", &short(id))]);
    say(m, Severity::Ok, line);
}

/// A message was given back to the queue: it is visible again.
/// The time of a held message was changed: from now on it is invisible for `secs` (zero gives it back).
pub fn visibility_changed(m: &mut Model, id: &str, secs: u32) {
    if matches!(m.modal, Some(Modal::Message | Modal::Editor(_))) {
        m.modal = None;
    }
    if secs == 0 {
        return released(m, id);
    }
    let now = m.now;
    if let Some(mon) = &mut m.topics.monitor {
        if let Some(row) = mon.messages.rows.iter_mut().find(|r| r.id == id) {
            row.held_until = Some(now + u64::from(secs) * 1000);
        }
        mon.feed.refresh_now();
    }
    let line = m.tx().tw(
        "messages.visibility",
        &[("id", &short(id)), ("secs", &secs)],
    );
    say(m, Severity::Ok, line);
}

pub fn released(m: &mut Model, id: &str) {
    if let Some(mon) = &mut m.topics.monitor {
        if let Some(row) = mon.messages.rows.iter_mut().find(|r| r.id == id) {
            row.held_until = None;
        }
        mon.feed.refresh_now();
    }
    let line = m.tx().tw("messages.released", &[("id", &short(id))]);
    say(m, Severity::Ok, line);
}

/// An acknowledgement or a release was refused (usually the hold ran out): a line, not a popup, since several may fail
/// together.
pub fn refused(m: &mut Model, id: &str, message: &str) {
    if let Some(mon) = &mut m.topics.monitor {
        // The receipt no longer works, whatever the reason.
        if let Some(row) = mon.messages.rows.iter_mut().find(|r| r.id == id) {
            row.held_until = None;
        }
    }
    let line = m.tx().tw(
        "messages.refused",
        &[("id", &short(id)), ("error", &message)],
    );
    say(m, Severity::Warning, line);
}

/// The queue was pruned: what was read is gone with it.
pub fn pruned(m: &mut Model, text: &str) {
    let tx = m.tx();
    match api::parse_pruned(text) {
        Ok(removed) => {
            if let Some(mon) = &mut m.topics.monitor {
                for row in &mut mon.messages.rows {
                    row.acked = true;
                    row.held_until = None;
                }
                mon.feed.refresh_now();
            }
            let shown = crate::tui::i18n::group(m.lang, removed);
            let line = tx.tw("messages.pruned", &[("n", &shown)]);
            say(m, Severity::Ok, line);
        }
        Err(e) => {
            let line = tx.tw("notice.bad-reply", &[("error", &e)]);
            say(m, Severity::Warning, line);
        }
    }
    m.topics.stats.refresh_now();
}

/// The start of a message id, for lines of text.
pub fn short(id: &str) -> String {
    crate::tui::model::short_id(id)
}

#[cfg(test)]
mod tests;
