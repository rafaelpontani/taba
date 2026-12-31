//! The Gateways tab (doc 34, section 6.8): the gateway of every node, one row per protocol — on or off, the port,
//! the connections, the requests and the errors. `Enter` opens the numbers of one protocol and `g` its charts of
//! the flow. This file is the state and the keys; `view.rs` draws it.

use crate::tui::api::{GatewayInfo, Severity};
use crate::tui::effect::Effect;
use crate::tui::history::Point;
use crate::tui::i18n;
use crate::tui::keymap::Action;
use crate::tui::model::{
    file_tag, GatewayCharts, Input, InputPurpose, Modal, Model, Monitor, Tab, WINDOWS_MIN,
};
use crate::tui::screens::cluster::{allowed_windows, moved, Unit};

pub mod view;

/// A chart of the gateways: the connections, the flow or the errors, one line per protocol.
pub struct GatewayChartDef {
    pub title: &'static str,
    /// The line drawn, which is also the key of the rings the tab keeps.
    pub line: &'static str,
    pub unit: Unit,
}

/// What the charts of the gateways draw (GW-05). The messages per second are not here: the node does not count
/// them yet (PRB-162), and a chart does not invent zeros.
pub const GATEWAY_CHARTS: &[GatewayChartDef] = &[
    GatewayChartDef {
        title: "gateway-chart.connections",
        line: "connections",
        unit: Unit::Count,
    },
    GatewayChartDef {
        title: "gateway-chart.flow",
        line: "requests",
        unit: Unit::PerSecond,
    },
    GatewayChartDef {
        title: "gateway-chart.errors",
        line: "errors",
        unit: Unit::PerSecond,
    },
];

/// The protocols of a node, in the order the server answers them: one line each in every chart.
pub fn protocols_of(m: &Model, node: &str) -> Vec<String> {
    m.gateways
        .status(node)
        .and_then(|feed| feed.data.as_ref())
        .map(|status| status.gateways.iter().map(|g| g.protocol.clone()).collect())
        .unwrap_or_default()
}

/// The window in milliseconds, never above what the history retains (TUI-MON-03).
pub fn window_ms(m: &Model, charts: &GatewayCharts) -> u64 {
    let index = charts
        .monitor
        .window
        .min(allowed_windows(m.history.retention_ms()) - 1);
    WINDOWS_MIN[index] * 60_000
}

/// The points of one line of a chart: the window, up to the instant the chart was frozen at.
pub fn line_points(m: &Model, charts: &GatewayCharts, protocol: &str, line: &str) -> Vec<Point> {
    let at = charts.monitor.frozen.unwrap_or(m.now);
    let key = (charts.node.clone(), protocol.to_owned(), line.to_owned());
    m.gateways
        .series
        .get(&key)
        .map(|ring| ring.window(at, window_ms(m, charts)))
        .unwrap_or_default()
}

/// One row of the table: a protocol of one node, or the node alone when its gateways could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The node the row belongs to.
    pub node: String,
    /// `true` on the first row of a node, the only one that names it.
    pub first: bool,
    /// Whether the node answered `GET /nodes`; a node that is out is not read.
    pub reachable: bool,
    /// The protocol, or `None` when the node has nothing to show (still loading, or it did not answer).
    pub gateway: Option<GatewayInfo>,
}

/// The rows of the table: the order of `GET /nodes`, and inside a node the order the server answers the
/// protocols in. A node with no reading yet is one row, so it does not vanish from the table.
pub fn rows(m: &Model) -> Vec<Row> {
    let Some(nodes) = m.cluster.nodes.data.as_ref() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for node in &nodes.items {
        let gateways = m
            .gateways
            .status(&node.node_id)
            .and_then(|feed| feed.data.as_ref())
            .map(|status| status.gateways.as_slice())
            .unwrap_or_default();
        if gateways.is_empty() {
            rows.push(Row {
                node: node.node_id.clone(),
                first: true,
                reachable: node.reachable,
                gateway: None,
            });
            continue;
        }
        for (i, gateway) in gateways.iter().enumerate() {
            rows.push(Row {
                node: node.node_id.clone(),
                first: i == 0,
                reachable: node.reachable,
                gateway: Some(gateway.clone()),
            });
        }
    }
    rows
}

/// The rows shown: those whose node or protocol has the filter in it. The first one left of each node names it.
pub fn visible(m: &Model) -> Vec<Row> {
    let mut rows = rows(m);
    rows.retain(|row| {
        let protocol = row.gateway.as_ref().map_or("", |g| g.protocol.as_str());
        m.filters.accepts(Tab::Gateways, &[&row.node, protocol])
    });
    for i in 0..rows.len() {
        rows[i].first = i == 0 || rows[i - 1].node != rows[i].node;
    }
    rows
}

/// The row under the cursor; `None` when the table is empty.
pub fn selected_row(m: &Model) -> Option<Row> {
    visible(m).get(m.gateways.selected).cloned()
}

