//! The drawing of the Messages view of a topic: the counters of the queue, the messages this session received and
//! the detail of the selected one.

use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Paragraph, Row as TableRow, Table, Wrap};
use ratatui::Frame;

use crate::tui::api::TopicKind;
use crate::tui::i18n;
use crate::tui::model::{BodyView, Model, Received, TopicMonitor};
use crate::tui::screens::topics::messages::is_held;
use crate::tui::screens::topics::monitor::line_points;
use crate::tui::screens::topics::monitor::view::head_line;
use crate::tui::screens::transactions;

pub fn draw(f: &mut Frame, area: Rect, m: &Model, mon: &TopicMonitor) {
    let th = m.theme;
    let [head, counters, table, detail, last] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(8),
        Constraint::Length(1),
    ])
    .areas(area);

    f.render_widget(Paragraph::new(head_line(m, mon)), head);

    f.render_widget(
        Paragraph::new(counters_text(m, mon)).style(th.dim()),
        counters,
    );
    if mon.kind == TopicKind::Stream {
        let width = if table.width >= 100 { 26 } else { 20 };
        let [list, records] =
            Layout::horizontal([Constraint::Length(width), Constraint::Min(30)]).areas(table);
        draw_partitions(f, list, m, mon);
        draw_table(f, records, m, mon);
    } else {
        draw_table(f, table, m, mon);
    }
    draw_detail(f, detail, m, mon);

    if let Some((severity, text)) = &mon.messages.last {
        f.render_widget(
            Paragraph::new(format!(" {} {text}", th.icon(*severity))).style(th.severity(*severity)),
            last,
        );
    }
}

/// The truth about the queue, from the sampler (TUI-MSG-09): the rows below are only what was received.
fn counters_text(m: &Model, mon: &TopicMonitor) -> String {
    let tx = m.tx();
    match mon.kind {
        TopicKind::Distributor => return tx.t("messages.distributor"),
        TopicKind::Stream => return browse_text(m, mon),
        TopicKind::Queue => {}
    }
    let now_of = |key: &str| line_points(m, mon, key).last().map(|p| p.value);
    let count = |value: Option<f64>| {
        value.map_or_else(
            || "—".to_owned(),
            |v| i18n::group(m.lang, v.round().max(0.0) as u64),
        )
    };
    let (visible, invisible) = (now_of("visible"), now_of("invisible"));
    let depth = visible.zip(invisible).map(|(v, i)| v + i);
    let oldest = now_of("oldest").map_or_else(|| "—".to_owned(), |s| i18n::duration(s as u64));
    tx.tw(
        "messages.counters",
        &[
            ("visible", &count(visible)),
            ("invisible", &count(invisible)),
            ("depth", &count(depth)),
            ("age", &oldest),
        ],
    )
}

/// Where the browsing of a stream is: the partition, the records it keeps and the offsets the rows show.
fn browse_text(m: &Model, mon: &TopicMonitor) -> String {
    let tx = m.tx();
    let rows = &mon.messages.rows;
    // The rows go from the newest down: the range is told from the oldest to the newest.
    let first = rows.last().and_then(|r| r.position).map(|(_, o)| o);
    let last = rows.first().and_then(|r| r.position).map(|(_, o)| o);
    let partition = mon
        .partitions
        .as_ref()
        .and_then(|ps| ps.iter().find(|p| p.partition as usize == mon.partition));
    let kept = partition
        .and_then(|p| p.start_offset.zip(p.end_offset))
        .map_or_else(|| "—".to_owned(), |(start, end)| format!("{start}–{end}"));
    let showing = first
        .zip(last)
        .map_or_else(|| "—".to_owned(), |(a, b)| format!("{a}–{b}"));
    let mut text = tx.tw(
        "messages.stream-browse",
        &[
            ("partition", &mon.partition),
            ("kept", &kept),
            ("showing", &showing),
        ],
    );
    // The group of reference: where it is in this partition (D345).
    match (super::group_at(mon), &mon.messages.group) {
        (Some((group, committed, lag)), _) => {
            let lag = i18n::group(m.lang, lag);
            text = format!(
                "{text} · {}",
                tx.tw(
                    "messages.group-at",
                    &[("group", &group), ("committed", &committed), ("lag", &lag)],
                )
            );
        }
        (None, Some(group)) => {
            text = format!(
                "{text} · {}",
                tx.tw("messages.group-absent", &[("group", group)])
            );
        }
        (None, None) => {}
    }
    // The keys last: on a narrow screen they are what is cut.
    format!("{text} · {}", tx.t("messages.stream-keys"))
}

