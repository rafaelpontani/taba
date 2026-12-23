use ratatui::crossterm::event::KeyCode;

use super::*;
use crate::tui::api::{parse_topic_sample, ApiCall};
use crate::tui::i18n::Lang;
use crate::tui::model::{Feed, Messages, Monitor};
use crate::tui::testing::*;

fn the_reading(sim: &Sim) -> TopicMonitor {
    sim.m.topics.monitor.clone().expect("the charts are open")
}

/// TUI: TUI-MSG-11
#[test]
fn g_opens_the_charts_of_a_queue_and_reads_it_every_interval() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    sim.press('j');
    sim.press('g');
    assert_eq!(the_reading(&sim).name, "orders");
    let first = sim.tick(2_000);
    let call = first
        .iter()
        .find_map(|e| match e {
            Effect::Call { call, .. } => Some(call.clone()),
            _ => None,
        })
        .expect("a call");
    assert_eq!(call, ApiCall::TopicDetail("orders".to_owned()));
    sim.answer(&first[0], ok(&topic_sample_json(0)));
    // Not again before the sampling interval (5 s).
    assert!(!sim.tick(4_000).iter().any(|e| matches!(
        e,
        Effect::Call {
            call: ApiCall::TopicDetail(_),
            ..
        }
    )));
    assert!(sim.tick(7_100).iter().any(|e| matches!(
        e,
        Effect::Call {
            call: ApiCall::TopicDetail(_),
            ..
        }
    )));
}

/// TUI: TUI-MSG-11
#[test]
fn every_reading_adds_a_point_to_each_line_and_the_largest_groups_are_followed() {
    let sim = Sim::on_topic_charts(Lang::EnUs);
    let mon = the_reading(&sim);
    for key in [
        "visible",
        "invisible",
        "published",
        "consumed",
        "acked",
        "oldest",
        "g:customer-17",
        "g:customer-4",
    ] {
        assert_eq!(mon.series.get(key).map(Ring::len), Some(5), "{key}");
    }
    assert_eq!(mon.groups, ["customer-17", "customer-4"]);
    assert_eq!(mon.series["visible"].last().map(|p| p.value), Some(1800.0));
    assert_eq!(
        mon.series["g:customer-17"].last().map(|p| p.value),
        Some(200.0)
    );
}

/// TUI: TUI-MSG-11
#[test]
fn at_most_three_groups_are_followed_and_an_empty_queue_has_an_age_of_zero() {
    let mut mon = TopicMonitor {
        name: "q".into(),
        tab: TopicTab::Charts,
        kind: TopicKind::Queue,
        dead_letter: false,
        messages: Messages::default(),
        monitor: Monitor::default(),
        feed: Feed::default(),
        series: HashMap::new(),
        groups: Vec::new(),
        partitions: None,
        partition: 0,
        last_offsets: None,
    };
    let sample = parse_topic_sample(
        r#"{"topGroups":[{"groupId":"a","oldestAge":1},{"groupId":"b","oldestAge":2},{"groupId":"c","oldestAge":3},{"groupId":"d","oldestAge":4}]}"#,
    )
    .expect("a sample");
    record(&mut mon, 10, 1_000, &sample);
    assert_eq!(mon.groups, ["a", "b", "c"]);
    assert!(!mon.series.contains_key("g:d"));
    // No messages: the oldest age is zero, not a gap.
    assert_eq!(mon.series["oldest"].last().map(|p| p.value), Some(0.0));
}

/// TUI: TUI-MON-03
#[test]
fn the_window_the_freeze_and_the_scale_are_kept_by_the_charts() {
    let mut sim = Sim::on_topic_charts(Lang::EnUs);
    assert_eq!(the_reading(&sim).monitor.window, 1);
    sim.press('-');
    assert_eq!(the_reading(&sim).monitor.window, 0);
    sim.press('+');
    sim.press('+');
    assert_eq!(the_reading(&sim).monitor.window, 2);
    sim.press(' ');
    assert_eq!(the_reading(&sim).monitor.frozen, Some(22_000));
    sim.press(' ');
    assert_eq!(the_reading(&sim).monitor.frozen, None);
    sim.press('z');
    assert!(the_reading(&sim).monitor.fixed_scale);
}

