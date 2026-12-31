//! The drawing of the transactions: the tab (totals, chart and list), the line that follows an open draft on every tab,
//! its review and the detail of one transaction. Each state is said in words, since this is where they are learned.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Block, Cell, Chart, Dataset, GraphType, Paragraph, Row as TableRow, Table, Wrap,
};
use ratatui::Frame;

use super::{draft, rows, selected_index, visible, Detail, Draft, Fate, Phase};
use crate::tui::api::{PublishSpec, Severity, TxnInfo, TxnStatus};
use crate::tui::history::Point;
use crate::tui::i18n;
use crate::tui::model::{short_id, Model};
use crate::tui::screens::cluster::view::{error_text, fmt_unit};
use crate::tui::screens::cluster::Unit;
use crate::tui::view::widgets::{centered, popup};

/// The window of the chart.
const WINDOW_MS: u64 = 5 * 60_000;

/// A hold with less than this left is shown as a warning.
const SHORT_HOLD_MS: u64 = 30_000;

// ---------- the line of the draft ----------

/// What is in the draft, in words: `2 to acknowledge · 1 to publish`.
fn contents(m: &Model, draft: &Draft) -> String {
    let tx = m.tx();
    let counts = [
        ("transaction.count.ack", draft.count(Fate::Ack)),
        ("transaction.count.release", draft.count(Fate::Release)),
        ("transaction.count.dead", draft.count(Fate::DeadLetter)),
        ("transaction.count.publish", draft.publish.len()),
    ];
    let parts: Vec<String> = counts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| tx.tw(key, &[("n", n)]))
        .collect();
    if parts.is_empty() {
        return tx.t("transaction.bar.empty");
    }
    parts.join(" · ")
}

/// How long the messages of the draft are still held, and how worrying that is.
fn hold(m: &Model, until: u64) -> (String, Severity) {
    let tx = m.tx();
    let left = until.saturating_sub(m.now);
    if left == 0 {
        return (tx.t("transaction.hold-over"), Severity::Critical);
    }
    let severity = if left < SHORT_HOLD_MS {
        Severity::Warning
    } else {
        Severity::Ok
    };
    let secs = left.div_ceil(1000);
    (tx.tw("transaction.hold", &[("secs", &secs)]), severity)
}

/// The line under the tabs while a transaction is open, on every tab.
pub fn draw_bar(f: &mut Frame, area: Rect, m: &Model) {
    let Some(draft) = draft(m) else { return };
    let tx = m.tx();
    let th = m.theme;
    let title = match draft.phase {
        Phase::Editing => "transaction.bar.open",
        Phase::Sending => "transaction.bar.sending",
        Phase::Unknown => "transaction.bar.unknown",
    };
    let title_style = if draft.phase == Phase::Unknown {
        th.warning()
    } else {
        th.accent()
    };
    let mut spans = vec![
        Span::styled(format!(" {} {}", th.marker(1), tx.t(title)), title_style),
        Span::styled("  T", th.key()),
        Span::raw(format!(" {}", tx.t("transaction.bar.review"))),
    ];
    if let Some(until) = draft.held_until() {
        let (text, severity) = hold(m, until);
        let style = match severity {
            Severity::Ok => th.dim(),
            worse => th.severity(worse),
        };
        spans.push(Span::styled(format!("  {text}"), style));
    }
    spans.push(Span::raw(format!("  {}", contents(m, draft))));
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

// ---------- the review ----------

/// One line of a body, cut to fit.
fn snippet(body: &str, room: usize) -> String {
    let line = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= room {
        return line;
    }
    let cut: String = line.chars().take(room.saturating_sub(1)).collect();
    format!("{cut}…")
}

fn publication_facts(spec: &PublishSpec) -> String {
    let mut text = spec.topic.clone();
    if let Some(partition) = spec.partition {
        text.push_str(&format!(" p{partition}"));
    }
    if let Some(group) = &spec.group_id {
        text.push_str(&format!(" [{group}]"));
    }
    text
}

fn steps(m: &Model) -> Vec<Line<'static>> {
    let tx = m.tx();
    let th = m.theme;
    let mut lines = vec![
        Line::from(Span::styled(tx.t("transaction.what"), th.title())),
        Line::default(),
    ];
    for (n, key) in [
        "transaction.step.receive",
        "transaction.step.settle",
        "transaction.step.publish",
        "transaction.step.commit",
    ]
    .iter()
    .enumerate()
    {
        lines.push(Line::from(vec![
            Span::styled(format!("{}. ", n + 1), th.key()),
            Span::raw(tx.t(key)),
        ]));
    }
    lines
}

