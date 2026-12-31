//! The drawing of the Gateways tab: one table, a row per node and protocol, and the seal of the nodes whose
//! gateway could not be read.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Block, Cell, Chart, Dataset, GraphType, Paragraph, Row as TableRow, Table, Wrap,
};
use ratatui::Frame;

use crate::tui::api::{GatewayInfo, Missing, Severity};
use crate::tui::history::Point;
use crate::tui::i18n;
use crate::tui::model::{GatewayCharts, Model};
use crate::tui::screens::cluster::view::{error_text, fmt_unit};
use crate::tui::screens::gateways::{
    self, line_points, protocols_of, window_ms, GatewayChartDef, Row, GATEWAY_CHARTS,
};
use crate::tui::view::widgets::{partial_seal, short};

pub fn draw(f: &mut Frame, area: Rect, m: &Model) {
    if m.gateways.charts.is_some() {
        draw_charts(f, area, m);
        return;
    }
    let tx = m.tx();
    let th = m.theme;
    if m.cluster.nodes.data.is_none() {
        let (text, style) = match &m.cluster.nodes.error {
            Some(fail) => (error_text(m, fail), th.critical()),
            None => (tx.t("state.loading"), th.dim()),
        };
        draw_message(f, area, text, style);
        return;
    }
    let rows = gateways::rows(m);
    if rows.is_empty() {
        draw_message(f, area, tx.t("gateways.empty"), th.dim());
        return;
    }
    let rows = gateways::visible(m);
    let missing = missing_nodes(m);
    let [table_area, note_area] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(u16::from(!missing.is_empty())),
    ])
    .areas(area);
    draw_table(f, table_area, m, &rows);
    if !missing.is_empty() {
        f.render_widget(
            Paragraph::new(partial_seal(m, th, &missing)).wrap(Wrap { trim: false }),
            note_area,
        );
    }
}

fn draw_message(f: &mut Frame, area: Rect, text: String, style: Style) {
    f.render_widget(
        Paragraph::new(text).style(style).wrap(Wrap { trim: false }),
        area,
    );
}

/// The nodes whose gateways could not be read, for the seal under the table.
pub fn missing_nodes(m: &Model) -> Vec<Missing> {
    let Some(nodes) = m.cluster.nodes.data.as_ref() else {
        return Vec::new();
    };
    nodes
        .items
        .iter()
        .filter(|node| node.reachable)
        .filter_map(|node| {
            let feed = m.gateways.status(&node.node_id)?;
            let fail = feed.error.as_ref()?;
            let reason = if feed.is_stale() {
                m.tx().t("state.stale")
            } else {
                fail.code.clone()
            };
            Some(Missing {
                node_id: node.node_id.clone(),
                reason,
            })
        })
        .collect()
}

fn draw_table(f: &mut Frame, area: Rect, m: &Model, rows: &[Row]) {
    let tx = m.tx();
    let th = m.theme;
    let lang = m.lang;
    let header = TableRow::new([
        tx.t("col.node"),
        tx.t("col.protocol"),
        tx.t("col.state"),
        tx.t("col.port"),
        tx.t("col.connections"),
        tx.t("col.requests"),
        tx.t("col.errors"),
    ])
    .style(th.title());
    let widths = [
        Constraint::Length(14),
        Constraint::Length(9),
        Constraint::Length(9),
        Constraint::Length(6),
        Constraint::Length(8),
        Constraint::Length(9),
        Constraint::Fill(1),
    ];
    let body: Vec<TableRow> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| table_row(m, row, i == m.gateways.selected, lang))
        .collect();
    let title = format!(" {} ", tx.tn("gateways.nodes", rows.len() as u64));
    f.render_widget(
        Table::new(body, widths)
            .header(header)
            .block(Block::bordered().title(title)),
        area,
    );
}