/// TUI: TUI-MSG-11
#[test]
fn esc_goes_back_to_the_list_and_a_distributor_has_no_charts() {
    let mut sim = Sim::on_topic_charts(Lang::EnUs);
    sim.code(KeyCode::Esc);
    assert!(sim.m.topics.monitor.is_none());
    sim.code(KeyCode::Home);
    assert_eq!(
        super::super::selected(&sim.m).expect("selected").name,
        "fanout"
    );
    sim.press('g');
    assert!(sim.m.topics.monitor.is_none());
    assert!(sim.m.notice.is_some());
}

/// TUI: TUI-MON-07
#[test]
fn the_charts_export_one_column_per_line() {
    let mut sim = Sim::on_topic_charts(Lang::EnUs);
    sim.press('e');
    assert!(matches!(
        &sim.m.modal,
        Some(Modal::Input(i)) if i.purpose == InputPurpose::ExportTopicCsv
    ));
    let csv = export_csv(&sim.m);
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("time,visible,invisible,in,out,deleted,queue,customer-17,customer-4")
    );
    assert_eq!(lines.count(), 5);
}

/// TUI: TUI-FRM-04
#[test]
fn the_charts_draw_in_both_languages() {
    for lang in [Lang::EnUs, Lang::PtBr] {
        let sim = Sim::on_topic_charts(lang);
        for (width, height) in [(80, 24), (120, 40)] {
            let backend = ratatui::backend::TestBackend::new(width, height);
            let mut terminal = ratatui::Terminal::new(backend).expect("terminal");
            terminal
                .draw(|f| crate::tui::view::view(f, &sim.m))
                .expect("draw");
            let text: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|c| c.symbol())
                .collect();
            assert!(text.contains("orders"), "{lang:?} {width}x{height}");
        }
    }
}

/// UC: UC-CLI-045
#[test]
fn t_opens_the_partitions_of_a_stream_and_reads_them_every_interval() {
    let mut sim = Sim::on_stream_partitions(Lang::EnUs, None);
    let mon = the_reading(&sim);
    assert_eq!(
        (mon.name.as_str(), mon.tab),
        ("events", TopicTab::Partitions)
    );
    let partitions = mon.partitions.expect("the reading is kept");
    assert_eq!(partitions.len(), 6);
    assert_eq!(
        (partitions[2].start_offset, partitions[2].end_offset),
        (Some(20), Some(300))
    );
    assert_eq!(partitions[0].replicas.len(), 2);
    // The lag of each group over the whole stream, the largest first.
    assert_eq!(
        group_lags(&partitions),
        [
            ("late".to_owned(), 60),
            ("billing".to_owned(), 42),
            ("audit".to_owned(), 0)
        ]
    );
    // Again at the sampling interval, not before.
    assert!(!sim
        .poll(4_000)
        .contains(&ApiCall::TopicPartitions("events".to_owned())));
    assert!(sim
        .poll(7_100)
        .contains(&ApiCall::TopicPartitions("events".to_owned())));
}

/// UC: UC-CLI-045
#[test]
fn the_arrows_choose_a_partition_and_stay_inside_a_reading_that_shrank() {
    let mut sim = Sim::on_stream_partitions(Lang::EnUs, None);
    sim.code(KeyCode::Down);
    sim.code(KeyCode::Down);
    assert_eq!(the_reading(&sim).partition, 2);
    sim.code(KeyCode::End);
    assert_eq!(the_reading(&sim).partition, 5);
    let mon = sim.m.topics.monitor.as_mut().expect("open");
    let mut fewer = mon.partitions.clone().expect("read");
    fewer.truncate(3);
    record_partitions(mon, fewer);
    assert_eq!(the_reading(&sim).partition, 2);
    sim.code(KeyCode::Esc);
    assert!(sim.m.topics.monitor.is_none());
}

