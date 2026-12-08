//! The Partitions view of a stream (`t` on the list): one row per partition (its primary, its replicas, the first
//! offset still kept and the confirmed end) and, below, the lag of each consumer group, summed over the partitions
//! and in the partition under the cursor. Each partition is read from its own primary; one whose primary did not
//! answer has no offsets and no groups, and the view says so (PRB-161).

use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Cell, Paragraph, Row as TableRow, Table, Wrap};
use ratatui::Frame;
use taba_client::stream::PartitionInfo;

use crate::tui::api::Severity;
use crate::tui::i18n;
use crate::tui::model::{short_id, Model, TopicMonitor};
use crate::tui::screens::topics::monitor::view::head_line;
use crate::tui::screens::topics::monitor::{group_lags, is_unanswered};

/// The most rows the groups table takes, its border and header included.
const GROUPS_HEIGHT: u16 = 9;

pub fn draw(f: &mut Frame, area: Rect, m: &Model, mon: &TopicMonitor) {
    let th = m.theme;
    // The groups take what their rows need (one line of text when there is none), up to a limit.
    let group_rows = mon
        .partitions
        .as_deref()
        .map_or(1, |p| group_lags(p).len().max(1));
    let groups_height = u16::try_from(group_rows + 3)
        .unwrap_or(GROUPS_HEIGHT)
        .min(GROUPS_HEIGHT);
    let [head, summary, table, groups, note] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(groups_height),
        Constraint::Length(2),
    ])
    .areas(area);
    f.render_widget(Paragraph::new(head_line(m, mon)), head);
    let tx = m.tx();
    let Some(partitions) = &mon.partitions else {
        f.render_widget(
            Paragraph::new(tx.t("partitions.loading")).style(th.dim()),
            summary,
        );
        return;
    };
    f.render_widget(
        Paragraph::new(summary_text(m, partitions)).style(th.dim()),
        summary,
    );
    let selected = mon.partition.min(partitions.len().saturating_sub(1));
    draw_partitions(f, table, m, partitions, selected);
    draw_groups(f, groups, m, partitions, selected);
    let unanswered: Vec<String> = partitions
        .iter()
        .filter(|p| is_unanswered(p))
        .map(|p| p.partition.to_string())
        .collect();
    let (text, style) = if unanswered.is_empty() {
        (tx.t("partitions.note"), th.dim())
    } else {
        (
            format!(
                "{} {}",
                th.icon(Severity::Warning),
                tx.tw("partitions.unanswered", &[("list", &unanswered.join(", "))])
            ),
            th.warning(),
        )
    };
    f.render_widget(
        Paragraph::new(text).style(style).wrap(Wrap { trim: false }),
        note,
    );
}

/// How many partitions, how many records they keep and how many groups read them.
fn summary_text(m: &Model, partitions: &[PartitionInfo]) -> String {
    let kept: u64 = partitions.iter().map(records).sum();
    m.tx().tw(
        "partitions.summary",
        &[
            ("n", &partitions.len()),
            ("records", &i18n::group(m.lang, kept)),
            ("groups", &group_lags(partitions).len()),
        ],
    )
}

/// The records a partition keeps: from its first offset still kept to its confirmed end.
fn records(p: &PartitionInfo) -> u64 {
    match (p.start_offset, p.end_offset) {
        (Some(start), Some(end)) => end.saturating_sub(start),
        _ => 0,
    }
}

fn offset_text(m: &Model, offset: Option<u64>) -> String {
    offset.map_or_else(|| "—".to_owned(), |o| i18n::group(m.lang, o))
}

fn right(text: String) -> Cell<'static> {
    Cell::from(Line::from(text).alignment(Alignment::Right))
}

