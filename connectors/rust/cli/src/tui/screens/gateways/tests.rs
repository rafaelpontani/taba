use super::*;
use crate::tui::api::ApiCall;
use crate::tui::effect::Effect;
use crate::tui::i18n::Lang;
use crate::tui::model::{Fail, InputPurpose};
use crate::tui::testing::*;
use ratatui::crossterm::event::KeyCode;

/// UC: UC-CLI-050
#[test]
fn the_table_is_one_row_per_node_and_protocol() {
    let sim = Sim::on_gateways(Lang::EnUs);
    let rows = rows(&sim.m);
    assert_eq!(rows.len(), 8, "two nodes of four protocols");
    assert_eq!(rows[0].node, NODE_A);
    assert!(rows[0].first);
    assert_eq!(rows[0].gateway.as_ref().unwrap().protocol, "sqs");
    assert!(!rows[1].first, "the node is named once");
    assert_eq!(rows[3].gateway.as_ref().unwrap().protocol, "kafka");
    assert_eq!(rows[4].node, NODE_B);
    assert!(rows[4].first, "the next node names itself again");
    assert_eq!(rows[7].gateway.as_ref().unwrap().protocol, "kafka");
}

/// UC: UC-CLI-050
#[test]
fn the_selection_moves_over_the_rows_and_stops_at_the_ends() {
    let mut sim = Sim::on_gateways(Lang::EnUs);
    assert_eq!(selected_row(&sim.m).unwrap().node, NODE_A);
    sim.code(KeyCode::Down);
    assert_eq!(sim.m.gateways.selected, 1);
    sim.code(KeyCode::Up);
    sim.code(KeyCode::Up);
    assert_eq!(sim.m.gateways.selected, 0, "it stops at the first row");
    sim.code(KeyCode::End);
    assert_eq!(sim.m.gateways.selected, 7);
    sim.code(KeyCode::Down);
    assert_eq!(sim.m.gateways.selected, 7, "it stops at the last row");
    sim.code(KeyCode::Home);
    assert_eq!(sim.m.gateways.selected, 0);
}

/// UC: UC-CLI-051
#[test]
fn a_gateway_that_is_off_is_not_a_failed_read() {
    let sim = Sim::on_gateways(Lang::EnUs);
    let rows = rows(&sim.m);
    let sns = rows[1].gateway.as_ref().unwrap();
    assert!(!sns.enabled);
    assert_eq!(sns.port, None, "a gateway that is off has no port");
    assert_eq!(sns.requests, 0);
    // The read itself worked: the node is in the table and its feed has no error.
    let feed = sim.m.gateways.status(NODE_A).expect("the node was read");
    assert!(feed.error.is_none());
    assert!(!feed.is_stale());
}

/// UC: UC-CLI-052
#[test]
fn enter_opens_the_numbers_of_the_selected_protocol() {
    let mut sim = Sim::on_gateways(Lang::EnUs);
    sim.code(KeyCode::Enter);
    match &sim.m.modal {
        Some(Modal::Gateway { node, gateway }) => {
            assert_eq!(node, NODE_A);
            assert_eq!(gateway.protocol, "sqs");
            assert_eq!(gateway.port, Some(9324));
            assert_eq!(gateway.connections_total, 12);
            assert_eq!(gateway.connections_closed, 11);
            assert_eq!(gateway.connections_refused, 1);
            assert_eq!(gateway.requests, 340);
            assert_eq!(gateway.errors, 2);
        }
        other => panic!("the gateway popup did not open: {other:?}"),
    }
    sim.code(KeyCode::Esc);
    assert!(sim.m.modal.is_none(), "Esc closes it");
}

/// UC: UC-CLI-052
#[test]
fn a_row_with_nothing_to_show_opens_no_popup() {
    let mut sim = Sim::root_with_status(Lang::EnUs);
    sim.press('5');
    sim.read_gateways(&nodes_out_json());
    // The last row belongs to the node that is out: it has no protocol to open.
    sim.code(KeyCode::End);
    sim.code(KeyCode::Enter);
    assert!(sim.m.modal.is_none());
}