fn table_row(m: &Model, row: &Row, selected: bool, lang: i18n::Lang) -> TableRow<'static> {
    let th = m.theme;
    let marker = if selected { th.selector() } else { "  " };
    let id = if row.first {
        let me = m.cluster.nodes.data.as_ref().is_some_and(|nodes| {
            nodes
                .items
                .iter()
                .any(|n| n.node_id == row.node && n.is_self)
        });
        format!("{}{}", short(&row.node), if me { " *" } else { "" })
    } else {
        String::new()
    };
    let node = format!("{marker}{id}");
    let cells = match &row.gateway {
        Some(g) => vec![
            Cell::from(node),
            Cell::from(g.protocol.to_uppercase()),
            Cell::from(state_word(m, g)).style(state_style(m, g)),
            Cell::from(port_text(g)),
            Cell::from(i18n::group(lang, g.connections.max(0) as u64)),
            Cell::from(i18n::group(lang, g.requests)),
            Cell::from(i18n::group(lang, g.errors)).style(errors_style(m, g)),
        ],
        None => {
            let (text, style) = node_state(m, row);
            vec![
                Cell::from(node),
                Cell::from("—"),
                Cell::from(text).style(style),
                Cell::from("—"),
                Cell::from("—"),
                Cell::from("—"),
                Cell::from("—"),
            ]
        }
    };
    let line = TableRow::new(cells);
    if selected {
        line.style(th.selected())
    } else if row.gateway.is_none() {
        line.style(th.dim())
    } else {
        line
    }
}

/// `on` or `off`: a gateway that is off is a decision of the configuration, not a failed read (PRB-164).
fn state_word(m: &Model, g: &GatewayInfo) -> String {
    let tx = m.tx();
    if g.enabled {
        tx.t("gateways.on")
    } else {
        tx.t("gateways.off")
    }
}

fn state_style(m: &Model, g: &GatewayInfo) -> Style {
    if g.enabled {
        m.theme.ok()
    } else {
        m.theme.dim()
    }
}

fn errors_style(m: &Model, g: &GatewayInfo) -> Style {
    if g.errors > 0 {
        m.theme.critical()
    } else {
        Style::default()
    }
}

fn port_text(g: &GatewayInfo) -> String {
    match g.port {
        Some(port) => port.to_string(),
        None => "—".to_owned(),
    }
}

/// Why a node has no protocol rows yet: it did not answer, or the read has not come back.
fn node_state(m: &Model, row: &Row) -> (String, Style) {
    let tx = m.tx();
    let th = m.theme;
    if !row.reachable {
        return (tx.t("state.unreachable"), th.critical());
    }
    match m.gateways.status(&row.node) {
        Some(feed) if feed.error.is_some() => {
            if feed.is_stale() {
                (tx.t("state.stale"), th.warning())
            } else {
                (tx.t("state.unreachable"), th.critical())
            }
        }
        _ => (tx.t("state.loading"), th.dim()),
    }
}

/// The lines of the popup of one protocol on one node, opened with `Enter` (what the table has no room for).
pub fn detail_lines(m: &Model, node: &str, g: &GatewayInfo) -> Vec<Line<'static>> {
    let tx = m.tx();
    let th = m.theme;
    let lang = m.lang;
    let pair = |label: String, value: String| {
        Line::from(vec![
            Span::styled(format!("{label}: "), th.dim()),
            Span::raw(value),
        ])
    };
    vec![
        pair(tx.t("col.node"), node.to_owned()),
        pair(tx.t("col.state"), state_word(m, g)),
        pair(tx.t("col.port"), port_text(g)),
        Line::default(),
        pair(
            tx.t("col.connections"),
            i18n::group(lang, g.connections.max(0) as u64),
        ),
        pair(
            tx.t("gateway.accepted"),
            i18n::group(lang, g.connections_total),
        ),
        pair(
            tx.t("gateway.closed"),
            i18n::group(lang, g.connections_closed),
        ),
        pair(
            tx.t("gateway.refused"),
            i18n::group(lang, g.connections_refused),
        ),
        Line::default(),
        pair(tx.t("col.requests"), i18n::group(lang, g.requests)),
        pair(tx.t("col.errors"), i18n::group(lang, g.errors)),
    ]
}

// ---------- the charts of the flow ----------