/// UC: UC-CLI-045
#[test]
fn a_partition_whose_primary_did_not_answer_is_marked_and_the_rest_is_kept() {
    let sim = Sim::on_stream_partitions(Lang::EnUs, Some(4));
    let partitions = the_reading(&sim).partitions.expect("read");
    assert!(is_unanswered(&partitions[4]));
    assert!(partitions[4].groups.is_empty());
    assert!(!is_unanswered(&partitions[3]));
    // The totals leave out what did not answer.
    assert_eq!(
        group_lags(&partitions)
            .iter()
            .find(|(g, _)| g == "billing")
            .map(|(_, lag)| *lag),
        Some(35)
    );
}

/// UC: UC-CLI-045
#[test]
fn only_a_stream_has_partitions() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    sim.press('j');
    sim.press('t');
    assert!(sim.m.topics.monitor.is_none());
    let notice = sim.m.notice.as_ref().expect("the reason is told");
    assert_eq!(notice.text, "Only a stream has partitions.");
    assert_eq!(no_partitions(TopicKind::Stream), None);
    assert_eq!(
        no_partitions(TopicKind::Distributor),
        Some("gate.topic-no-partitions")
    );
}

fn stream_monitor() -> TopicMonitor {
    TopicMonitor::new("events".into(), TopicTab::Charts, TopicKind::Stream, false)
}

fn last(mon: &TopicMonitor, key: &str) -> Option<f64> {
    mon.series
        .get(key)
        .and_then(|ring| ring.last())
        .map(|p| p.value)
}

/// UC: UC-CLI-046
#[test]
fn g_opens_the_charts_of_a_stream_fed_by_its_partitions() {
    let sim = Sim::on_stream_charts(Lang::EnUs);
    let mon = the_reading(&sim);
    assert_eq!((mon.tab, mon.kind), (TopicTab::Charts, TopicKind::Stream));
    // The groups followed are the largest when they first showed up.
    assert_eq!(mon.groups, ["late", "billing", "audit"]);
    // The lag: the largest of the groups, and each group summed over the six partitions.
    assert_eq!(mon.series["lag"].len(), 2);
    assert_eq!(last(&mon, "lag"), Some(72.0));
    assert_eq!(last(&mon, "g:billing"), Some(72.0));
    assert_eq!(last(&mon, "g:late"), Some(60.0));
    assert_eq!(last(&mon, "g:audit"), Some(0.0));
    // The end of each partition.
    assert_eq!(last(&mon, "p:0"), Some(150.0));
    assert_eq!(last(&mon, "p:5"), Some(900.0));
    // The flow needs two readings: 1050 records in 5.1 s, and what each group processed of them.
    assert_eq!(mon.series["appended"].len(), 1);
    for (key, records) in [
        ("appended", 1050.0),
        ("r:audit", 1050.0),
        ("r:billing", 1020.0),
        ("r:late", 0.0),
    ] {
        let rate = last(&mon, key).expect("a rate");
        assert!((rate - records / 5.1).abs() < 0.01, "{key}: {rate}");
    }
    // A stream never asks for the numbers of a queue.
    assert!(!sim.log.iter().any(|e| matches!(
        e,
        Effect::Call {
            call: ApiCall::TopicDetail(_),
            ..
        }
    )));
}

