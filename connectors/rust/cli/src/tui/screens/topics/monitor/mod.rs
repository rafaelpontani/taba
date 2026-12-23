//! The charts of one queue (doc 34, TUI-MON-*, TUI-MSG-11): `Enter` on a topic opens three charts stacked on a
//! common time axis. Each reading of `GET /stats/topics/{name}` becomes one point per line; the history is only
//! what was sampled since the charts were opened.
//!
//! 1. the messages that are visible and those that are invisible (delivered and waiting for their ack);
//! 2. the flow: published, delivered and acknowledged (deleted) per second;
//! 3. the age of the oldest message of the queue and of its largest groups.
//!
//! A stream has no queue: its partitions (`GET /topics/{name}/partitions`, read on the same schedule) are drawn by
//! [`partitions`], and each reading also feeds its own three charts ([`STREAM_CHARTS`]):
//!
//! 1. the lag of the consumer groups, summed over the partitions (the largest, and the largest groups);
//! 2. the flow: records appended (in) and processed by each group followed (out) per second, from two readings in a row;
//! 3. the end offset of each partition, to see uneven partitions.

use std::collections::HashMap;

use taba_client::stream::PartitionInfo;

use crate::tui::api::{TopicKind, TopicSample};
use crate::tui::effect::Effect;
use crate::tui::history::{Point, Ring};
use crate::tui::i18n;
use crate::tui::keymap::Action;
use crate::tui::model::{
    Input, InputPurpose, Modal, Model, StreamOffsets, TopicMonitor, TopicTab, WINDOWS_MIN,
};
use crate::tui::screens::cluster::{allowed_windows, moved, Unit};

use super::{messages, refuse, selected};

pub mod partitions;
pub mod view;

/// The most groups drawn in the chart of ages (of a queue) or of lag (of a stream).
pub const MAX_GROUPS: usize = 3;

/// The most partitions drawn in the chart of the ends of a stream; the others are still sampled.
pub const MAX_PARTITION_LINES: usize = 8;

/// The lines a chart draws besides its fixed ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    None,
    /// One per group being followed (`g:<group>`).
    Groups,
    /// One per group being followed, with what it processed per second (`r:<group>`).
    GroupRates,
    /// One per partition of the last reading (`p:<partition>`), at most [`MAX_PARTITION_LINES`].
    Partitions,
}

/// What a chart draws: a title and its lines (a key into `TopicMonitor::series` and the catalog key of the legend).
pub struct ChartDef {
    pub key: &'static str,
    pub title: &'static str,
    pub unit: Unit,
    pub lines: &'static [(&'static str, &'static str)],
    pub extra: Extra,
}

pub const CHARTS: &[ChartDef] = &[
    ChartDef {
        key: "messages",
        title: "topic-chart.messages",
        unit: Unit::Count,
        lines: &[
            ("visible", "topic-chart.visible"),
            ("invisible", "topic-chart.invisible"),
        ],
        extra: Extra::None,
    },
    ChartDef {
        key: "flow",
        title: "topic-chart.flow",
        unit: Unit::PerSecond,
        lines: &[
            ("published", "topic-chart.published"),
            ("consumed", "topic-chart.consumed"),
            ("acked", "topic-chart.acked"),
        ],
        extra: Extra::None,
    },
    ChartDef {
        key: "age",
        title: "topic-chart.age",
        unit: Unit::Seconds,
        lines: &[("oldest", "topic-chart.oldest")],
        extra: Extra::Groups,
    },
];

/// The charts of a stream, fed by the readings of its partitions.
pub const STREAM_CHARTS: &[ChartDef] = &[
    ChartDef {
        key: "lag",
        title: "topic-chart.lag",
        unit: Unit::Count,
        lines: &[("lag", "topic-chart.lag-largest")],
        extra: Extra::Groups,
    },
    ChartDef {
        key: "flow",
        title: "topic-chart.flow",
        unit: Unit::PerSecond,
        lines: &[("appended", "topic-chart.published")],
        extra: Extra::GroupRates,
    },
    ChartDef {
        key: "ends",
        title: "topic-chart.ends",
        unit: Unit::Count,
        lines: &[],
        extra: Extra::Partitions,
    },
];

/// The charts of a topic of this kind: a stream has its own; the others (only a queue opens them) the queue's.
pub fn charts_of(kind: TopicKind) -> &'static [ChartDef] {
    match kind {
        TopicKind::Stream => STREAM_CHARTS,
        TopicKind::Queue | TopicKind::Distributor => CHARTS,
    }
}

/// A line of a chart: its series key and its legend text.
pub struct LineDef {
    pub key: String,
    pub label: String,
}