/// The items of the draft, and the line the one under the cursor is on.
fn item_lines(m: &Model, draft: &Draft, width: usize) -> (Vec<Line<'static>>, usize) {
    let tx = m.tx();
    let th = m.theme;
    let mut lines = Vec::new();
    let mut cursor = 0;
    let mut item = |lines: &mut Vec<Line<'static>>,
                    at: usize,
                    what: String,
                    end: Option<Span<'static>>,
                    body: &str| {
        let chosen = at == draft.selected;
        if chosen {
            cursor = lines.len();
        }
        let wrong = draft.wrong == Some(at);
        let marker = if chosen { th.selector() } else { "  " };
        let icon = if wrong {
            format!("{} ", th.icon(Severity::Critical))
        } else {
            String::new()
        };
        let style = if chosen {
            th.selected()
        } else if wrong {
            th.critical()
        } else {
            Style::default()
        };
        let head = format!("{marker}{icon}{what}");
        let tail = end.as_ref().map_or(0, |s| s.width() + 2);
        let room = width.saturating_sub(head.chars().count() + tail + 2);
        let mut spans = vec![
            Span::styled(head, style),
            Span::styled(format!("  {}", snippet(body, room)), th.dim()),
        ];
        if let Some(end) = end {
            spans.push(Span::raw("  "));
            spans.push(end);
        }
        lines.push(Line::from(spans));
    };
    if !draft.settle.is_empty() {
        lines.push(Line::from(Span::styled(
            tx.tw("transaction.received", &[("n", &draft.settle.len())]),
            th.title(),
        )));
        for (at, settle) in draft.settle.iter().enumerate() {
            let fate = tx.t(&format!("transaction.fate.{}", settle.fate.word()));
            let (text, severity) = hold(m, settle.held_until);
            let style = match severity {
                Severity::Ok => th.dim(),
                worse => th.severity(worse),
            };
            let what = format!("{fate:<11} {} {}", settle.topic, short_id(&settle.id));
            item(
                &mut lines,
                at,
                what,
                Some(Span::styled(text, style)),
                &settle.body,
            );
        }
    }
    if !draft.publish.is_empty() {
        lines.push(Line::from(Span::styled(
            tx.tw("transaction.to-publish", &[("n", &draft.publish.len())]),
            th.title(),
        )));
        for (n, spec) in draft.publish.iter().enumerate() {
            let what = format!(
                "{:<11} {}",
                tx.t("transaction.fate.publish"),
                publication_facts(spec)
            );
            let body = String::from_utf8_lossy(&spec.body[..spec.body.len().min(512)]);
            item(&mut lines, draft.settle.len() + n, what, None, &body);
        }
    }
    (lines, cursor)
}

