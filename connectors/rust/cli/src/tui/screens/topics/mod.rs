//! The Topics tab (doc 34, section 6.4): the topics of the server with their numbers, creating, editing and
//! deleting them. This file is the state and the keys; `view.rs` draws it. The checks of the form are the cheap
//! ones (a name, a number, a `key=value`); everything else is the server's to refuse, and its reason goes in the
//! form (TUI-TPF-02).

use taba_client::stream::StreamRequest;
use taba_client::{Nullable, TopicRequest, TopicUpdate};

use crate::tui::api::{ApiCall, Severity, Topic, TopicKind, TopicNumbers};
use crate::tui::editor::{Editor, Field, Outcome, Purpose};
use crate::tui::effect::Effect;
use crate::tui::keymap::Action;
use crate::tui::model::{
    Confirm, Input, InputPurpose, Modal, Model, Pending, TopicSort, TopicTab, Typed,
};
use crate::tui::screens::cluster::moved;
use crate::tui::update::run;

pub mod messages;
pub mod monitor;
pub mod preview;
pub mod view;

/// How many pages of topics one read follows before it gives up (200 topics each).
pub const MAX_PAGES: u32 = 25;

/// The topics shown: those whose name has the filter in it, in the chosen order.
pub fn visible(m: &Model) -> Vec<Topic> {
    let wanted = m.topics.filter.to_lowercase();
    let mut topics: Vec<Topic> = m
        .topics
        .list
        .data
        .iter()
        .flatten()
        .filter(|t| m.topics.show_dead || !t.dead_letter)
        .filter(|t| wanted.is_empty() || t.name.to_lowercase().contains(&wanted))
        .cloned()
        .collect();
    match m.topics.sort {
        TopicSort::Name => topics.sort_by_key(|t| t.name.to_lowercase()),
        TopicSort::Newest => topics.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
        TopicSort::Oldest => topics.sort_by(|a, b| a.created_at.cmp(&b.created_at)),
        TopicSort::Depth => topics.sort_by(|a, b| {
            let depth = |t: &Topic| numbers(m, &t.name).and_then(|n| n.depth).unwrap_or(0);
            depth(b)
                .cmp(&depth(a))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }
    topics
}

/// The numbers of a topic, when the statistics have been read and have it.
pub fn numbers<'a>(m: &'a Model, name: &str) -> Option<&'a TopicNumbers> {
    m.topics.stats.data.as_ref()?.by_name.get(name)
}

/// The index of the selected topic in `topics`; the first one if the selection is gone.
pub fn selected_index(m: &Model, topics: &[Topic]) -> Option<usize> {
    if topics.is_empty() {
        return None;
    }
    let found = m
        .topics
        .selected
        .as_ref()
        .and_then(|name| topics.iter().position(|t| &t.name == name));
    Some(found.unwrap_or(0))
}

pub fn selected(m: &Model) -> Option<Topic> {
    let topics = visible(m);
    selected_index(m, &topics).map(|i| topics[i].clone())
}

/// Why an action cannot run now, as a catalog key; `None` means it can (TUI-FRM-10).
pub fn gate(m: &Model, action: Action) -> Option<&'static str> {
    let Some(me) = &m.me.data else {
        return Some("gate.me-unknown");
    };
    if m.busy.is_some() {
        return Some("gate.busy");
    }
    match action {
        Action::TopicNew if !me.can("create") => Some("gate.need-create"),
        Action::TopicEdit | Action::TopicDelete => {
            let Some(topic) = selected(m) else {
                return Some("gate.no-topic");
            };
            if topic.dead_letter {
                Some("gate.topic-read-only")
            } else if !me.can("manage") {
                Some("gate.need-manage")
            } else {
                None
            }
        }
        _ => None,
    }
}

fn refuse(m: &mut Model, key: &str) -> Vec<Effect> {
    let text = m.tx().t(key);
    m.notify(Severity::Warning, text);
    Vec::new()
}