fn draw_partitions(
    f: &mut Frame,
    area: Rect,
    m: &Model,
    partitions: &[PartitionInfo],
    selected: usize,
) {
    let tx = m.tx();
    let th = m.theme;
    let block = Block::bordered()
        .border_style(th.accent())
        .title(format!(" {} ", tx.t("partitions.title")));
    let capacity = usize::from(area.height.saturating_sub(3)).max(1);
    let start = selected.saturating_sub(capacity - 1);
    let header = TableRow::new(vec![
        Cell::from(tx.t("col.partition")),
        Cell::from(tx.t("col.primary")),
        Cell::from(tx.t("col.replicas")),
        right(tx.t("col.start")),
        right(tx.t("col.end")),
        right(tx.t("col.records")),
    ])
    .style(th.title());
    let rows: Vec<TableRow> = partitions
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .map(|(i, p)| {
            let marker = if i == selected { th.selector() } else { "  " };
            let primary = p
                .primary
                .as_deref()
                .map_or_else(|| "—".to_owned(), short_id);
            let replicas = if p.replicas.is_empty() {
                "—".to_owned()
            } else {
                p.replicas
                    .iter()
                    .map(|r| short_id(r))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let row = TableRow::new(vec![
                Cell::from(format!("{marker}{}", p.partition)),
                Cell::from(primary),
                Cell::from(replicas),
                right(offset_text(m, p.start_offset)),
                right(offset_text(m, p.end_offset)),
                right(if is_unanswered(p) {
                    "—".to_owned()
                } else {
                    i18n::group(m.lang, records(p))
                }),
            ]);
            if i == selected {
                row.style(th.selected())
            } else if is_unanswered(p) {
                row.style(th.warning())
            } else {
                row
            }
        })
        .collect();
    let widths = [
        Constraint::Length(9),
        Constraint::Length(11),
        Constraint::Fill(1),
        Constraint::Length(9),
        Constraint::Length(9),
        Constraint::Length(9),
    ];
    f.render_widget(Table::new(rows, widths).header(header).block(block), area);
}

/// The lag of each group: over the whole stream, and in the partition under the cursor (its committed offset too).
fn draw_groups(
    f: &mut Frame,
    area: Rect,
    m: &Model,
    partitions: &[PartitionInfo],
    selected: usize,
) {
    let tx = m.tx();
    let th = m.theme;
    let current = partitions.get(selected);
    let block = Block::bordered().border_style(th.accent()).title(format!(
        " {} ",
        tx.tw(
            "partitions.groups-title",
            &[("partition", &current.map_or(0, |p| p.partition))]
        )
    ));
    let lags = group_lags(partitions);
    if lags.is_empty() {
        f.render_widget(
            Paragraph::new(tx.t("partitions.no-groups"))
                .style(th.dim())
                .wrap(Wrap { trim: false })
                .block(block),
            area,
        );
        return;
    }
    let header = TableRow::new(vec![
        Cell::from(tx.t("col.group")),
        right(tx.t("col.lag-total")),
        right(tx.t("col.committed")),
        right(tx.t("col.lag")),
    ])
    .style(th.title());
    let capacity = usize::from(area.height.saturating_sub(3)).max(1);
    let rows: Vec<TableRow> = lags
        .iter()
        .take(capacity)
        .map(|(group, total)| {
            let here = current.and_then(|p| p.groups.iter().find(|(g, _, _)| g == group));
            let (committed, lag) = here.map_or_else(
                || ("—".to_owned(), "—".to_owned()),
                |(_, committed, lag)| (i18n::group(m.lang, *committed), i18n::group(m.lang, *lag)),
            );
            let row = TableRow::new(vec![
                Cell::from(format!("  {group}")),
                right(i18n::group(m.lang, *total)),
                right(committed),
                right(lag),
            ]);
            if *total > 0 {
                row
            } else {
                row.style(th.dim())
            }
        })
        .collect();
    let widths = [
        Constraint::Fill(1),
        Constraint::Length(14),
        Constraint::Length(14),
        Constraint::Length(12),
    ];
    f.render_widget(Table::new(rows, widths).header(header).block(block), area);
}