/// The dialog of `T`: what a transaction is while it is empty, and then what is in it and what `Enter` does.
pub fn draw_review(f: &mut Frame, area: Rect, m: &Model) {
    let Some(draft) = draft(m) else { return };
    let tx = m.tx();
    let th = m.theme;
    let rect = centered(area, 92, area.height.saturating_sub(2).min(26));
    let inner = popup(
        f,
        rect,
        &tx.tw("transaction.title", &[("id", &draft.id)]),
        th.accent(),
    );
    let [state, body, note, keys] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(4),
        Constraint::Length(3),
        Constraint::Length(2),
    ])
    .areas(inner);
    let (key, style) = match draft.phase {
        _ if draft.is_empty() => ("transaction.state.empty", th.dim()),
        Phase::Editing => ("transaction.state.editing", Style::default()),
        Phase::Sending => ("transaction.state.sending", th.accent()),
        Phase::Unknown => ("transaction.state.unknown", th.warning()),
    };
    f.render_widget(
        Paragraph::new(tx.t(key))
            .style(style)
            .wrap(Wrap { trim: false }),
        state,
    );
    if draft.is_empty() {
        f.render_widget(
            Paragraph::new(steps(m)).wrap(Wrap { trim: false }),
            Rect {
                height: body.height + note.height,
                ..body
            },
        );
    } else {
        let (lines, cursor) = item_lines(m, draft, usize::from(body.width));
        let height = usize::from(body.height);
        let top = (cursor + 1).saturating_sub(height);
        f.render_widget(
            Paragraph::new(lines.into_iter().skip(top).collect::<Vec<_>>()),
            body,
        );
        let over = draft.held_until().is_some_and(|until| until <= m.now);
        if let Some(error) = &draft.error {
            f.render_widget(
                Paragraph::new(format!("{} {error}", th.icon(Severity::Critical)))
                    .style(th.critical())
                    .wrap(Wrap { trim: false }),
                note,
            );
        } else if over && draft.phase == Phase::Editing {
            f.render_widget(
                Paragraph::new(format!(
                    "{} {}",
                    th.icon(Severity::Warning),
                    tx.t("transaction.note-over")
                ))
                .style(th.warning())
                .wrap(Wrap { trim: false }),
                note,
            );
        }
    }
    let editing = draft.phase == Phase::Editing;
    let items = !draft.is_empty();
    let hints = [
        (
            "Enter",
            if draft.phase == Phase::Unknown {
                "transaction.key.repeat"
            } else {
                "transaction.key.commit"
            },
            items && draft.phase != Phase::Sending,
        ),
        ("Del", "transaction.key.remove", items && editing),
        (
            "e",
            "transaction.key.extend",
            !draft.settle.is_empty() && editing,
        ),
        (
            "d",
            "transaction.key.discard",
            draft.phase != Phase::Sending,
        ),
        ("Esc", "transaction.key.continue", true),
    ];
    let mut spans = Vec::new();
    for (key, text, on) in hints {
        spans.push(Span::styled(
            format!(" {key} "),
            if on { th.key() } else { th.dim() },
        ));
        spans.push(Span::styled(
            format!("{} ", tx.t(text)),
            if on { Style::default() } else { th.dim() },
        ));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).wrap(Wrap { trim: false }),
        keys,
    );
}

// ---------- the detail ----------

fn status_severity(status: TxnStatus) -> Severity {
    match status {
        TxnStatus::Committed => Severity::Ok,
        TxnStatus::Aborted => Severity::Critical,
        _ => Severity::Warning,
    }
}

fn status_style(m: &Model, status: TxnStatus) -> Style {
    m.theme.severity(status_severity(status))
}

fn status_word(m: &Model, status: TxnStatus) -> String {
    m.tx().t(&format!("transaction.status.{}", status.word()))
}

fn origin_word(m: &Model, origin: &str, mine: bool) -> String {
    match (mine, origin) {
        (true, _) => m.tx().t("transaction.origin-mine"),
        (_, "kafka") => "Kafka".to_owned(),
        (_, "amqp") => "RabbitMQ".to_owned(),
        _ => "Taba".to_owned(),
    }
}