pub fn on_action(m: &mut Model, action: Action) -> Vec<Effect> {
    // With the charts of a queue open, the keys are theirs.
    if m.topics.monitor.is_some() {
        return monitor::on_action(m, action);
    }
    match action {
        Action::Enter => crate::tui::menu::open(m),
        Action::TopicSummary => match selected(m) {
            Some(_) => {
                m.modal = Some(Modal::TopicSummary);
                Vec::new()
            }
            None => refuse(m, "gate.no-topic"),
        },
        Action::TopicCharts => monitor::open(m, TopicTab::Charts),
        Action::TopicMessages => monitor::open(m, TopicTab::Messages),
        Action::TopicPartitions => monitor::open(m, TopicTab::Partitions),
        // From the menu of the list: open the messages of the topic and then do the thing in them.
        Action::MsgPublish | Action::MsgReceive | Action::MsgPrune => {
            let mut effects = monitor::open(m, TopicTab::Messages);
            // A stream is already being read from its first record: the form is only to jump elsewhere.
            let browsing = m
                .topics
                .monitor
                .as_ref()
                .is_some_and(|mon| mon.kind == TopicKind::Stream);
            if action == Action::MsgReceive && browsing {
                return effects;
            }
            if m.topics.monitor.is_some() {
                effects.extend(messages::on_action(m, action));
            }
            effects
        }
        Action::Up => step(m, -1),
        Action::Down => step(m, 1),
        Action::PageUp => step(m, -10),
        Action::PageDown => step(m, 10),
        Action::First => step(m, i32::MIN / 2),
        Action::Last => step(m, i32::MAX / 2),
        Action::Sort => {
            m.topics.sort = m.topics.sort.next();
            Vec::new()
        }
        Action::TopicDead => {
            m.topics.show_dead = !m.topics.show_dead;
            Vec::new()
        }
        Action::Filter => {
            m.modal = Some(Modal::Input(Input {
                purpose: InputPurpose::TopicFilter,
                value: m.topics.filter.clone(),
            }));
            Vec::new()
        }
        Action::TopicNew | Action::TopicEdit | Action::TopicDelete => {
            if let Some(key) = gate(m, action) {
                return refuse(m, key);
            }
            match action {
                Action::TopicNew => open_create(m),
                Action::TopicEdit => open_edit(m),
                _ => open_delete(m),
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn step(m: &mut Model, delta: i32) -> Vec<Effect> {
    let topics = visible(m);
    if let Some(current) = selected_index(m, &topics) {
        let next = moved(current, delta, topics.len());
        m.topics.selected = Some(topics[next].name.clone());
    }
    Vec::new()
}

/// The text of a number field: nothing when the topic has none of its own.
fn number_text(value: Option<u64>) -> String {
    value.map(|n| n.to_string()).unwrap_or_default()
}

fn pairs_text(tags: &[(String, String)]) -> String {
    tags.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The types of a topic, in the order the form's choice goes through them.
pub const TOPIC_TYPES: &[&str] = &["queue", "stream", "distributor"];

/// The most partitions a stream has (the server refuses more, doc 53).
pub const MAX_PARTITIONS: u32 = 1000;

/// Why a field of the topic form does not apply to a type, as a catalog key; `None` when it does.
fn not_for(id: &str, kind: TopicKind) -> Option<&'static str> {
    let applies = match id {
        "partitions" | "partition-bytes" => kind == TopicKind::Stream,
        "fifo" | "volatile" | "idle" | "max-deliveries" => kind == TopicKind::Queue,
        "max-bytes" | "ttl" => kind != TopicKind::Distributor,
        "prefixes" => kind == TopicKind::Distributor,
        _ => true,
    };
    match id {
        _ if applies => None,
        "partitions" | "partition-bytes" => Some("editor.locked.not-stream"),
        "max-bytes" | "ttl" => Some("editor.locked.queue-or-stream"),
        "prefixes" => Some("editor.locked.not-distributor"),
        _ => Some("editor.locked.not-queue"),
    }
}

fn kind_named(name: &str) -> TopicKind {
    match name {
        "stream" => TopicKind::Stream,
        "distributor" => TopicKind::Distributor,
        _ => TopicKind::Queue,
    }
}

fn kind_name(kind: TopicKind) -> &'static str {
    match kind {
        TopicKind::Queue => "queue",
        TopicKind::Stream => "stream",
        TopicKind::Distributor => "distributor",
    }
}

/// Locks, in the form of a new topic, the fields that do not apply to the chosen type and empties them, so what
/// is shown is what is sent (D332). Run again after every key: the type may have changed.
fn fit_to_type(editor: &mut Editor) {
    let kind = kind_named(editor.text("type"));
    for field in &mut editor.fields {
        let reason = not_for(field.id, kind);
        if reason.is_some() && field.locked.is_none() {
            field.value.clear();
            field.checked = false;
        }
        field.locked = reason;
    }
}

fn open_create(m: &mut Model) {
    let fields = vec![
        Field::text("name", "editor.field.name", ""),
        Field::choice("type", "editor.field.type", TOPIC_TYPES, "queue"),
        Field::text("partitions", "editor.field.partitions", ""),
        Field::check("fifo", "editor.field.fifo", false),
        Field::check("volatile", "editor.field.volatile", false),
        Field::text("idle", "editor.field.idle", ""),
        Field::text("max-bytes", "editor.field.max-bytes", ""),
        Field::text("partition-bytes", "editor.field.partition-bytes", ""),
        Field::text("ttl", "editor.field.ttl", ""),
        Field::text("max-deliveries", "editor.field.max-deliveries", ""),
        Field::text("tags", "editor.field.tags", ""),
        Field::text("prefixes", "editor.field.topic-prefixes", ""),
    ];
    let mut editor = Editor::new(Purpose::TopicCreate, fields);
    fit_to_type(&mut editor);
    m.modal = Some(Modal::Editor(editor));
}

fn open_edit(m: &mut Model) {
    let Some(topic) = selected(m) else { return };
    let kind = topic.kind_of();
    let fixed = "editor.locked.topic";
    let was: Vec<(&'static str, String)> = vec![
        ("partitions", number_text(topic.partitions.map(u64::from))),
        ("partition-bytes", number_text(topic.max_bytes)),
        ("idle", number_text(topic.idle_timeout)),
        ("max-bytes", number_text(topic.max_message_bytes)),
        ("ttl", number_text(topic.ttl)),
        ("max-deliveries", number_text(topic.max_deliveries)),
        ("tags", pairs_text(&topic.tags)),
        ("prefixes", topic.prefixes.join(" ")),
    ];
    // A field with what the topic has, locked with the reason when it does not apply to its type.
    let field = |id: &'static str, label: &'static str| {
        let value = was
            .iter()
            .find(|(f, _)| *f == id)
            .map(|(_, v)| v.as_str())
            .unwrap_or_default();
        let field = Field::text(id, label, value);
        match not_for(id, kind) {
            Some(reason) => field.locked(reason),
            None => field,
        }
    };
    let mut idle = field("idle", "editor.field.idle");
    if kind == TopicKind::Queue && !topic.volatile {
        idle = idle.locked("editor.locked.not-volatile");
    }
    let fields = vec![
        Field::text("name", "editor.field.name", &topic.name).locked(fixed),
        Field::choice("type", "editor.field.type", TOPIC_TYPES, kind_name(kind)).locked(fixed),
        // The partitions of a stream only grow (D335): `build_update` refuses fewer.
        field("partitions", "editor.field.partitions"),
        Field::check("fifo", "editor.field.fifo", topic.fifo).locked(fixed),
        Field::check("volatile", "editor.field.volatile", topic.volatile).locked(fixed),
        idle,
        field("max-bytes", "editor.field.max-bytes"),
        field("partition-bytes", "editor.field.partition-bytes"),
        field("ttl", "editor.field.ttl"),
        field("max-deliveries", "editor.field.max-deliveries"),
        field("tags", "editor.field.tags"),
        field("prefixes", "editor.field.topic-prefixes"),
    ];
    m.modal = Some(Modal::Editor(Editor::new(
        Purpose::TopicEdit {
            name: topic.name,
            was,
        },
        fields,
    )));
}

fn open_delete(m: &mut Model) {
    if let Some(topic) = selected(m) {
        m.modal = Some(Modal::Confirm(Confirm {
            typed: Some(Typed {
                expected: topic.name.clone(),
                input: String::new(),
            }),
            pending: Pending::DeleteTopic(topic.name),
            ok_focused: false,
        }));
    }
}

/// A problem with a field of the form: the field and the catalog key of what to tell.
type Problem = (&'static str, &'static str);

/// A topic name is made of letters, digits, `_` and `-` (doc 09).
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// `Ok(None)` for an empty field, the number otherwise.
fn parse_number(text: &str) -> Result<Option<u64>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(|_| ())
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ' ']).filter(|w| !w.is_empty())
}