/// UC: UC-CLI-046
#[test]
fn a_partition_that_did_not_answer_leaves_a_gap_and_the_reading_is_partial() {
    let mut mon = stream_monitor();
    let first = crate::tui::api::parse_partitions(&partitions_json(None)).expect("read");
    record_stream(&mut mon, 10, 1_000, &first);
    assert!(!mon.series["lag"].last().expect("a point").partial);
    let second =
        crate::tui::api::parse_partitions(&grown_partitions_json(Some(4), 50)).expect("read");
    record_stream(&mut mon, 10, 6_000, &second);
    // Partition 4 has no point for the second reading; the flow counts only the partitions that answered twice.
    assert_eq!(mon.series["p:4"].len(), 1);
    assert_eq!(mon.series["p:3"].len(), 2);
    assert_eq!(last(&mon, "appended"), Some((1050.0 - 250.0) / 5.0));
    assert_eq!(last(&mon, "r:audit"), Some((1050.0 - 250.0) / 5.0));
    assert!(mon.series["appended"].last().expect("a point").partial);
    assert!(mon.series["lag"].last().expect("a point").partial);
    // A partition back with a smaller end (a new primary behind) does not give a negative rate.
    let third = crate::tui::api::parse_partitions(&partitions_json(None)).expect("read");
    record_stream(&mut mon, 10, 11_000, &third);
    assert_eq!(last(&mon, "appended"), Some(0.0));
    assert_eq!(last(&mon, "r:audit"), Some(0.0));
}

/// UC: UC-CLI-046
#[test]
fn the_charts_of_a_stream_are_chosen_with_the_arrows_and_exported() {
    let mut sim = Sim::on_stream_charts(Lang::EnUs);
    assert_eq!(charts_of(TopicKind::Stream).len(), 3);
    sim.code(KeyCode::End);
    assert_eq!(the_reading(&sim).monitor.chart, 2);
    sim.code(KeyCode::Down);
    assert_eq!(the_reading(&sim).monitor.chart, 2);
    sim.code(KeyCode::Home);
    assert_eq!(the_reading(&sim).monitor.chart, 0);
    let csv = export_csv(&sim.m);
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("time,largest,late,billing,audit,in,out late,out billing,out audit,p0,p1,p2,p3,p4,p5")
    );
    assert_eq!(lines.count(), 2);
    assert_eq!(no_charts(TopicKind::Stream), None);
    assert_eq!(
        no_charts(TopicKind::Distributor),
        Some("gate.topic-no-charts")
    );
}

/// UC: UC-CLI-071
#[test]
fn the_strip_under_the_list_shows_the_charts_of_a_stream_and_g_goes_on_from_them() {
    let mut sim = Sim::on_stream_strip(Lang::EnUs);
    let strip = crate::tui::screens::topics::preview::current(&sim.m).expect("the strip");
    assert_eq!(
        (strip.name.as_str(), strip.kind),
        ("events", TopicKind::Stream)
    );
    assert_eq!(last(strip, "lag"), Some(72.0));
    assert_eq!(strip.series["lag"].len(), 2);
    assert_eq!(strip.series["appended"].len(), 1);
    // The strip is of the partitions: the numbers of a queue are never asked for a stream.
    assert!(!sim.log.iter().any(|e| matches!(
        e,
        Effect::Call {
            call: ApiCall::TopicDetail(_),
            ..
        }
    )));
    // `g` opens with what the strip already sampled, the partitions included.
    sim.press('g');
    let mon = the_reading(&sim);
    assert_eq!(mon.series["lag"].len(), 2);
    assert_eq!(mon.partitions.as_ref().map(Vec::len), Some(6));
    assert!(mon.last_offsets.is_some());
}

/// UC: UC-CLI-071
#[test]
fn a_name_created_again_as_another_type_starts_its_strip_over() {
    let mut sim = Sim::on_stream_strip(Lang::EnUs);
    sim.m.topics.previews[0].kind = TopicKind::Queue;
    crate::tui::screens::topics::preview::prepare(&mut sim.m);
    let strip = crate::tui::screens::topics::preview::current(&sim.m).expect("the strip");
    assert_eq!(strip.kind, TopicKind::Stream);
    assert!(strip.series.is_empty());
}