/// The charts of the gateways of one node (`g`): the list of the three indicators on the left, with the one under
/// the cursor drawn beside it (a line per protocol), and `Enter` to give it the whole screen.
fn draw_charts(f: &mut Frame, area: Rect, m: &Model) {
    let Some(charts) = &m.gateways.charts else {
        return;
    };
    let th = m.theme;
    let [head, main, note] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(7),
        Constraint::Length(2),
    ])
    .areas(area);
    f.render_widget(Paragraph::new(head_line(m, charts)), head);
    let chart = charts.monitor.chart.min(GATEWAY_CHARTS.len() - 1);
    if charts.monitor.full {
        draw_chart(f, main, m, charts, &GATEWAY_CHARTS[chart]);
    } else {
        let width = if main.width >= 100 { 40 } else { 28 };
        let [list_area, chart_area] =
            Layout::horizontal([Constraint::Length(width), Constraint::Min(20)]).areas(main);
        draw_chart_list(f, list_area, m, charts, chart);
        draw_chart(f, chart_area, m, charts, &GATEWAY_CHARTS[chart]);
    }
    f.render_widget(
        Paragraph::new(note_text(m, charts))
            .style(th.dim())
            .wrap(Wrap { trim: false }),
        note,
    );
}

/// The line above the charts: the node being charted and, when its read is not good, its state.
fn head_line(m: &Model, charts: &GatewayCharts) -> Line<'static> {
    let tx = m.tx();
    let th = m.theme;
    let mut spans = vec![Span::styled(
        tx.tw("gateway-screen-charts", &[("name", &short(&charts.node))]),
        th.title(),
    )];
    if let Some(feed) = m.gateways.status(&charts.node) {
        if let Some(fail) = &feed.error {
            // The charts keep the last numbers, so a failure after an answer is old data, not a blank screen.
            let text = if feed.data.is_some() {
                tx.t("state.stale")
            } else {
                error_text(m, fail)
            };
            spans.push(Span::styled(
                format!("  {} {text}", th.icon(Severity::Warning)),
                th.warning(),
            ));
        }
    }
    Line::from(spans)
}

/// What the charts honestly show (TUI-MON-05) and their state.
fn note_text(m: &Model, charts: &GatewayCharts) -> String {
    let tx = m.tx();
    let at = charts.monitor.frozen.unwrap_or(m.now);
    let window = window_ms(m, charts);
    let collected = m
        .gateways
        .series
        .iter()
        .filter(|((node, _, _), _)| node == &charts.node)
        .map(|(_, ring)| ring.collected_ms(at))
        .max()
        .unwrap_or(0);
    let mut text = if collected < window {
        tx.tw(
            "chart.collected",
            &[("time", &i18n::duration(collected / 1000))],
        )
    } else {
        tx.t("chart.history-note")
    };
    if charts.monitor.frozen.is_some() {
        text.push_str(&format!(" · {}", tx.t("chart.paused")));
    }
    text.push_str(&format!(
        " · {}",
        tx.t(if charts.monitor.fixed_scale {
            "chart.scale-fixed"
        } else {
            "chart.scale-auto"
        })
    ));
    let partial = protocols_of(m, &charts.node).iter().any(|protocol| {
        GATEWAY_CHARTS.iter().any(|def| {
            line_points(m, charts, protocol, def.line)
                .iter()
                .any(|p| p.partial)
        })
    });
    if partial {
        text.push_str(&format!(" · {}", tx.t("chart.partial-samples")));
    }
    text
}

/// The figure of an indicator for the node: the sum of the last value of every protocol.
fn figure(m: &Model, charts: &GatewayCharts, def: &GatewayChartDef) -> Option<f64> {
    let last: Vec<f64> = protocols_of(m, &charts.node)
        .iter()
        .filter_map(|protocol| {
            line_points(m, charts, protocol, def.line)
                .last()
                .map(|p| p.value)
        })
        .collect();
    if last.is_empty() {
        return None;
    }
    Some(last.iter().sum())
}

/// The list of the indicators: the name and the current figure of each, the one under the cursor marked.
fn draw_chart_list(f: &mut Frame, area: Rect, m: &Model, charts: &GatewayCharts, selected: usize) {
    let tx = m.tx();
    let th = m.theme;
    let inner_width = usize::from(area.width.saturating_sub(2));
    let lines: Vec<Line> = GATEWAY_CHARTS
        .iter()
        .enumerate()
        .map(|(i, def)| {
            let marker = if i == selected { th.selector() } else { "  " };
            let value = figure(m, charts, def)
                .map_or_else(|| "—".to_owned(), |v| fmt_unit(m.lang, def.unit, v));
            let room = inner_width.saturating_sub(value.chars().count() + 1);
            let name: String = format!("{marker}{}", tx.t(def.title))
                .chars()
                .take(room)
                .collect();
            let pad = inner_width
                .saturating_sub(name.chars().count() + value.chars().count())
                .max(1);
            let style = if i == selected {
                th.selected()
            } else {
                Style::default()
            };
            Line::from(vec![
                Span::styled(format!("{name}{}", " ".repeat(pad)), style),
                Span::styled(value, if i == selected { style } else { th.dim() }),
            ])
        })
        .collect();
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(format!(" {} ", tx.t("chart.list")))
                .border_style(th.accent()),
        ),
        area,
    );
}