/// The partitions of the stream, the one browsed under the cursor, each with the records it keeps.
fn draw_partitions(f: &mut Frame, area: Rect, m: &Model, mon: &TopicMonitor) {
    let tx = m.tx();
    let th = m.theme;
    let count = match &mon.partitions {
        Some(ps) if !ps.is_empty() => ps.len(),
        _ => m
            .topics
            .list
            .data
            .as_ref()
            .and_then(|ts| ts.iter().find(|t| t.name == mon.name))
            .and_then(|t| t.partitions)
            .map_or(0, |n| n as usize),
    };
    let inner = usize::from(area.width.saturating_sub(2));
    let capacity = usize::from(area.height.saturating_sub(2)).max(1);
    let start = mon.partition.saturating_sub(capacity - 1);
    let lines: Vec<Line> = (0..count)
        .skip(start)
        .take(capacity)
        .map(|p| {
            let marker = if p == mon.partition {
                th.selector()
            } else {
                "  "
            };
            let info = mon
                .partitions
                .as_ref()
                .and_then(|ps| ps.iter().find(|i| i.partition as usize == p));
            let records = info
                .and_then(|i| i.start_offset.zip(i.end_offset))
                .map(|(s, e)| i18n::group(m.lang, e.saturating_sub(s)));
            let unanswered = info.is_some() && records.is_none();
            // With a group of reference, each partition shows how far behind the group is in it.
            let lag = mon.messages.group.as_ref().map(|group| {
                info.and_then(|i| i.groups.iter().find(|(name, ..)| name == group))
                    .map_or_else(|| "—".to_owned(), |(_, _, lag)| i18n::group(m.lang, *lag))
            });
            let name = format!("{marker}p{p}");
            let value = lag.or(records).unwrap_or_else(|| "—".to_owned());
            let pad = inner
                .saturating_sub(name.chars().count() + value.chars().count())
                .max(1);
            let style = if p == mon.partition {
                th.selected()
            } else if unanswered {
                th.warning()
            } else {
                Style::default()
            };
            Line::from(Span::styled(
                format!("{name}{}{value}", " ".repeat(pad)),
                style,
            ))
        })
        .collect();
    let title = match &mon.messages.group {
        Some(group) => tx.tw("messages.partitions-lag", &[("group", group)]),
        None => tx.t("messages.partitions"),
    };
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(format!(" {title} "))
                .border_style(th.accent()),
        ),
        area,
    );
}