/// The lines of a chart now: the fixed ones, then one per group being followed.
pub fn lines_of(m: &Model, mon: &TopicMonitor, def: &ChartDef) -> Vec<LineDef> {
    let tx = m.tx();
    let mut lines: Vec<LineDef> = def
        .lines
        .iter()
        .map(|(key, label)| LineDef {
            key: (*key).to_owned(),
            label: tx.t(label),
        })
        .collect();
    match def.extra {
        Extra::None => {}
        Extra::Groups => {
            for group in &mon.groups {
                lines.push(LineDef {
                    key: format!("g:{group}"),
                    label: tx.tw("topic-chart.group", &[("group", &group)]),
                });
            }
        }
        Extra::GroupRates => {
            for group in &mon.groups {
                lines.push(LineDef {
                    key: format!("r:{group}"),
                    label: tx.tw("topic-chart.group-rate", &[("group", &group)]),
                });
            }
        }
        Extra::Partitions => {
            for p in mon.partitions.iter().flatten().take(MAX_PARTITION_LINES) {
                lines.push(LineDef {
                    key: format!("p:{}", p.partition),
                    label: tx.tw("topic-chart.partition", &[("partition", &p.partition)]),
                });
            }
        }
    }
    lines
}

/// Why a topic of this kind has no charts, or none when it has them: a distributor keeps nothing. A stream has its
/// own charts, from its partitions.
pub fn no_charts(kind: TopicKind) -> Option<&'static str> {
    match kind {
        TopicKind::Queue | TopicKind::Stream => None,
        TopicKind::Distributor => Some("gate.topic-no-charts"),
    }
}

/// Why a topic of this kind has no partitions to show, or none when it has them: only a stream is partitioned.
pub fn no_partitions(kind: TopicKind) -> Option<&'static str> {
    match kind {
        TopicKind::Stream => None,
        TopicKind::Queue | TopicKind::Distributor => Some("gate.topic-no-partitions"),
    }
}

/// `g` (the charts), `x` (the messages) or `t` (the partitions of a stream) on the list: opens the selected topic.
/// A distributor has no queue, so it has no charts: only its messages can be opened, to publish.
pub fn open(m: &mut Model, tab: TopicTab) -> Vec<Effect> {
    let Some(topic) = selected(m) else {
        return refuse(m, "gate.no-topic");
    };
    let kind = topic.kind_of();
    let refused = match tab {
        TopicTab::Charts => no_charts(kind),
        TopicTab::Partitions => no_partitions(kind),
        TopicTab::Messages => None,
    };
    if let Some(reason) = refused {
        return refuse(m, reason);
    }
    let mut mon = TopicMonitor::new(topic.name, tab, kind, topic.dead_letter);
    // What the strip under the list already sampled is not thrown away.
    if let Some(seen) = m
        .topics
        .previews
        .iter()
        .find(|p| p.name == mon.name && p.kind == mon.kind)
    {
        mon.series = seen.series.clone();
        mon.groups = seen.groups.clone();
        mon.last_offsets = seen.last_offsets.clone();
        // The messages of a stream begin with a reading of their own, to start at the newest record.
        if tab != TopicTab::Messages {
            mon.partitions = seen.partitions.clone();
        }
    }
    m.topics.monitor = Some(mon);
    // The messages of a stream open on its first partition, read from its first record: reading moves nothing.
    if tab == TopicTab::Messages && kind == TopicKind::Stream {
        return messages::browse(m);
    }
    Vec::new()
}

/// The window in milliseconds, never above what the history retains (TUI-MON-03).
pub fn window_ms(m: &Model, mon: &TopicMonitor) -> u64 {
    let index = mon
        .monitor
        .window
        .min(allowed_windows(m.history.retention_ms()) - 1);
    WINDOWS_MIN[index] * 60_000
}

/// The points of a line: the window, up to the instant the chart was frozen at.
pub fn line_points(m: &Model, mon: &TopicMonitor, key: &str) -> Vec<Point> {
    let at = mon.monitor.frozen.unwrap_or(m.now);
    mon.series
        .get(key)
        .map(|ring| ring.window(at, window_ms(m, mon)))
        .unwrap_or_default()
}

fn put(series: &mut HashMap<String, Ring>, cap: usize, key: &str, point: Point) {
    series
        .entry(key.to_owned())
        .or_insert_with(|| Ring::new(cap))
        .push(point);
}