/// UC: UC-CLI-053
#[test]
fn a_node_that_is_out_is_not_read_and_does_not_hold_the_table() {
    let mut sim = Sim::root_with_status(Lang::EnUs);
    sim.press('5');
    let asked = sim.read_gateways(&nodes_out_json());
    assert_eq!(
        asked,
        vec![NODE_A.to_owned()],
        "a node that is out is not read"
    );
    let rows = rows(&sim.m);
    assert_eq!(
        rows.len(),
        5,
        "four protocols of the node that answered, and one row for the one that is out"
    );
    let out = rows.last().unwrap();
    assert_eq!(out.node, NODE_B);
    assert!(!out.reachable);
    assert!(out.gateway.is_none());
}

fn bad_gateway() -> Fail {
    Fail {
        status: 502,
        code: "forward.bad-gateway".to_owned(),
        message: "the node did not answer".to_owned(),
        request_id: None,
        retry_after: None,
        required: None,
        detail: None,
    }
}

/// UC: UC-CLI-053
#[test]
fn a_read_that_fails_is_named_under_the_table() {
    let mut sim = Sim::root_with_status(Lang::EnUs);
    sim.press('5');
    sim.read_gateways(&nodes_json());
    // The node was never read and the read failed: there is nothing to show, so the code is what is named.
    sim.m.gateways.read(NODE_B).reset();
    sim.m
        .gateways
        .read(NODE_B)
        .fail(2_000, bad_gateway(), 5_000);
    let missing = view::missing_nodes(&sim.m);
    assert_eq!(missing.len(), 1, "only the node that failed is named");
    assert_eq!(missing[0].node_id, NODE_B);
    assert_eq!(missing[0].reason, "forward.bad-gateway");
}

/// UC: UC-CLI-053
#[test]
fn a_read_that_fails_after_answering_keeps_the_last_numbers() {
    let mut sim = Sim::on_gateways(Lang::EnUs);
    sim.m
        .gateways
        .read(NODE_B)
        .fail(2_000, bad_gateway(), 5_000);
    let feed = sim.m.gateways.status(NODE_B).expect("the node was read");
    assert!(feed.is_stale(), "the last numbers stay, marked as old");
    assert_eq!(rows(&sim.m).len(), 8, "the rows are still there");
    let missing = view::missing_nodes(&sim.m);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].reason, "old data");
}

/// UC: UC-CLI-054
#[test]
fn g_opens_the_charts_of_the_node_the_row_belongs_to() {
    let mut sim = Sim::on_gateways(Lang::EnUs);
    assert!(sim.m.gateways.charts.is_none(), "the table is what shows");
    sim.press('g');
    let charts = sim.m.gateways.charts.as_ref().expect("the charts opened");
    assert_eq!(charts.node, NODE_A);
    assert_eq!(charts.monitor.chart, 0, "the connections come first");
    // `Esc` goes back to the table, and `g` is not `Home` while the tab is open.
    sim.code(KeyCode::Esc);
    assert!(sim.m.gateways.charts.is_none());
    sim.code(KeyCode::Home);
    assert_eq!(sim.m.gateways.selected, 0, "Home still goes to the top row");
    sim.code(KeyCode::Down);
    sim.press('g');
    assert_eq!(
        sim.m.gateways.charts.as_ref().unwrap().node,
        NODE_A,
        "a row of the same node charts the same node"
    );
}

/// UC: UC-CLI-054
#[test]
fn a_row_without_a_gateway_reading_has_nothing_to_chart() {
    let mut sim = Sim::root_with_status(Lang::EnUs);
    sim.press('5');
    sim.read_gateways(&nodes_out_json());
    sim.code(KeyCode::End);
    sim.press('g');
    assert!(sim.m.gateways.charts.is_none());
    let notice = sim.m.notice.as_ref().expect("it says why");
    assert_eq!(notice.text, "The node has no gateway reading to chart yet.");
}

