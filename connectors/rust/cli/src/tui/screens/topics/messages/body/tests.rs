use super::*;
use crate::tui::i18n::Lang;
use crate::tui::testing::{render, Sim};

/// A queue with one open message that has this body.
fn opened(body: &str) -> Sim {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    put(&mut sim, body);
    sim.code(KeyCode::Enter);
    assert_eq!(sim.m.modal, Some(Modal::Message));
    sim
}

fn put(sim: &mut Sim, body: &str) {
    let mon = sim.m.topics.monitor.as_mut().unwrap();
    mon.messages.rows = vec![Received {
        id: "01a2a35e-1111-7b40-a5df-017920657301".to_owned(),
        size: body.len(),
        body: body.to_owned(),
        raw: body.as_bytes().to_vec(),
        content_type: "application/json".to_owned(),
        ..Received::default()
    }];
}

fn lines(n: usize) -> String {
    (1..=n)
        .map(|i| format!("line {i:03}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn screen(sim: &Sim) -> String {
    render(&sim.m, 80, 24)
}

fn state(sim: &Sim) -> Reading {
    let mon = sim.m.topics.monitor.as_ref().unwrap();
    mon.messages.reading.clone()
}

/// UC: UC-CLI-084
#[test]
fn a_long_body_scrolls_to_its_last_line_and_back() {
    let mut sim = opened(&lines(200));
    assert!(screen(&sim).contains("line 001"));
    assert!(!screen(&sim).contains("line 200"));
    sim.code(KeyCode::End);
    assert!(screen(&sim).contains("line 200"), "{}", screen(&sim));
    // Past the end nothing is owed: one line up moves at once.
    sim.code(KeyCode::PageDown);
    sim.code(KeyCode::Up);
    assert!(!screen(&sim).contains("line 200"));
    assert!(screen(&sim).contains("line 199"));
    sim.code(KeyCode::Home);
    assert!(screen(&sim).contains("line 001"));
    // A page keeps the last line of the one before; the wheel works too.
    let height = page(&sim.m).unwrap().height;
    sim.code(KeyCode::PageDown);
    assert_eq!(state(&sim).scroll, height - 1);
    sim.send(crate::tui::msg::Msg::Scroll(-3));
    assert_eq!(state(&sim).scroll, height - 4);
}

/// UC: UC-CLI-084
#[test]
fn a_single_long_line_and_the_formatted_view_scroll_too() {
    let items: Vec<String> = (0..3000).map(|n| format!("\"item-{n:04}\"")).collect();
    let body = format!("{{\"items\":[{}]}}", items.join(","));
    let mut sim = opened(&body);
    sim.code(KeyCode::End);
    // The last item may be cut between two rows: the end of the body is what closes it.
    assert!(screen(&sim).contains("\"]}"), "{}", screen(&sim));
    sim.press('f');
    assert_eq!(state(&sim).scroll, 0, "another view starts at the top");
    assert!(screen(&sim).contains("item-0000"));
    sim.code(KeyCode::End);
    assert!(screen(&sim).contains("item-2999"));
}

/// UC: UC-CLI-085
#[test]
fn the_search_goes_to_each_match_and_wraps_round() {
    let mut sim = opened(&lines(200).replace("line 150", "line 150 NEEDLE"));
    sim.press('/');
    for c in "needle".chars() {
        sim.press(c);
    }
    assert!(screen(&sim).contains("line 150 NEEDLE"), "{}", screen(&sim));
    assert!(screen(&sim).contains("1 of 1"));
    // Deleting the text ends the highlights; the message is still there.
    for _ in 0..6 {
        sim.code(KeyCode::Backspace);
    }
    assert_eq!(page(&sim.m).unwrap().hits.len(), 0);
    sim.code(KeyCode::Home);
    for c in "line 0".chars() {
        sim.press(c);
    }
    sim.code(KeyCode::Enter);
    assert!(!typing(&sim.m));
    assert_eq!((state(&sim).hit, page(&sim.m).unwrap().hits.len()), (0, 99));
    sim.press('N');
    assert_eq!(state(&sim).hit, 98);
    assert!(screen(&sim).contains("line 099"));
    sim.press('n');
    assert_eq!(state(&sim).hit, 0);
    assert!(screen(&sim).contains("line 001"));
}

/// UC: UC-CLI-085
#[test]
fn while_searching_the_letters_are_text_and_never_act_on_the_message() {
    let mut sim = opened("a deadline, quoted\nand a value");
    sim.press('/');
    for c in "davfbq".chars() {
        assert!(sim.press(c).is_empty(), "{c} is text");
    }
    sim.send(crate::tui::msg::Msg::Paste("x\n".to_owned()));
    assert_eq!(state(&sim).find, "davfbqx");
    assert!(screen(&sim).contains("0 of 0"));
    // `Esc` clears the search first; the next one closes the message.
    sim.code(KeyCode::Esc);
    assert_eq!(state(&sim), Reading::default());
    assert_eq!(sim.m.modal, Some(Modal::Message));
    sim.code(KeyCode::Esc);
    assert_eq!(sim.m.modal, None);
}

/// UC: UC-CLI-085
#[test]
fn a_message_found_in_the_list_opens_on_the_text() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    put(&mut sim, &lines(200));
    let find = |text: &str| crate::tui::model::Find {
        text: text.to_owned(),
        ..Default::default()
    };
    let mon = sim.m.topics.monitor.as_mut().unwrap();
    mon.messages.find = Some(find("line 120"));
    sim.code(KeyCode::Enter);
    assert!(screen(&sim).contains("line 120"), "{}", screen(&sim));
    sim.code(KeyCode::Esc);
    assert_eq!(sim.m.modal, None);
    // Found by its id: the body has nothing to highlight.
    let mon = sim.m.topics.monitor.as_mut().unwrap();
    mon.messages.find = Some(find("01a2a35e"));
    sim.code(KeyCode::Enter);
    assert_eq!(state(&sim), Reading::default());
}

/// UC: UC-CLI-084, UC-CLI-085
#[test]
fn the_lines_are_cut_after_a_space_and_the_matches_ignore_case() {
    let cut = |line: &str, width| -> Vec<String> {
        wrap(line, width)
            .into_iter()
            .map(|r| line[r].to_owned())
            .collect()
    };
    assert_eq!(cut("", 5), [""]);
    assert_eq!(cut("one two three", 8), ["one two ", "three"]);
    assert_eq!(cut("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    assert_eq!(cut("    abcdef", 6), ["    ab", "cdef"], "no empty row");
    assert_eq!(cut("日本語", 4), ["日本", "語"], "two columns each");

    let line = "Ação, İstanbul e AÇÃO";
    let found: Vec<&str> = matches(line, "ação")
        .into_iter()
        .map(|r| &line[r])
        .collect();
    assert_eq!(found, ["Ação", "AÇÃO"]);
    assert_eq!(matches(line, ""), []);
}

/// UC: UC-CLI-085
#[test]
fn the_matches_are_highlighted_and_the_current_one_stands_out() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let mut sim = opened("one needle\ntwo needle");
    sim.press('/');
    for c in "needle".chars() {
        sim.press(c);
    }
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| crate::tui::view::view(f, &sim.m))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let with = |current| {
        let style = sim.m.theme.found(current);
        buffer
            .content
            .iter()
            .filter(|cell| {
                cell.style().bg == style.bg.or(cell.style().bg)
                    && cell.modifier.contains(style.add_modifier)
                    && "needle".contains(cell.symbol())
                    && cell.style().fg == style.fg.or(cell.style().fg)
            })
            .count()
    };
    assert_eq!((with(true), with(false)), (6, 6));
}