fn detail_lines(m: &Model, detail: &Detail) -> Vec<Line<'static>> {
    let tx = m.tx();
    let th = m.theme;
    let status = detail
        .outcome
        .as_ref()
        .map(|o| o.status)
        .or(detail.info.as_ref().map(|i| i.status));
    let mut lines = Vec::new();
    let pair = |label: String, value: String| {
        Line::from(vec![
            Span::styled(format!("{label}: "), th.dim()),
            Span::raw(value),
        ])
    };
    let Some(status) = status else {
        lines.push(match &detail.fail {
            Some(fail) if fail.code == "transaction.not-found" || fail.status == 400 => {
                Line::from(Span::styled(
                    format!(
                        "{} {}",
                        th.icon(Severity::Warning),
                        tx.t("transaction.not-found")
                    ),
                    th.warning(),
                ))
            }
            Some(fail) => Line::from(Span::styled(error_text(m, fail), th.critical())),
            None => Line::from(Span::styled(tx.t("state.loading"), th.dim())),
        });
        return lines;
    };
    lines.push(Line::from(Span::styled(
        format!(
            "{} {}",
            th.icon(status_severity(status)),
            status_word(m, status)
        ),
        status_style(m, status),
    )));
    lines.push(Line::from(
        tx.t(&format!("transaction.meaning.{}", status.word())),
    ));
    lines.push(Line::default());
    let reason = detail.outcome.as_ref().and_then(|o| o.reason.as_ref());
    if let Some(reason) = reason {
        lines.push(pair(
            tx.t("transaction.why"),
            format!("{} ({}): {}", reason.code, reason.item, reason.message),
        ));
    }
    if let Some(info) = &detail.info {
        let mine = m.transactions.mine.iter().any(|t| t.info.id == info.id);
        lines.push(pair(tx.t("col.origin"), origin_word(m, &info.origin, mine)));
        if let Some(started) = info.started {
            lines.push(pair(
                tx.t("transaction.started"),
                i18n::date_time(m.lang, started),
            ));
        }
        if let Some(expires) = info.expires {
            lines.push(pair(
                tx.t("transaction.expires"),
                i18n::date_time(m.lang, expires),
            ));
        }
        if !info.topics.is_empty() {
            lines.push(pair(tx.t("col.topics"), info.topics.join(", ")));
        }
        if info.origin == "kafka" {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                tx.t("transaction.kafka-note"),
                th.dim(),
            )));
        }
        let listed = detail.outcome.as_ref().is_some_and(|o| o.items.is_some());
        if let (false, Some(settled), Some(published)) = (listed, info.settled, info.published) {
            lines.push(pair(
                tx.t("transaction.contents"),
                tx.tw(
                    "transaction.contents-of",
                    &[("settled", &settled), ("published", &published)],
                ),
            ));
        }
    }
    lines
}