/// The keys of the Gateways tab: the movement, `Enter` for the numbers of one protocol and `g` for its charts.
pub fn on_action(m: &mut Model, action: Action) -> Vec<Effect> {
    if m.gateways.charts.is_some() {
        return charts_action(m, action);
    }
    match action {
        Action::Up => step(m, -1),
        Action::Down => step(m, 1),
        Action::PageUp => step(m, -10),
        Action::PageDown => step(m, 10),
        Action::First => step(m, i32::MIN / 2),
        Action::Last => step(m, i32::MAX / 2),
        Action::Enter | Action::GatewayDetail => crate::tui::menu::open(m),
        Action::GatewayCharts => open_charts(m),
        _ => Vec::new(),
    }
}

fn step(m: &mut Model, delta: i32) -> Vec<Effect> {
    let count = visible(m).len();
    m.gateways.selected = super::cluster::moved(m.gateways.selected, delta, count);
    Vec::new()
}

/// `Enter` on a row: the full numbers of that protocol on that node, which the table has no room for. A gateway
/// is not managed from the client API, so there is no menu of actions to list.
pub fn open_detail(m: &mut Model) -> Vec<Effect> {
    let Some(row) = selected_row(m) else {
        return Vec::new();
    };
    let Some(gateway) = row.gateway else {
        return Vec::new();
    };
    m.modal = Some(Modal::Gateway {
        node: row.node,
        gateway,
    });
    Vec::new()
}

/// `g` on a row: the charts of the node that row belongs to — the connections, the flow and the errors of every
/// one of its protocols. A node that was never read has nothing to chart.
pub fn open_charts(m: &mut Model) -> Vec<Effect> {
    let Some(row) = selected_row(m) else {
        return Vec::new();
    };
    if row.gateway.is_none() {
        let text = m.tx().t("gate.gateway-no-charts");
        m.notify(Severity::Warning, text);
        return Vec::new();
    }
    m.gateways.charts = Some(GatewayCharts {
        node: row.node,
        monitor: Monitor::default(),
    });
    Vec::new()
}

/// The keys of the charts: `Esc` goes back to the table (the full screen first), the rest is the chart view of
/// the cluster, which the tab reuses whole.
fn charts_action(m: &mut Model, action: Action) -> Vec<Effect> {
    if action == Action::Esc {
        let full = m
            .gateways
            .charts
            .as_ref()
            .is_some_and(|charts| charts.monitor.full);
        match (&mut m.gateways.charts, full) {
            (Some(charts), true) => charts.monitor.full = false,
            _ => m.gateways.charts = None,
        }
        return Vec::new();
    }
    if action == Action::Export {
        return export(m);
    }
    let now = m.now;
    let allowed = allowed_windows(m.history.retention_ms());
    let total = GATEWAY_CHARTS.len();
    let Some(charts) = &mut m.gateways.charts else {
        return Vec::new();
    };
    match action {
        Action::Up => charts.monitor.chart = moved(charts.monitor.chart, -1, total),
        Action::Down => charts.monitor.chart = moved(charts.monitor.chart, 1, total),
        Action::First => charts.monitor.chart = 0,
        Action::Last => charts.monitor.chart = total - 1,
        Action::ChartFull => charts.monitor.full = !charts.monitor.full,
        Action::WindowWider => charts.monitor.window = (charts.monitor.window + 1).min(allowed - 1),
        Action::WindowNarrower => {
            charts.monitor.window = charts.monitor.window.saturating_sub(1);
        }
        Action::PauseChart => {
            charts.monitor.frozen = match charts.monitor.frozen {
                Some(_) => None,
                None => Some(now),
            }
        }
        Action::Scale => charts.monitor.fixed_scale = !charts.monitor.fixed_scale,
        _ => {}
    }
    Vec::new()
}

/// `e`: the visible lines of the chart on screen, written to a file.
fn export(m: &mut Model) -> Vec<Effect> {
    let Some(charts) = &m.gateways.charts else {
        return Vec::new();
    };
    let value = format!("taba-{}-gateways.csv", file_tag(&charts.node));
    let chart = charts.monitor.chart;
    m.modal = Some(Modal::Input(Input {
        purpose: InputPurpose::ExportGatewayCsv { chart },
        value,
    }));
    Vec::new()
}

/// The visible lines of the selected chart as CSV (TUI-MON-07): the time in UTC and one column per protocol.
pub fn export_csv(m: &Model, chart: usize) -> String {
    let Some(charts) = &m.gateways.charts else {
        return String::new();
    };
    let def = &GATEWAY_CHARTS[chart.min(GATEWAY_CHARTS.len() - 1)];
    let protocols = protocols_of(m, &charts.node);
    let mut out = String::from("time");
    for protocol in &protocols {
        out.push(',');
        out.push_str(protocol);
    }
    out.push('\n');
    let lines: Vec<Vec<Point>> = protocols
        .iter()
        .map(|protocol| line_points(m, charts, protocol, def.line))
        .collect();
    let offset = m.wall_ms - i64::try_from(m.now).unwrap_or(0);
    if let Some(first) = lines.first() {
        for point in first {
            let wall = offset + i64::try_from(point.at).unwrap_or(0);
            let c = i18n::civil_from_ms(wall);
            out.push_str(&format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                c.year, c.month, c.day, c.hour, c.minute, c.second
            ));
            for line in &lines {
                out.push(',');
                if let Some(p) = line.iter().find(|p| p.at == point.at) {
                    out.push_str(&p.value.to_string());
                }
            }
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests;