/// Keeps a reading: one point per line. A queue with no messages has an oldest age of zero; a group that is not
/// in the reading leaves a gap.
pub fn record(mon: &mut TopicMonitor, cap: usize, now: u64, sample: &TopicSample) {
    for (group, _) in &sample.groups {
        if mon.groups.len() < MAX_GROUPS && !mon.groups.contains(group) {
            mon.groups.push(group.clone());
        }
    }
    let at = |value: f64| Point {
        at: now,
        value,
        partial: sample.partial,
    };
    let series = &mut mon.series;
    put(series, cap, "visible", at(sample.visible as f64));
    put(series, cap, "invisible", at(sample.invisible as f64));
    put(series, cap, "published", at(sample.publish_rate));
    put(series, cap, "consumed", at(sample.consume_rate));
    put(series, cap, "acked", at(sample.ack_rate));
    put(series, cap, "oldest", at(sample.oldest_age.unwrap_or(0.0)));
    for (group, age) in &sample.groups {
        if mon.groups.contains(group) {
            put(&mut mon.series, cap, &format!("g:{group}"), at(*age));
        }
    }
}

/// The keys of an open topic dialog: `Esc` closes it, the rest are those of the view being shown.
pub fn on_action(m: &mut Model, action: Action) -> Vec<Effect> {
    let Some(shown) = m.topics.monitor.as_ref().map(|mon| mon.tab) else {
        return Vec::new();
    };
    if action == Action::Esc && shown == TopicTab::Messages && messages::filtering(m) {
        // A filter of a stream: Esc clears it first, and closes the dialog only after (D346).
        return messages::clear_filter(m);
    }
    if action == Action::Esc {
        // On the full screen Esc goes back to the list of charts first.
        match &mut m.topics.monitor {
            Some(mon) if shown == TopicTab::Charts && mon.monitor.full => mon.monitor.full = false,
            _ => m.topics.monitor = None,
        }
        return Vec::new();
    }
    match shown {
        TopicTab::Messages => messages::on_action(m, action),
        TopicTab::Partitions => partitions_action(m, action),
        TopicTab::Charts => charts_action(m, action),
    }
}

/// The keys of the partitions of a stream: the arrows choose the partition whose groups are shown.
fn partitions_action(m: &mut Model, action: Action) -> Vec<Effect> {
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let count = mon.partitions.as_ref().map_or(0, Vec::len);
    match action {
        Action::Up => mon.partition = moved(mon.partition, -1, count),
        Action::Down => mon.partition = moved(mon.partition, 1, count),
        Action::First => mon.partition = 0,
        Action::Last => mon.partition = count.saturating_sub(1),
        // Enter reads the records of the partition under the cursor (the view shares the keys of the charts, where
        // Enter is the full screen).
        Action::Enter | Action::ChartFull if count > 0 => {
            mon.tab = TopicTab::Messages;
            return messages::browse(m);
        }
        _ => {}
    }
    Vec::new()
}

/// A reading of the partitions of a stream: kept whole, and the cursor stays inside it.
pub fn record_partitions(mon: &mut TopicMonitor, partitions: Vec<PartitionInfo>) {
    mon.partition = mon.partition.min(partitions.len().saturating_sub(1));
    mon.partitions = Some(partitions);
}

/// Keeps a reading of the partitions of a stream as points of its charts: the largest lag and that of the groups
/// followed (the largest when they first showed up, at most three), the end of each partition that answered and,
/// from the second reading on, the records appended and those each group processed per second, in the partitions
/// that answered both times. A reading where a partition did not answer is partial: its lag and flow are lower
/// bounds.
pub fn record_stream(mon: &mut TopicMonitor, cap: usize, now: u64, partitions: &[PartitionInfo]) {
    let lags = group_lags(partitions);
    for (group, _) in &lags {
        if mon.groups.len() < MAX_GROUPS && !mon.groups.contains(group) {
            mon.groups.push(group.clone());
        }
    }
    let partial = partitions.iter().any(is_unanswered);
    let at = |value: f64| Point {
        at: now,
        value,
        partial,
    };
    let series = &mut mon.series;
    let largest = lags.first().map_or(0, |(_, lag)| *lag);
    put(series, cap, "lag", at(largest as f64));
    for (group, lag) in &lags {
        if mon.groups.contains(group) {
            put(series, cap, &format!("g:{group}"), at(*lag as f64));
        }
    }
    let ends: HashMap<u32, u64> = partitions
        .iter()
        .filter_map(|p| p.end_offset.map(|end| (p.partition, end)))
        .collect();
    for (partition, end) in &ends {
        put(series, cap, &format!("p:{partition}"), at(*end as f64));
    }
    let committed: HashMap<(String, u32), u64> = partitions
        .iter()
        .flat_map(|p| {
            p.groups
                .iter()
                .map(|(group, offset, _)| ((group.clone(), p.partition), *offset))
        })
        .collect();
    if let Some(last) = &mon.last_offsets {
        let elapsed = now.saturating_sub(last.at);
        if elapsed > 0 {
            let rate = |records: u64| at(records as f64 * 1000.0 / elapsed as f64);
            let appended = ends
                .iter()
                .filter_map(|(p, end)| last.ends.get(p).map(|prev| end.saturating_sub(*prev)))
                .sum();
            put(series, cap, "appended", rate(appended));
            for group in &mon.groups {
                // An offset that went back (the group was moved) counts zero, as an end does.
                let moves: Vec<u64> = committed
                    .iter()
                    .filter(|((g, _), _)| g == group)
                    .filter_map(|(key, offset)| {
                        last.committed
                            .get(key)
                            .map(|prev| offset.saturating_sub(*prev))
                    })
                    .collect();
                if !moves.is_empty() {
                    put(series, cap, &format!("r:{group}"), rate(moves.iter().sum()));
                }
            }
        }
    }
    mon.last_offsets = Some(StreamOffsets {
        at: now,
        ends,
        committed,
    });
}