/// The items of a transaction that was sent, and the line of the one under the cursor. The item that aborted it is
/// marked; the bodies are only known of the ones of this session.
fn outcome_lines(m: &Model, detail: &Detail, width: usize) -> (Vec<Line<'static>>, usize) {
    let tx = m.tx();
    let th = m.theme;
    let mut lines = Vec::new();
    let mut cursor = 0;
    let Some(outcome) = &detail.outcome else {
        return (lines, cursor);
    };
    let mine = m.transactions.mine.iter().find(|t| t.info.id == detail.id);
    let wrong = outcome.reason.as_ref().map(|r| r.item.as_str());
    let mut at = 0;
    let mut item =
        |lines: &mut Vec<Line<'static>>, name: String, what: String, body: Option<&String>| {
            let chosen = at == detail.selected;
            if chosen {
                cursor = lines.len();
            }
            at += 1;
            let marker = if chosen { th.selector() } else { "  " };
            let failed = wrong == Some(name.as_str());
            let icon = if failed {
                format!("{} ", th.icon(Severity::Critical))
            } else {
                String::new()
            };
            let head = format!("{marker}{icon}{what}");
            let room = width.saturating_sub(head.chars().count() + 2);
            let mut spans = vec![Span::styled(
                head,
                if failed {
                    th.critical()
                } else {
                    Style::default()
                },
            )];
            if let Some(body) = body.filter(|_| room > 4) {
                spans.push(Span::styled(format!("  {}", snippet(body, room)), th.dim()));
            }
            lines.push(Line::from(spans));
        };
    let title = |lines: &mut Vec<Line<'static>>, key: &str, n: usize| {
        lines.push(Line::from(Span::styled(
            tx.tw(key, &[("n", &n)]),
            th.title(),
        )));
    };
    let asked = outcome.items.clone().unwrap_or_default();
    if !asked.settle.is_empty() {
        title(&mut lines, "transaction.received", asked.settle.len());
        for (n, settle) in asked.settle.iter().enumerate() {
            let fate = tx.t(&format!(
                "transaction.fate.{}",
                Fate::of_wire(&settle.action).word()
            ));
            item(
                &mut lines,
                format!("settle[{n}]"),
                format!("{fate:<11} {}  {}", settle.topic, settle.id),
                mine.and_then(|t| t.settled.get(n)),
            );
        }
    }
    if !asked.offsets.is_empty() {
        let key = match outcome.status {
            TxnStatus::Aborted => "transaction.not-moved",
            _ => "transaction.moved",
        };
        title(&mut lines, key, asked.offsets.len());
        for (n, to) in asked.offsets.iter().enumerate() {
            let place = tx.tw(
                "transaction.at-offset",
                &[("partition", &to.partition), ("offset", &to.offset)],
            );
            item(
                &mut lines,
                format!("offsets[{n}]"),
                format!("{} · {} → {place}", to.group, to.topic),
                None,
            );
        }
    }
    if !asked.publish.is_empty() {
        title(&mut lines, "transaction.not-published", asked.publish.len());
        for (n, topic) in asked.publish.iter().enumerate() {
            let what = format!("{:<11} {topic}", tx.t("transaction.fate.publish"));
            let body = mine.and_then(|t| t.published.get(n));
            item(&mut lines, format!("publish[{n}]"), what, body);
        }
    }
    if !outcome.results.is_empty() {
        title(
            &mut lines,
            "transaction.published-to",
            outcome.results.len(),
        );
    }
    for (n, result) in outcome.results.iter().enumerate() {
        let place = match (&result.deliveries, result.place, &result.id) {
            (Some(copies), ..) if copies.is_empty() => tx.t("transaction.no-deliveries"),
            (Some(copies), ..) => copies.join(", "),
            (_, Some((partition, offset)), _) => tx.tw(
                "transaction.at-offset",
                &[("partition", &partition), ("offset", &offset)],
            ),
            (_, _, Some(id)) => format!("id {id}"),
            _ => tx.t("transaction.pending"),
        };
        let body = mine.and_then(|t| t.published.get(n));
        item(
            &mut lines,
            format!("publish[{n}]"),
            format!("{} → {place}", result.topic),
            body,
        );
    }
    (lines, cursor)
}

pub fn draw_detail(f: &mut Frame, area: Rect, m: &Model, detail: &Detail) {
    let tx = m.tx();
    let th = m.theme;
    let width = area.width.min(100);
    let inside = usize::from(width.saturating_sub(4)).max(1);
    let lines = detail_lines(m, detail);
    let (items, cursor) = outcome_lines(m, detail, inside);
    // The sentences wrap, and the items do not.
    let head: usize = lines.iter().map(|l| l.width() / inside + 1).sum();
    let most = area.height.saturating_sub(2);
    let height = u16::try_from(head + items.len() + 4).unwrap_or(u16::MAX);
    let rect = centered(area, width, height.min(most));
    let inner = popup(
        f,
        rect,
        &tx.tw("transaction.title", &[("id", &detail.id)]),
        th.accent(),
    );
    let [body, list, hint] = Layout::vertical([
        Constraint::Length(u16::try_from(head).unwrap_or(u16::MAX)),
        Constraint::Min(u16::from(!items.is_empty()) * 4),
        Constraint::Length(1),
    ])
    .areas(inner);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
    let visible = usize::from(list.height);
    let more = items.len() > visible;
    let top = (cursor + 1).saturating_sub(visible);
    f.render_widget(
        Paragraph::new(items.into_iter().skip(top).collect::<Vec<_>>()),
        list,
    );
    let mut keys = tx.t("popup.close");
    if more {
        keys = format!("↑ ↓ {} · {keys}", tx.t("hint.chart"));
    }
    f.render_widget(Paragraph::new(keys).style(th.dim()), hint);
}

// ---------- the tab ----------