/// `key=value` pairs separated by spaces or commas.
fn parse_tags(text: &str) -> Result<Vec<(String, String)>, ()> {
    words(text)
        .map(|word| match word.split_once('=') {
            Some((k, v)) if !k.is_empty() => Ok((k.to_owned(), v.to_owned())),
            _ => Err(()),
        })
        .collect()
}

fn parse_prefixes(text: &str) -> Vec<String> {
    words(text).map(str::to_owned).collect()
}

/// `default` is the same as nothing: the value of the node.
fn normal(text: &str) -> &str {
    let text = text.trim();
    if text.eq_ignore_ascii_case("default") {
        ""
    } else {
        text
    }
}

/// The partitions of a stream: empty is the server's default, otherwise a whole number from 1 to 1000.
fn parse_partitions(text: &str) -> Result<Option<u32>, Problem> {
    match parse_number(text) {
        Ok(None) => Ok(None),
        Ok(Some(n)) => u32::try_from(n)
            .ok()
            .filter(|n| (1..=MAX_PARTITIONS).contains(n))
            .map(Some)
            .ok_or(("partitions", "editor.error.partitions")),
        Err(()) => Err(("partitions", "editor.error.partitions")),
    }
}

fn build_create(editor: &Editor) -> Result<ApiCall, Problem> {
    let name = editor.text("name");
    if name.is_empty() {
        return Err(("name", "editor.error.name"));
    }
    if !valid_name(name) {
        return Err(("name", "editor.error.topic-name"));
    }
    let number =
        |id: &'static str| parse_number(editor.text(id)).map_err(|()| (id, "editor.error.number"));
    let tags = parse_tags(editor.text("tags")).map_err(|()| ("tags", "editor.error.tags"))?;
    let prefixes = parse_prefixes(editor.text("prefixes"));
    let (idle, max_bytes, ttl, deliveries) = (
        number("idle")?,
        number("max-bytes")?,
        number("ttl")?,
        number("max-deliveries")?,
    );
    let kind = kind_named(editor.text("type"));
    let (fifo, volatile) = (editor.checked("fifo"), editor.checked("volatile"));
    if kind == TopicKind::Stream {
        if fifo || volatile || idle.is_some() || deliveries.is_some() || !prefixes.is_empty() {
            return Err(("type", "editor.error.stream-fields"));
        }
        let request = StreamRequest {
            name: name.to_owned(),
            partitions: parse_partitions(editor.text("partitions"))?,
            ttl,
            max_bytes: number("partition-bytes")?,
            max_message_bytes: max_bytes,
            tags,
        };
        return Ok(ApiCall::TopicCreate(request.to_json()));
    }
    let distributor = kind == TopicKind::Distributor;
    let mut request = TopicRequest {
        name: name.to_owned(),
        topic_type: kind_name(kind).to_owned(),
        tags,
        prefixes: prefixes.clone(),
        ..TopicRequest::default()
    };
    if distributor {
        if prefixes.is_empty() {
            return Err(("prefixes", "editor.error.prefixes-needed"));
        }
        if fifo
            || volatile
            || idle.is_some()
            || max_bytes.is_some()
            || ttl.is_some()
            || deliveries.is_some()
        {
            return Err(("type", "editor.error.distributor-fields"));
        }
    } else {
        if !prefixes.is_empty() {
            return Err(("prefixes", "editor.error.queue-prefixes"));
        }
        if idle.is_some() && !volatile {
            return Err(("idle", "editor.error.idle-needs-volatile"));
        }
        request.volatile = volatile.then_some(true);
        request.fifo = fifo.then_some(true);
        request.idle_timeout = idle;
        request.max_message_bytes = max_bytes;
        request.ttl = ttl;
        request.max_deliveries = deliveries;
    }
    Ok(ApiCall::TopicCreate(request.to_json()))
}