/// UC: UC-CLI-054
#[test]
fn the_charts_sample_the_connections_and_both_rates() {
    let sim = Sim::on_gateway_charts(Lang::EnUs);
    let charts = sim.m.gateways.charts.as_ref().expect("the charts opened");
    let line = |protocol: &str, line: &str| line_points(&sim.m, charts, protocol, line);
    // One point per reading; the first one has no counter before it, so the connections have one more than the
    // rates.
    assert_eq!(line("sqs", "connections").len(), 6);
    assert_eq!(line("sqs", "connections").last().unwrap().value, 3.0);
    assert_eq!(line("sqs", "requests").len(), 5);
    assert_eq!(line("sqs", "requests").last().unwrap().value, 20.0);
    assert_eq!(line("sqs", "errors").last().unwrap().value, 0.2);
    // A protocol that is off is still a line of the chart: zero, not a gap.
    assert_eq!(line("sns", "requests").len(), 5);
    assert_eq!(line("sns", "requests").last().unwrap().value, 0.0);
    // Every protocol of the node is a line, in the order the server answers them.
    assert_eq!(
        protocols_of(&sim.m, NODE_A),
        vec!["sqs", "sns", "amqp", "kafka"]
    );
}

/// UC: UC-CLI-054
#[test]
fn a_counter_that_goes_down_leaves_a_gap_not_a_negative_rate() {
    let mut sim = Sim::on_gateways(Lang::EnUs);
    sim.press('g');
    // The node restarted: the counter is back to zero.
    for (requests, now) in [(340u64, 7_000u64), (10, 12_000)] {
        let effects = sim.tick(now);
        for effect in effects {
            let Effect::Call {
                call: ApiCall::Gateways(node),
                ..
            } = &effect
            else {
                continue;
            };
            sim.answer(&effect, ok(&gateways_json_at(node, 1, requests, 0)));
        }
    }
    let charts = sim.m.gateways.charts.as_ref().unwrap();
    let requests = line_points(&sim.m, charts, "sqs", "requests");
    assert_eq!(
        requests.len(),
        1,
        "the reading after the restart is no rate"
    );
    assert_eq!(requests[0].value, 0.0);
}

/// UC: UC-CLI-054
#[test]
fn the_charts_move_between_the_indicators_and_the_full_screen() {
    let mut sim = Sim::on_gateway_charts(Lang::EnUs);
    let chart = |sim: &Sim| sim.m.gateways.charts.as_ref().unwrap().monitor.chart;
    sim.code(KeyCode::Down);
    assert_eq!(chart(&sim), 1);
    sim.code(KeyCode::End);
    assert_eq!(chart(&sim), 2, "the errors come last");
    sim.code(KeyCode::Down);
    assert_eq!(chart(&sim), 2, "it stops at the last indicator");
    // `Enter` gives the chart the whole screen, and `Esc` takes the full screen away first.
    sim.code(KeyCode::Enter);
    assert!(sim.m.gateways.charts.as_ref().unwrap().monitor.full);
    sim.code(KeyCode::Esc);
    assert!(sim.m.gateways.charts.is_some(), "the charts are still open");
    assert!(!sim.m.gateways.charts.as_ref().unwrap().monitor.full);
    // `+` widens the window, and the pause freezes it.
    assert_eq!(sim.m.gateways.charts.as_ref().unwrap().monitor.window, 1);
    sim.press('+');
    assert_eq!(sim.m.gateways.charts.as_ref().unwrap().monitor.window, 2);
    sim.code(KeyCode::Char(' '));
    assert!(sim
        .m
        .gateways
        .charts
        .as_ref()
        .unwrap()
        .monitor
        .frozen
        .is_some());
}

/// UC: UC-CLI-055
#[test]
fn the_chart_on_screen_is_written_to_a_file() {
    let mut sim = Sim::on_gateway_charts(Lang::EnUs);
    sim.code(KeyCode::End);
    sim.press('e');
    match &sim.m.modal {
        Some(Modal::Input(input)) => {
            assert_eq!(input.purpose, InputPurpose::ExportGatewayCsv { chart: 2 });
            assert!(
                input.value.ends_with("-gateways.csv"),
                "the suggested name: {}",
                input.value
            );
        }
        other => panic!("the export dialog did not open: {other:?}"),
    }
    let written = sim
        .code(KeyCode::Enter)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::WriteFile { path, contents } => Some((path, contents)),
            _ => None,
        })
        .expect("the export writes a file");
    assert!(written.0.ends_with("-gateways.csv"));
    let mut lines = written.1.lines();
    assert_eq!(lines.next(), Some("time,sqs,sns,amqp,kafka"));
    assert_eq!(lines.count(), 5, "one row per reading of the chart");
}