pub fn draw(f: &mut Frame, area: Rect, m: &Model) {
    let tx = m.tx();
    let th = m.theme;
    let chart = if !m.is_admin() {
        0
    } else if area.height >= 30 {
        12
    } else {
        8
    };
    let [head, chart_area, list, note] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(chart),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(area);
    f.render_widget(Paragraph::new(head_line(m)), head);
    if chart > 0 {
        draw_chart(f, chart_area, m);
    }
    let rows = rows(m);
    if rows.is_empty() {
        draw_empty(f, list, m);
    } else {
        draw_table(f, list, m, &visible(m));
    }
    let text = if !m.is_admin() {
        tx.t("transaction.only-mine")
    } else if let Some(fail) = &m.transactions.list.error {
        error_text(m, fail)
    } else {
        String::new()
    };
    f.render_widget(Paragraph::new(format!(" {text}")).style(th.warning()), note);
}

fn head_line(m: &Model) -> Line<'static> {
    let tx = m.tx();
    let th = m.theme;
    let mut spans = vec![Span::styled(
        format!(" {} ", tx.t("tab.transactions")),
        th.title(),
    )];
    if let Some((committed, aborted)) = m.transactions.totals() {
        let n = |v: f64| i18n::group(m.lang, v.max(0.0) as u64);
        spans.push(Span::styled(
            tx.tw(
                "transaction.totals",
                &[("committed", &n(committed)), ("aborted", &n(aborted))],
            ),
            th.dim(),
        ));
    }
    Line::from(spans)
}

/// What to do when there is none to show: how to make the first one.
fn draw_empty(f: &mut Frame, area: Rect, m: &Model) {
    let tx = m.tx();
    let th = m.theme;
    let block = Block::bordered()
        .border_style(th.accent())
        .title(format!(" {} ", tx.t("transaction.list-empty")));
    if m.is_admin() && m.transactions.list.data.is_none() && m.transactions.list.error.is_none() {
        f.render_widget(
            Paragraph::new(tx.t("state.loading"))
                .style(th.dim())
                .block(block),
            area,
        );
        return;
    }
    let mut lines = vec![Line::from(vec![
        Span::styled("T ", th.key()),
        Span::raw(tx.t("transaction.begin")),
    ])];
    lines.extend(steps(m).into_iter().skip(1));
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        area,
    );
}

fn draw_table(f: &mut Frame, area: Rect, m: &Model, rows: &[(TxnInfo, bool)]) {
    let tx = m.tx();
    let th = m.theme;
    let selected = selected_index(m, rows);
    let capacity = usize::from(area.height.saturating_sub(3)).max(1);
    let start = selected.saturating_sub(capacity - 1);
    let running = rows.iter().filter(|(i, _)| i.status.in_progress()).count();
    let wide = area.width >= 100;
    let widths = [
        Constraint::Length(11),
        Constraint::Length(if wide { 38 } else { 13 }),
        Constraint::Length(9),
        Constraint::Length(14),
        Constraint::Length(8),
        Constraint::Fill(1),
    ];
    let count = |n: Option<u64>| n.map_or_else(|| "—".to_owned(), |n| n.to_string());
    let body: Vec<TableRow> = rows
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .map(|(i, (info, mine))| {
            let marker = if i == selected { th.selector() } else { "  " };
            let at = info.started.map_or_else(|| "—".to_owned(), i18n::clock);
            let id = if wide || info.origin == "kafka" {
                info.id.clone()
            } else {
                short_id(&info.id)
            };
            let last = match &info.reason {
                Some(reason) => format!("{} · {reason}", info.topics.join(", ")),
                None => info.topics.join(", "),
            };
            let line = TableRow::new(vec![
                Cell::from(format!("{marker}{at}")),
                Cell::from(id),
                Cell::from(origin_word(m, &info.origin, *mine)).style(if *mine {
                    th.accent()
                } else {
                    Style::default()
                }),
                Cell::from(status_word(m, info.status)).style(status_style(m, info.status)),
                Cell::from(if info.settled.is_none() && info.published.is_none() {
                    "—".to_owned()
                } else {
                    format!("{} → {}", count(info.settled), count(info.published))
                }),
                Cell::from(last),
            ]);
            if i == selected {
                line.style(th.selected())
            } else {
                line
            }
        })
        .collect();
    let title = tx.tw(
        "transaction.list-title",
        &[("running", &running), ("ended", &(rows.len() - running))],
    );
    let title = if !m.is_admin() {
        title
    } else if m.transactions.live {
        format!("{title} · {}", tx.t("messages.live"))
    } else {
        format!("{title} · {}", tx.t("messages.paused"))
    };
    f.render_widget(
        Table::new(body, widths)
            .header(
                TableRow::new([
                    tx.t("col.time"),
                    tx.t("col.id"),
                    tx.t("col.origin"),
                    tx.t("col.state"),
                    tx.t("col.in-out"),
                    tx.t("col.topics"),
                ])
                .style(th.title()),
            )
            .block(
                Block::bordered()
                    .border_style(th.accent())
                    .title(format!(" {title} ")),
            ),
        area,
    );
}