fn build_update(
    editor: &Editor,
    name: &str,
    was: &[(&'static str, String)],
) -> Result<ApiCall, Problem> {
    let before = |id: &str| {
        was.iter()
            .find(|(f, _)| *f == id)
            .map_or("", |(_, v)| v.as_str())
    };
    let changed = |id: &str| normal(editor.text(id)) != normal(before(id));
    let limit = |id: &'static str| -> Result<Nullable<u64>, Problem> {
        if !changed(id) {
            return Ok(Nullable::Keep);
        }
        match parse_number(normal(editor.text(id))) {
            Ok(Some(n)) => Ok(Nullable::Set(n)),
            Ok(None) => Ok(Nullable::Default),
            Err(()) => Err((id, "editor.error.number")),
        }
    };
    let mut update = TopicUpdate::default();
    if changed("tags") {
        update.tags =
            Some(parse_tags(editor.text("tags")).map_err(|()| ("tags", "editor.error.tags"))?);
    }
    if changed("prefixes") {
        let prefixes = parse_prefixes(editor.text("prefixes"));
        if prefixes.is_empty() {
            return Err(("prefixes", "editor.error.prefixes-needed"));
        }
        update.prefixes = Some(prefixes);
    }
    if changed("idle") {
        match parse_number(editor.text("idle")) {
            Ok(Some(n)) => update.idle_timeout = Some(n),
            _ => return Err(("idle", "editor.error.number")),
        }
    }
    update.max_message_bytes = limit("max-bytes")?;
    update.ttl = limit("ttl")?;
    update.max_deliveries = limit("max-deliveries")?;
    let mut body = update.to_json();
    // The fields of a stream are not in `TopicUpdate`: they join the same body, as `taba-cli topic update` does.
    let mut stream_fields = Vec::new();
    if changed("partitions") {
        let Some(n) = parse_partitions(editor.text("partitions"))? else {
            return Err(("partitions", "editor.error.partitions"));
        };
        let now = parse_number(before("partitions"))
            .ok()
            .flatten()
            .unwrap_or(0);
        if u64::from(n) < now {
            return Err(("partitions", "editor.error.partitions-shrink"));
        }
        stream_fields.push(format!("\"partitions\":{n}"));
    }
    match limit("partition-bytes")? {
        Nullable::Keep => {}
        Nullable::Default => stream_fields.push("\"maxBytes\":null".to_owned()),
        Nullable::Set(n) => stream_fields.push(format!("\"maxBytes\":{n}")),
    }
    if !stream_fields.is_empty() {
        let joined = stream_fields.join(",");
        body = if body == "{}" {
            format!("{{{joined}}}")
        } else {
            format!("{},{joined}}}", body.trim_end_matches('}'))
        };
    }
    if body == "{}" {
        return Err(("tags", "editor.error.nothing"));
    }
    Ok(ApiCall::TopicUpdate(name.to_owned(), body))
}

/// The form was filled in and the person asked to save it.
pub fn submit(m: &mut Model, mut editor: Editor) -> Vec<Effect> {
    let built = match &editor.purpose {
        Purpose::TopicCreate => build_create(&editor),
        Purpose::TopicEdit { name, was } => build_update(&editor, name, was),
        _ => return Vec::new(),
    };
    match built {
        Err((field, key)) => {
            editor.error = Some(m.tx().t(key));
            editor.focus_on(field);
            m.modal = Some(Modal::Editor(editor));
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

/// The keys of the form of a topic.
pub fn editor_key(m: &mut Model, mut editor: Editor, outcome: Outcome) -> Vec<Effect> {
    if editor.purpose == Purpose::TopicCreate {
        fit_to_type(&mut editor);
    }
    match outcome {
        Outcome::Cancel => {
            m.modal = None;
            Vec::new()
        }
        Outcome::Submit => submit(m, editor),
        Outcome::Test | Outcome::None => {
            m.modal = Some(Modal::Editor(editor));
            Vec::new()
        }
    }
}

/// The server answered the form: the topic was created or changed.
pub fn saved(m: &mut Model, call: &ApiCall, text: &str) -> Vec<Effect> {
    let tx = m.tx();
    if matches!(m.modal, Some(Modal::Editor(_))) {
        m.modal = None;
    }
    m.topics.list.refresh_now();
    m.topics.stats.refresh_now();
    let created = matches!(call, ApiCall::TopicCreate(_));
    let key = if created {
        "notice.topic-created"
    } else {
        "notice.topic-updated"
    };
    match crate::tui::api::parse_topic(text) {
        Ok(topic) => {
            let notice = tx.tw(key, &[("name", &topic.name)]);
            if created {
                m.topics.selected = Some(topic.name);
            }
            m.notify(Severity::Ok, notice);
        }
        Err(e) => {
            m.notify(
                Severity::Warning,
                tx.tw("notice.bad-reply", &[("error", &e)]),
            );
        }
    }
    Vec::new()
}

/// A topic was deleted: it leaves the table at once (with its dead-letter queue), before the next read.
pub fn deleted(m: &mut Model, name: &str) {
    let text = m.tx().tw("notice.topic-deleted", &[("name", &name)]);
    m.notify(Severity::Ok, text);
    if let Some(list) = &mut m.topics.list.data {
        list.retain(|t| t.name != name && t.source.as_deref() != Some(name));
    }
    m.topics.list.refresh_now();
    m.topics.stats.refresh_now();
}

#[cfg(test)]
mod tests;