/// The open message as a dialog: its facts and body, what the hold allows, and the keys.
pub fn draw_dialog(f: &mut Frame, area: Rect, m: &Model) {
    let tx = m.tx();
    let th = m.theme;
    let Some(mon) = &m.topics.monitor else { return };
    let rows = &mon.messages.rows;
    let Some(row) = rows.get(mon.messages.selected.min(rows.len().saturating_sub(1))) else {
        return;
    };
    let held = is_held(row, m.now);
    let rect = crate::tui::view::widgets::centered(area, 96, area.height.saturating_sub(2));
    let inner = crate::tui::view::widgets::popup(
        f,
        rect,
        &tx.tw("messages.dialog-title", &[("id", &row.id)]),
        th.accent(),
    );
    let [state_area, facts_area, body_area, last_area, keys_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let (state, style) = if row.position.is_some() {
        (tx.t("messages.dialog.kept"), Style::default())
    } else if row.acked {
        (tx.t("messages.dialog.deleted"), th.dim())
    } else if held {
        let secs = row
            .held_until
            .unwrap_or(0)
            .saturating_sub(m.now)
            .div_ceil(1000);
        (
            tx.tw("messages.dialog.held", &[("secs", &secs)]),
            th.warning(),
        )
    } else {
        (tx.t("messages.dialog.expired"), th.critical())
    };
    let fate = transactions::fate_of(m, &mon.name, &row.id).filter(|_| held);
    let state = match fate {
        Some(fate) => {
            let what = tx.t(&format!("transaction.fate.{}", fate.word()));
            format!(
                "{state} {}",
                tx.tw("transaction.dialog", &[("what", &what)])
            )
        }
        None => state,
    };
    f.render_widget(
        Paragraph::new(state)
            .style(style)
            .wrap(Wrap { trim: false }),
        state_area,
    );
    let received = i18n::clock(read_at(m, row));
    let facts = match row.position {
        Some(_) => {
            let mut facts = facts_text(m, row);
            if let Some(published) = row.published {
                let at = i18n::date_time(m.lang, published);
                facts = format!(
                    "{facts} · {}",
                    tx.tw("messages.dialog.published-at", &[("at", &at)])
                );
            }
            facts = format!(
                "{facts} · {}",
                tx.tw("messages.dialog.read-at", &[("at", &received)])
            );
            if let Some(headers) = headers_text(m, row) {
                facts = format!("{facts}\n{headers}");
            }
            facts
        }
        None => tx.tw(
            "messages.dialog.facts",
            &[
                (
                    "group",
                    &row.group.clone().unwrap_or_else(|| "—".to_owned()),
                ),
                ("type", &row.content_type),
                ("size", &i18n::group(m.lang, row.size as u64)),
                ("deliveries", &row.deliveries),
                ("at", &received),
            ],
        ),
    };
    f.render_widget(
        Paragraph::new(facts)
            .style(th.dim())
            .wrap(Wrap { trim: false }),
        facts_area,
    );
    let (shown, applied) = super::format::lines(&row.raw, mon.messages.view);
    let mut body: Vec<Line> = shown.into_iter().map(Line::from).collect();
    if !applied {
        body.insert(
            0,
            Line::from(Span::styled(
                tx.t("messages.dialog.not-formattable"),
                th.warning(),
            )),
        );
    }
    if row.raw.len() < row.size {
        body.push(Line::from(Span::styled(
            tx.tw(
                "messages.truncated",
                &[("size", &i18n::group(m.lang, row.size as u64))],
            ),
            th.dim(),
        )));
    }
    let mode = match mon.messages.view {
        BodyView::Sent => tx.t("messages.dialog.as-sent"),
        BodyView::Formatted => tx.t("messages.dialog.formatted"),
        BodyView::Base64 => tx.t("messages.dialog.base64"),
    };
    f.render_widget(
        Paragraph::new(body)
            .block(Block::bordered().title(format!(" {mode} ")))
            .wrap(Wrap { trim: false }),
        body_area,
    );
    if let Some((severity, text)) = &mon.messages.last {
        f.render_widget(
            Paragraph::new(format!(" {} {text}", th.icon(*severity))).style(th.severity(*severity)),
            last_area,
        );
    }
    let keys_style = if held { th.key() } else { th.dim() };
    // The way in use is bold.
    let mark = |view: BodyView| {
        if mon.messages.view == view {
            Style::default()
                .add_modifier(ratatui::style::Modifier::BOLD | ratatui::style::Modifier::UNDERLINED)
        } else {
            Style::default()
        }
    };
    let mut keys = vec![
        Span::styled(" v ", keys_style),
        Span::styled(
            tx.t("messages.dialog.change"),
            if held { Style::default() } else { th.dim() },
        ),
        Span::styled("  d ", keys_style),
        Span::styled(
            tx.t("messages.dialog.delete"),
            if held { Style::default() } else { th.dim() },
        ),
        Span::styled("  f ", th.key()),
        Span::styled(tx.t("messages.dialog.format"), mark(BodyView::Formatted)),
        Span::styled("  b ", th.key()),
        Span::styled("base64", mark(BodyView::Base64)),
        Span::styled("  Esc ", th.key()),
        Span::raw(tx.t("messages.dialog.close")),
    ];
    if transactions::draft(m).is_some() {
        keys.insert(4, Span::styled("  D ", keys_style));
        keys.insert(
            5,
            Span::styled(
                tx.t("hint.dead"),
                if held { Style::default() } else { th.dim() },
            ),
        );
    }
    f.render_widget(Paragraph::new(Line::from(keys)), keys_area);
}

fn state_text(m: &Model, row: &Received) -> (String, Style) {
    let tx = m.tx();
    let th = m.theme;
    if row.position.is_some() {
        (tx.t("messages.state.kept"), Style::default())
    } else if row.acked {
        (tx.t("messages.state.deleted"), th.dim())
    } else if is_held(row, m.now) {
        let secs = row
            .held_until
            .unwrap_or(0)
            .saturating_sub(m.now)
            .div_ceil(1000);
        if let Some(fate) = m
            .topics
            .monitor
            .as_ref()
            .and_then(|mon| transactions::fate_of(m, &mon.name, &row.id))
        {
            let what = tx.t(&format!("transaction.fate.{}", fate.word()));
            return (format!("{} {what} {secs}s", th.marker(1)), th.accent());
        }
        (
            tx.tw("messages.state.held", &[("secs", &secs)]),
            th.warning(),
        )
    } else {
        (tx.t("messages.state.visible"), Style::default())
    }
}

/// The facts of a row under its id: a record of a stream has its place and key, a message its deliveries.
fn facts_text(m: &Model, row: &Received) -> String {
    let tx = m.tx();
    let size = i18n::group(m.lang, row.size as u64);
    match row.position {
        Some((partition, offset)) => tx.tw(
            "messages.facts-stream",
            &[
                ("partition", &partition),
                ("offset", &offset),
                ("key", &row.group.clone().unwrap_or_else(|| "—".to_owned())),
                ("type", &row.content_type),
                ("size", &size),
            ],
        ),
        None => tx.tw(
            "messages.facts",
            &[
                ("type", &row.content_type),
                ("size", &size),
                ("deliveries", &row.deliveries),
            ],
        ),
    }
}

/// The headers of a record, `name=value` side by side; `None` when it has none.
fn headers_text(m: &Model, row: &Received) -> Option<String> {
    if row.headers.is_empty() {
        return None;
    }
    let pairs: Vec<String> = row
        .headers
        .iter()
        .map(|(name, value)| match value {
            Some(value) => format!("{name}={value}"),
            None => name.clone(),
        })
        .collect();
    Some(
        m.tx()
            .tw("messages.headers", &[("headers", &pairs.join(" · "))]),
    )
}

/// When the row was read or received, as a wall-clock time (ms since the epoch).
fn read_at(m: &Model, row: &Received) -> i64 {
    m.wall_ms - i64::try_from(m.now.saturating_sub(row.at)).unwrap_or(0)
}

/// One line of the body for a table cell: line breaks become spaces.
fn snippet(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn draw_table(f: &mut Frame, area: Rect, m: &Model, mon: &TopicMonitor) {
    let tx = m.tx();
    let th = m.theme;
    let rows = &mon.messages.rows;
    let title_key = if mon.kind == TopicKind::Stream {
        "messages.title-stream"
    } else {
        "messages.title"
    };
    let mut title = tx.tw(title_key, &[("n", &rows.len())]);
    // Browsing a stream: whether a page is coming, and whether the view follows the newest records.
    if mon.kind == TopicKind::Stream {
        if let Some(find) = &mon.messages.find {
            // A filter (D346): only the records with the text, out of how many were read.
            let read = i18n::group(m.lang, find.read as u64);
            let filter = tx.tw(
                "messages.filter-title",
                &[("text", &find.text), ("read", &read)],
            );
            title = format!("{title} · {filter}");
            if mon.messages.page.is_some() {
                title = format!("{title} · {}", tx.t("messages.loading"));
            }
        } else if mon.messages.page.is_some() {
            title = format!("{title} · {}", tx.t("messages.loading"));
        } else if mon.messages.live {
            title = format!("{title} · {}", tx.t("messages.live"));
        } else {
            title = format!("{title} · {}", tx.t("messages.paused"));
        }
    }
    let block = Block::bordered()
        .border_style(th.accent())
        .title(format!(" {title} "));
    if rows.is_empty() {
        let text = match (mon.kind, &mon.messages.find) {
            (TopicKind::Distributor, _) => tx.t("messages.empty-distributor"),
            (TopicKind::Stream, _) if mon.messages.page.is_some() => tx.t("messages.loading"),
            (TopicKind::Stream, Some(find)) => {
                let read = i18n::group(m.lang, find.read as u64);
                tx.tw(
                    "messages.empty-filter",
                    &[("text", &find.text), ("read", &read)],
                )
            }
            (TopicKind::Stream, None) => tx.t("messages.empty-stream"),
            (TopicKind::Queue, _) => tx.t("messages.empty"),
        };
        f.render_widget(
            Paragraph::new(text)
                .style(th.dim())
                .wrap(Wrap { trim: false })
                .block(block),
            area,
        );
        return;
    }
    let selected = mon.messages.selected.min(rows.len() - 1);
    let capacity = usize::from(area.height.saturating_sub(3)).max(1);
    let start = selected.saturating_sub(capacity - 1);
    let wide = area.width >= 100;
    // A record of a stream has a place (partition:offset), a key and headers instead of an id, a group and deliveries.
    let stream = mon.kind == TopicKind::Stream;
    let headers = if stream {
        [
            tx.t("col.time"),
            tx.t("col.position"),
            tx.t("col.key"),
            tx.t("col.headers"),
            tx.t("col.state"),
            tx.t("col.size"),
            tx.t("col.body"),
        ]
    } else {
        [
            tx.t("col.time"),
            tx.t("col.id"),
            tx.t("col.group"),
            tx.t("col.deliveries"),
            tx.t("col.state"),
            tx.t("col.size"),
            tx.t("col.body"),
        ]
    };
    // What the open transaction does to a message is longer than its plain state.
    let state = if wide || transactions::draft(m).is_some() {
        18
    } else {
        14
    };
    let widths = if wide {
        [10, 14, 16, 5, state, 8, 0]
    } else {
        [10, 11, 10, 4, state, 6, 0]
    };
    let widths: Vec<Constraint> = widths
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i == 6 {
                Constraint::Fill(1)
            } else {
                Constraint::Length(*w)
            }
        })
        .collect();
    let right = |text: String| Cell::from(Line::from(text).alignment(Alignment::Right));
    // With a group of reference, the state of a record is whether the group processed it (D345).
    let group = super::group_at(mon);
    // In a queue the rows with the text are highlighted; in a stream the filter already shows only them.
    let find = mon
        .messages
        .find
        .as_ref()
        .filter(|_| mon.kind != TopicKind::Stream)
        .map(|f| f.text.as_str());
    let table_rows: Vec<TableRow> = rows
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .map(|(i, row)| {
            let marker = if i == selected { th.selector() } else { "  " };
            // A record shows when it was published (D344); a message of a queue, when it was received.
            let at = i18n::clock(row.published.unwrap_or_else(|| read_at(m, row)));
            let (state, state_style) = match (row.position, group) {
                (Some((_, offset)), Some((_, committed, _))) if offset >= committed => {
                    (tx.t("messages.state.pending"), th.warning())
                }
                (Some(_), Some(_)) => (tx.t("messages.state.consumed"), th.dim()),
                _ => state_text(m, row),
            };
            let found = find.is_some_and(|text| super::row_matches(row, text));
            let (first, third) = match row.position {
                Some((partition, offset)) => (
                    format!("{partition}:{offset}"),
                    row.headers.len().to_string(),
                ),
                None => (
                    crate::tui::model::short_id(&row.id),
                    row.deliveries.to_string(),
                ),
            };
            let cells = vec![
                Cell::from(format!("{marker}{at}")),
                Cell::from(first),
                Cell::from(row.group.clone().unwrap_or_else(|| "—".to_owned())),
                right(third),
                Cell::from(state).style(state_style),
                right(i18n::group(m.lang, row.size as u64)),
                Cell::from(snippet(&row.body)),
            ];
            let line = TableRow::new(cells);
            if i == selected {
                line.style(th.selected())
            } else if found {
                line.style(th.accent())
            } else if row.acked {
                line.style(th.dim())
            } else {
                line
            }
        })
        .collect();
    let table = Table::new(table_rows, widths)
        .header(TableRow::new(headers).style(th.title()))
        .block(block);
    f.render_widget(table, area);
}