/// Committed and aborted per second in the whole cluster.
fn draw_chart(f: &mut Frame, area: Rect, m: &Model) {
    let tx = m.tx();
    let th = m.theme;
    let lines: [(&str, Style, &Option<crate::tui::history::Ring>); 2] = [
        (
            "transaction.chart.committed",
            th.ok(),
            &m.transactions.committed,
        ),
        (
            "transaction.chart.aborted",
            th.critical(),
            &m.transactions.aborted,
        ),
    ];
    let points: Vec<Vec<Point>> = lines
        .iter()
        .map(|(_, _, ring)| {
            ring.as_ref()
                .map(|r| r.window(m.now, WINDOW_MS))
                .unwrap_or_default()
        })
        .collect();
    let mut title = vec![Span::raw(format!(" {} ", tx.t("transaction.chart.title")))];
    for (i, (key, style, _)) in lines.iter().enumerate() {
        let now = points[i].last().map_or_else(
            || "—".to_owned(),
            |p| fmt_unit(m.lang, Unit::PerSecond, p.value),
        );
        title.push(Span::styled(
            format!(" {} {} {now} ", th.marker(i), tx.t(key)),
            *style,
        ));
    }
    let block = Block::bordered().title(Line::from(title));
    if points.iter().all(Vec::is_empty) {
        f.render_widget(
            Paragraph::new(tx.t("chart.no-data"))
                .style(th.dim())
                .block(block),
            area,
        );
        return;
    }
    let high = points
        .iter()
        .flatten()
        .map(|p| p.value)
        .fold(0.0, f64::max)
        .max(0.1);
    let xy: Vec<Vec<(f64, f64)>> = points
        .iter()
        .map(|line| {
            line.iter()
                .map(|p| ((p.at as f64 - m.now as f64) / 1000.0, p.value))
                .collect()
        })
        .collect();
    let datasets: Vec<Dataset> = xy
        .iter()
        .zip(&lines)
        .map(|(points, (_, style, _))| {
            Dataset::default()
                .marker(if th.ascii {
                    Marker::Dot
                } else {
                    Marker::Braille
                })
                .graph_type(GraphType::Line)
                .style(*style)
                .data(points)
        })
        .collect();
    let window = WINDOW_MS as f64 / 1000.0;
    f.render_widget(
        Chart::new(datasets)
            .legend_position(None)
            .block(block)
            .x_axis(
                Axis::default()
                    .bounds([-window, 0.0])
                    .labels(vec![
                        format!("-{}", i18n::duration(WINDOW_MS / 1000)),
                        tx.t("chart.now"),
                    ])
                    .style(th.dim()),
            )
            .y_axis(
                Axis::default()
                    .bounds([0.0, high])
                    .labels(vec![
                        fmt_unit(m.lang, Unit::PerSecond, 0.0),
                        fmt_unit(m.lang, Unit::PerSecond, high),
                    ])
                    .style(th.dim()),
            ),
        area,
    );
}