/// One chart: the indicator's line, one per protocol, with the marker and the current value of each in the title.
fn draw_chart(f: &mut Frame, area: Rect, m: &Model, charts: &GatewayCharts, def: &GatewayChartDef) {
    let tx = m.tx();
    let th = m.theme;
    let lang = m.lang;
    let lines: Vec<(String, Vec<Point>)> = protocols_of(m, &charts.node)
        .into_iter()
        .map(|protocol| {
            let points = line_points(m, charts, &protocol, def.line);
            (protocol.to_uppercase(), points)
        })
        .collect();
    // The title carries the legend: a marker and a color for each protocol, and what it is now (TUI-MON-02).
    let mut title = vec![Span::raw(format!(" {} ", tx.t(def.title)))];
    for (i, (label, points)) in lines.iter().enumerate() {
        let now = points
            .last()
            .map_or_else(|| "—".to_owned(), |p| fmt_unit(lang, def.unit, p.value));
        title.push(Span::styled(
            format!(" {} {label} {now} ", th.marker(i)),
            th.series(i),
        ));
    }
    let block = Block::bordered().title(Line::from(title));
    let values: Vec<f64> = lines
        .iter()
        .flat_map(|(_, points)| points.iter().map(|p| p.value))
        .collect();
    if values.is_empty() {
        f.render_widget(block, area);
        let inner = area.inner(ratatui::layout::Margin::new(2, 1));
        f.render_widget(Paragraph::new(tx.t("chart.no-data")).style(th.dim()), inner);
        return;
    }
    let at = charts.monitor.frozen.unwrap_or(m.now);
    let window_s = window_ms(m, charts) as f64 / 1000.0;
    let xy: Vec<Vec<(f64, f64)>> = lines
        .iter()
        .map(|(_, points)| {
            points
                .iter()
                .map(|p| ((p.at as f64 - at as f64) / 1000.0, p.value))
                .collect()
        })
        .collect();
    let (low, high) = bounds(charts.monitor.fixed_scale, &values);
    let mid = (low + high) / 2.0;
    let datasets: Vec<Dataset> = xy
        .iter()
        .enumerate()
        .filter(|(_, points)| !points.is_empty())
        .map(|(i, points)| {
            Dataset::default()
                .marker(if th.ascii {
                    Marker::Dot
                } else {
                    Marker::Braille
                })
                .graph_type(GraphType::Line)
                .style(th.series(i))
                .data(points)
        })
        .collect();
    let chart = Chart::new(datasets)
        .legend_position(None)
        .block(block)
        .x_axis(
            Axis::default()
                .bounds([-window_s, 0.0])
                .labels(vec![
                    format!("-{}", i18n::duration(window_s as u64)),
                    tx.t("chart.now"),
                ])
                .style(th.dim()),
        )
        .y_axis(
            Axis::default()
                .bounds([low, high])
                .labels(vec![
                    fmt_unit(lang, def.unit, low),
                    fmt_unit(lang, def.unit, mid),
                    fmt_unit(lang, def.unit, high),
                ])
                .style(th.dim()),
        );
    f.render_widget(chart, area);
}

/// The vertical bounds: the window's own range with some air, or from zero to the largest value of the window.
fn bounds(fixed: bool, values: &[f64]) -> (f64, f64) {
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if fixed {
        return (
            0.0,
            if high.is_finite() && high > 0.0 {
                high
            } else {
                1.0
            },
        );
    }
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let pad = if (high - low).abs() < f64::EPSILON {
        high.abs().max(1.0) * 0.1
    } else {
        (high - low) * 0.1
    };
    ((low - pad).max(0.0), high + pad)
}

#[cfg(test)]
mod tests;