/// The groups of a stream with their lag summed over the partitions, largest first (then by name). The total is a
/// lower bound when a partition did not answer (`partial`).
pub fn group_lags(partitions: &[PartitionInfo]) -> Vec<(String, u64)> {
    let mut totals: std::collections::BTreeMap<&str, u64> = std::collections::BTreeMap::new();
    for p in partitions {
        for (group, _, lag) in &p.groups {
            *totals.entry(group.as_str()).or_default() += lag;
        }
    }
    let mut out: Vec<(String, u64)> = totals
        .into_iter()
        .map(|(g, lag)| (g.to_owned(), lag))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// A partition whose primary did not answer comes without offsets (PRB-161): the reading is then incomplete.
pub fn is_unanswered(p: &PartitionInfo) -> bool {
    p.end_offset.is_none()
}

/// The keys of the charts of a queue or a stream.
fn charts_action(m: &mut Model, action: Action) -> Vec<Effect> {
    let now = m.now;
    let allowed = allowed_windows(m.history.retention_ms());
    let Some(mon) = &mut m.topics.monitor else {
        return Vec::new();
    };
    let count = charts_of(mon.kind).len();
    match action {
        Action::Up => mon.monitor.chart = moved(mon.monitor.chart, -1, count),
        Action::Down => mon.monitor.chart = moved(mon.monitor.chart, 1, count),
        Action::First => mon.monitor.chart = 0,
        Action::Last => mon.monitor.chart = count - 1,
        Action::ChartFull => mon.monitor.full = !mon.monitor.full,
        Action::WindowWider => mon.monitor.window = (mon.monitor.window + 1).min(allowed - 1),
        Action::WindowNarrower => mon.monitor.window = mon.monitor.window.saturating_sub(1),
        Action::PauseChart => {
            mon.monitor.frozen = match mon.monitor.frozen {
                Some(_) => None,
                None => Some(now),
            }
        }
        Action::Scale => mon.monitor.fixed_scale = !mon.monitor.fixed_scale,
        // One file with every line of the three charts, so the chart is not asked for.
        Action::Export => {
            let value = format!("taba-{}-charts.csv", crate::tui::model::file_tag(&mon.name));
            m.modal = Some(Modal::Input(Input {
                purpose: InputPurpose::ExportTopicCsv,
                value,
            }));
        }
        _ => {}
    }
    Vec::new()
}

/// The visible lines of the three charts as CSV (TUI-MON-07): the time in UTC and one column per line.
pub fn export_csv(m: &Model) -> String {
    let Some(mon) = &m.topics.monitor else {
        return String::new();
    };
    let lines: Vec<(LineDef, Vec<Point>)> = charts_of(mon.kind)
        .iter()
        .flat_map(|def| lines_of(m, mon, def))
        .map(|line| {
            let points = line_points(m, mon, &line.key);
            (line, points)
        })
        .collect();
    let mut out = String::from("time");
    for (line, _) in &lines {
        out.push(',');
        out.push_str(&line.label.replace(',', " "));
    }
    out.push('\n');
    // Every reading is taken at one instant for all the lines, so the instants of any line are the rows.
    let mut instants: Vec<u64> = lines
        .iter()
        .flat_map(|(_, points)| points.iter().map(|p| p.at))
        .collect();
    instants.sort_unstable();
    instants.dedup();
    let offset = m.wall_ms - i64::try_from(m.now).unwrap_or(0);
    for at in instants {
        let c = i18n::civil_from_ms(offset + i64::try_from(at).unwrap_or(0));
        out.push_str(&format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            c.year, c.month, c.day, c.hour, c.minute, c.second
        ));
        for (_, points) in &lines {
            out.push(',');
            if let Some(p) = points.iter().find(|p| p.at == at) {
                out.push_str(&p.value.to_string());
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