fn draw_detail(f: &mut Frame, area: Rect, m: &Model, mon: &TopicMonitor) {
    let tx = m.tx();
    let th = m.theme;
    let block = Block::bordered().title(format!(" {} ", tx.t("messages.detail")));
    let rows = &mon.messages.rows;
    let Some(row) = rows.get(mon.messages.selected.min(rows.len().saturating_sub(1))) else {
        f.render_widget(
            Paragraph::new(tx.t("messages.no-selection"))
                .style(th.dim())
                .block(block),
            area,
        );
        return;
    };
    let (state, state_style) = state_text(m, row);
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{} ", tx.t("col.id")), th.dim()),
            Span::raw(row.id.clone()),
            Span::styled(format!("  {} ", tx.t("col.state")), th.dim()),
            Span::styled(state, state_style),
        ]),
        Line::from(Span::styled(facts_text(m, row), th.dim())),
    ];
    if let Some(headers) = headers_text(m, row) {
        lines.push(Line::from(Span::styled(headers, th.dim())));
    }
    lines.extend(row.body.lines().map(|line| Line::from(line.to_owned())));
    if row.body.len() < row.size {
        lines.push(Line::from(Span::styled(
            tx.tw(
                "messages.truncated",
                &[("size", &i18n::group(m.lang, row.size as u64))],
            ),
            th.dim(),
        )));
    }
    f.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}
