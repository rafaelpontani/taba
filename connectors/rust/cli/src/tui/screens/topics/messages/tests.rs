use ratatui::crossterm::event::KeyCode;

use super::*;
use crate::tui::api::Me;
use crate::tui::i18n::Lang;
use crate::tui::keymap::Scope;
use crate::tui::model::TopicTab;
use crate::tui::testing::*;
use crate::tui::update::scope_of;

fn first_call(effects: &[Effect]) -> (Effect, ApiCall) {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Call { call, .. } => Some((e.clone(), call.clone())),
            _ => None,
        })
        .expect("a call")
}

fn all_calls(effects: &[Effect]) -> Vec<ApiCall> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Call { call, .. } => Some(call.clone()),
            _ => None,
        })
        .collect()
}

fn type_text(sim: &mut Sim, text: &str) {
    for c in text.chars() {
        sim.press(c);
    }
}

fn mon(sim: &Sim) -> TopicMonitor {
    sim.m.topics.monitor.clone().expect("a topic is open")
}

fn notice(sim: &Sim) -> String {
    sim.m
        .notice
        .as_ref()
        .map(|n| n.text.clone())
        .unwrap_or_default()
}

/// Reads `n` messages through the confirmation, as a person would.
fn read(sim: &mut Sim, n: u32) {
    sim.press('r');
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert_eq!(editor.text("hold"), "30", "the time comes filled in");
    assert_eq!(editor.text("max"), "10", "the number comes filled in");
    sim.code(KeyCode::Enter);
    let effects = sim.code(KeyCode::Enter);
    let (effect, call) = first_call(&effects);
    assert_eq!(call, ApiCall::Receive("orders".to_owned(), 30, 10));
    sim.answer(&effect, ok(&messages_json(n)));
}

/// TUI: TUI-MSG-01
#[test]
fn x_opens_the_messages_of_the_topic_as_a_dialog_and_esc_closes_it() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    assert_eq!(mon(&sim).name, "orders");
    assert_eq!(mon(&sim).tab, TopicTab::Messages);
    assert_eq!(scope_of(&sim.m), Scope::Messages);
    // The arrows do not change the view: the charts are their own dialog, opened from the list.
    sim.code(KeyCode::Left);
    assert_eq!(mon(&sim).tab, TopicTab::Messages);
    sim.code(KeyCode::Esc);
    assert!(sim.m.topics.monitor.is_none());
    assert_eq!(scope_of(&sim.m), Scope::Topics);
}

/// TUI: TUI-MSG-06
#[test]
fn opening_the_view_never_reads_the_queue() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    let asked = all_calls(&sim.tick(3_000));
    assert!(
        asked.contains(&ApiCall::TopicDetail("orders".to_owned())),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|c| matches!(c, ApiCall::Receive(..))),
        "{asked:?}"
    );
    assert!(mon(&sim).messages.rows.is_empty());
}

/// TUI: TUI-MSG-08
#[test]
fn a_distributor_only_publishes() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    // `fanout` is the first of the list.
    sim.press('g');
    assert!(
        sim.m.topics.monitor.is_none(),
        "no charts for a distributor"
    );
    sim.press('x');
    assert_eq!(mon(&sim).kind, crate::tui::api::TopicKind::Distributor);
    assert_eq!(mon(&sim).tab, TopicTab::Messages);
    sim.press('r');
    assert!(sim.m.modal.is_none());
    assert!(notice(&sim).contains("distributor"), "{}", notice(&sim));
    sim.press('p');
    assert!(matches!(sim.m.modal, Some(Modal::Editor(_))));
    // It is not sampled: it has no queue.
    sim.code(KeyCode::Esc);
    let asked = all_calls(&sim.tick(3_000));
    assert!(
        !asked.iter().any(|c| matches!(c, ApiCall::TopicDetail(_))),
        "{asked:?}"
    );
}

/// TUI: TUI-MSG-02
#[test]
fn publishing_checks_the_form_sends_the_message_and_says_the_result() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('p');
    // An empty body is told, in the form.
    sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('s'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor.error.is_some());
    assert_eq!(editor.fields[editor.focus].id, "body");
    type_text(&mut sim, r#"{"order":7}"#);
    // Content type, the base64 box, then the group.
    sim.code(KeyCode::Tab);
    sim.code(KeyCode::Tab);
    sim.code(KeyCode::Tab);
    type_text(&mut sim, "customer-7");
    let effects = sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('s'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    let (effect, call) = first_call(&effects);
    assert_eq!(
        call,
        ApiCall::Publish(PublishSpec {
            topic: "orders".into(),
            body: r#"{"order":7}"#.into(),
            content_type: "application/json".into(),
            group_id: Some("customer-7".into()),
            deduplication_id: None,
            partition: None,
            headers: Vec::new(),
        })
    );
    // The route carries the body, the type and the group.
    let route = call.to_call();
    assert_eq!(route.method, "POST");
    assert_eq!(route.body, br#"{"order":7}"#.to_vec());
    sim.answer(&effect, ok(r#"{"id":"01a1-m9"}"#));
    assert!(sim.m.modal.is_none());
    assert!(mon(&sim)
        .messages
        .last
        .as_ref()
        .unwrap()
        .1
        .contains("01a1-m9"));
}

/// TUI: TUI-MSG-02
#[test]
fn a_refused_publication_keeps_the_form_open_with_the_reason() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "hello");
    let effects = sim.code(KeyCode::Tab);
    assert!(effects.is_empty());
    let effects = sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('s'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    let (effect, _) = first_call(&effects);
    sim.answer(&effect, fail(413, "message.too-large", "{}"));
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor
        .error
        .as_deref()
        .unwrap_or("")
        .contains("message.too-large"));
    assert!(!editor.busy);
}

/// TUI: TUI-MSG-03, TUI-MSG-04
#[test]
fn reading_asks_first_and_each_reading_replaces_the_list() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    // Esc on the confirmation reads nothing.
    sim.press('r');
    let effects = sim.code(KeyCode::Esc);
    assert!(all_calls(&effects).is_empty());
    // Opening the form reads nothing; only sending it does.
    sim.press('r');
    assert!(matches!(sim.m.modal, Some(Modal::Editor(_))));
    sim.code(KeyCode::Esc);

    read(&mut sim, 3);
    let rows = mon(&sim).messages.rows;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].id, "01a1-m1");
    assert_eq!(rows[0].group.as_deref(), Some("customer-1"));
    assert!(rows.iter().all(|r| r.held_until.is_some()));
    sim.press('j');
    assert_eq!(mon(&sim).messages.selected, 1);
    read(&mut sim, 2);
    // The list is cleared: only what the last reading brought, with the first one selected.
    assert_eq!(mon(&sim).messages.rows.len(), 2);
    assert_eq!(mon(&sim).messages.selected, 0);
    assert_eq!(mon(&sim).messages.rows[0].id, "01a1-m1");
}

/// TUI: TUI-MSG-03
#[test]
fn acknowledging_gives_back_and_the_expiry_of_the_hold_are_told_by_the_row() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 3);
    // Ack the first.
    let effects = sim.press('a');
    let (effect, call) = first_call(&effects);
    assert_eq!(
        call,
        ApiCall::Ack("orders".into(), "01a1-m1".into(), "rt-1".into())
    );
    assert_eq!(call.to_call().method, "DELETE");
    sim.answer(&effect, ok("{}"));
    assert!(mon(&sim).messages.rows[0].acked);
    // It cannot be acknowledged again.
    sim.press('a');
    assert!(notice(&sim).contains("not held"), "{}", notice(&sim));
    // Give the second back.
    sim.press('j');
    let effects = sim.press('v');
    let (effect, call) = first_call(&effects);
    assert_eq!(
        call,
        ApiCall::Visibility("orders".into(), "01a1-m2".into(), "rt-2".into(), 0)
    );
    assert_eq!(call.to_call().method, "PUT");
    sim.answer(
        &effect,
        ok(r#"{"id":"01a1-m2","invisibleUntil":"2026-10-16T10:00:00Z"}"#),
    );
    assert!(!is_held(&mon(&sim).messages.rows[1], sim.m.now));
    // The third is acknowledged with the others at once; only what is held goes.
    let effects = sim.press('A');
    assert_eq!(
        all_calls(&effects),
        vec![ApiCall::Ack(
            "orders".into(),
            "01a1-m3".into(),
            "rt-3".into()
        )]
    );
    // After the hold, nothing can be acknowledged: the receipt is dead.
    let mut late = Sim::on_topic_messages(Lang::EnUs);
    read(&mut late, 1);
    late.tick(1_000 + 31_000);
    late.press('a');
    assert!(notice(&late).contains("not held"), "{}", notice(&late));
}

/// TUI: TUI-MSG-03
#[test]
fn a_refused_acknowledgement_is_a_line_and_the_row_stops_being_held() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 1);
    let effects = sim.press('a');
    let (effect, _) = first_call(&effects);
    sim.answer(&effect, fail(409, "message.receipt-expired", "{}"));
    assert!(sim.m.modal.is_none(), "{:?}", sim.m.modal);
    assert!(
        mon(&sim)
            .messages
            .last
            .as_ref()
            .unwrap()
            .1
            .contains("not changed"),
        "{:?}",
        mon(&sim).messages.last
    );
    assert!(!is_held(&mon(&sim).messages.rows[0], sim.m.now));
}

/// TUI: TUI-MSG-07
#[test]
fn pruning_asks_for_the_name_and_reports_how_many_were_removed() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 2);
    sim.press('P');
    type_text(&mut sim, "order");
    let effects = sim.code(KeyCode::Enter);
    assert!(all_calls(&effects).is_empty(), "the name is not complete");
    type_text(&mut sim, "s");
    let effects = sim.code(KeyCode::Enter);
    let (effect, call) = first_call(&effects);
    assert_eq!(call, ApiCall::Prune("orders".to_owned()));
    assert_eq!(call.to_call().method, "DELETE");
    assert_eq!(call.to_call().path, "/topics/orders/messages");
    sim.answer(&effect, ok(r#"{"removed":1500,"nodes":[]}"#));
    assert!(mon(&sim)
        .messages
        .last
        .as_ref()
        .unwrap()
        .1
        .contains("1,500"));
    assert!(mon(&sim).messages.rows.iter().all(|r| r.acked));
}

/// TUI: TUI-MSG-08
#[test]
fn what_the_token_may_not_do_is_refused_with_the_reason() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.m.me.data = Some(Me {
        auth_enabled: true,
        permissions: vec!["publish".to_owned()],
        ..Me::default()
    });
    sim.press('r');
    assert!(sim.m.modal.is_none());
    assert!(notice(&sim).contains("consume"), "{}", notice(&sim));
    sim.press('P');
    assert!(sim.m.modal.is_none());
    assert!(notice(&sim).contains("manage"), "{}", notice(&sim));
    sim.press('p');
    assert!(matches!(sim.m.modal, Some(Modal::Editor(_))));
    sim.code(KeyCode::Esc);
    sim.m.me.data = Some(Me {
        auth_enabled: true,
        permissions: vec!["consume".to_owned()],
        ..Me::default()
    });
    sim.press('p');
    assert!(sim.m.modal.is_none());
    assert!(notice(&sim).contains("publish"), "{}", notice(&sim));
}

/// TUI: TUI-MSG-04
#[test]
fn reading_again_clears_the_list_even_when_nothing_came() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 3);
    assert_eq!(mon(&sim).messages.rows.len(), 3);
    sim.press('j');
    read(&mut sim, 0);
    assert!(mon(&sim).messages.rows.is_empty());
    assert_eq!(mon(&sim).messages.selected, 0);
    assert!(
        !notice_or_line(&sim).is_empty(),
        "the line says that nothing came"
    );
}

fn notice_or_line(sim: &Sim) -> String {
    mon(sim)
        .messages
        .last
        .as_ref()
        .map(|(_, text)| text.clone())
        .unwrap_or_default()
}

/// TUI: TUI-MSG-02
#[test]
fn the_body_may_have_several_lines_and_goes_as_typed() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "{");
    sim.code(KeyCode::Enter);
    type_text(&mut sim, "  \"order\": 7");
    sim.code(KeyCode::Enter);
    type_text(&mut sim, "}");
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert_eq!(editor.focus, 0, "Enter in the body breaks the line");
    let effects = sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('s'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    let (_, call) = first_call(&effects);
    let ApiCall::Publish(spec) = call else {
        panic!("{call:?}")
    };
    assert_eq!(
        String::from_utf8(spec.body).unwrap(),
        "{
  \"order\": 7
}"
    );
}

/// TUI: TUI-MSG-06
#[test]
fn the_time_of_invisibility_can_be_changed_and_must_be_a_number_above_zero() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('r');
    sim.code(KeyCode::Tab);
    // The field comes with 30; Ctrl+u clears it.
    sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('u'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    type_text(&mut sim, "0");
    assert!(sim.code(KeyCode::Enter).is_empty());
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor.error.is_some(), "a zero is refused in the form");
    sim.code(KeyCode::Backspace);
    type_text(&mut sim, "90");
    let effects = sim.code(KeyCode::Enter);
    let (effect, call) = first_call(&effects);
    assert_eq!(call, ApiCall::Receive("orders".to_owned(), 90, 10));
    assert!(call
        .to_call()
        .query
        .contains(&("visibilityTimeout".to_owned(), "90".to_owned())));
    sim.answer(&effect, ok(&messages_json(2)));
    assert!(sim.m.modal.is_none());
    // The rows are held for the time that was asked.
    let row = &mon(&sim).messages.rows[0];
    assert_eq!(row.held_until, Some(sim.m.now + 90_000));
}

/// TUI: TUI-MSG-06
#[test]
fn the_form_of_reading_asks_how_many_messages_with_ten_by_default() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('r');
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert_eq!(editor.text("max"), "10");
    assert_eq!(editor.text("hold"), "30");
    // A zero is refused in the form; 3 goes to the call.
    sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('u'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    type_text(&mut sim, "0");
    sim.code(KeyCode::Tab);
    assert!(sim.code(KeyCode::Enter).is_empty());
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor.error.is_some());
    sim.code(KeyCode::BackTab);
    sim.code(KeyCode::Backspace);
    type_text(&mut sim, "3");
    sim.code(KeyCode::Tab);
    let effects = sim.code(KeyCode::Enter);
    let (effect, call) = first_call(&effects);
    assert_eq!(call, ApiCall::Receive("orders".to_owned(), 30, 3));
    assert!(call
        .to_call()
        .query
        .contains(&("maxMessages".to_owned(), "3".to_owned())));
    sim.answer(&effect, ok(&messages_json(3)));
}

/// TUI: TUI-MSG-07
#[test]
fn enter_opens_the_message_and_it_can_change_its_time_or_be_deleted_while_it_is_held() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 2);
    sim.code(KeyCode::Enter);
    assert_eq!(sim.m.modal, Some(Modal::Message));
    // v asks for the new time (30 by default) and sends it for the message that is open.
    sim.press('v');
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert_eq!(editor.text("seconds"), "30");
    let effects = sim.code(KeyCode::Enter);
    let (effect, call) = first_call(&effects);
    let ApiCall::Visibility(topic, id, _, secs) = call.clone() else {
        panic!("{call:?}")
    };
    assert_eq!(
        (topic.as_str(), id.as_str(), secs),
        ("orders", "01a1-m1", 30)
    );
    sim.answer(&effect, ok("{}"));
    assert!(sim.m.modal.is_none());
    let row = &mon(&sim).messages.rows[0];
    assert_eq!(row.held_until, Some(sim.m.now + 30_000));
    // d deletes it and closes the dialog.
    sim.code(KeyCode::Enter);
    let effects = sim.press('d');
    let (effect, call) = first_call(&effects);
    assert!(matches!(call, ApiCall::Ack(..)), "{call:?}");
    sim.answer(&effect, ok("{}"));
    assert!(sim.m.modal.is_none());
    assert!(mon(&sim).messages.rows[0].acked);
}

/// TUI: TUI-MSG-08
#[test]
fn when_the_time_runs_out_the_open_message_says_it_cannot_be_handled_any_more() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 1);
    sim.code(KeyCode::Enter);
    // The hold ends while the message is open.
    sim.m.now += 31_000;
    assert!(sim.press('v').is_empty());
    assert_eq!(
        sim.m.modal,
        Some(Modal::Message),
        "the dialog stays; the key says why it cannot run"
    );
    assert!(notice(&sim).contains("not held"), "{}", notice(&sim));
    assert!(sim.press('d').is_empty());
    sim.code(KeyCode::Esc);
    assert!(sim.m.modal.is_none());
}

/// TUI: TUI-MSG-02
#[test]
fn a_body_in_base64_is_sent_as_the_bytes_it_stands_for_and_a_bad_one_is_refused() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "aGVsbG8gd29ybGQ=");
    // Tab to the box (content type, then the box) and tick it.
    sim.code(KeyCode::Tab);
    sim.code(KeyCode::Tab);
    sim.press(' ');
    let send = |sim: &mut Sim| {
        sim.send(crate::tui::msg::Msg::Key(
            ratatui::crossterm::event::KeyEvent::new(
                KeyCode::Char('s'),
                ratatui::crossterm::event::KeyModifiers::CONTROL,
            ),
        ))
    };
    let effects = send(&mut sim);
    let (_, call) = first_call(&effects);
    let ApiCall::Publish(spec) = call else {
        panic!("{call:?}")
    };
    assert_eq!(spec.body, b"hello world".to_vec());
    // Text that is not base64 stays in the form with the reason.
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "this is *not* base64");
    sim.code(KeyCode::Tab);
    sim.code(KeyCode::Tab);
    sim.press(' ');
    assert!(send(&mut sim).is_empty());
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor.error.is_some());
    assert_eq!(editor.fields[editor.focus].id, "body");
}

/// TUI: TUI-MSG-07
#[test]
fn f_and_b_switch_the_way_the_open_message_is_shown_and_pressing_again_goes_back() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    read(&mut sim, 1);
    sim.code(KeyCode::Enter);
    assert_eq!(mon(&sim).messages.view, BodyView::Sent);
    sim.press('f');
    assert_eq!(mon(&sim).messages.view, BodyView::Formatted);
    sim.press('b');
    assert_eq!(mon(&sim).messages.view, BodyView::Base64);
    sim.press('b');
    assert_eq!(mon(&sim).messages.view, BodyView::Sent);
    assert_eq!(sim.m.modal, Some(Modal::Message));
}

// ---------- streams ----------

fn ctrl_s(sim: &mut Sim) -> Vec<Effect> {
    sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('s'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ))
}

fn form(sim: &Sim) -> &Editor {
    match &sim.m.modal {
        Some(Modal::Editor(editor)) => editor,
        other => panic!("the form is open: {other:?}"),
    }
}

/// Moves the focus to a field of the open form.
fn go_to(sim: &mut Sim, id: &str) {
    for _ in 0..10 {
        if form(sim).fields[form(sim).focus].id == id {
            return;
        }
        sim.code(KeyCode::Tab);
    }
    panic!("no field {id}");
}

/// Empties the focused text field.
fn clear(sim: &mut Sim) {
    sim.send(crate::tui::msg::Msg::Key(
        ratatui::crossterm::event::KeyEvent::new(
            KeyCode::Char('u'),
            ratatui::crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
}

fn query_of(call: &ApiCall) -> Vec<(String, String)> {
    call.to_call().query
}

/// UC: UC-CLI-043
#[test]
fn publishing_to_a_stream_sends_the_key_the_partition_and_the_headers() {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    sim.press('p');
    assert!(matches!(form(&sim).purpose, Purpose::StreamPublish { .. }));
    // A stream has a key, a partition and headers; no deduplication id.
    let ids: Vec<&str> = form(&sim).fields.iter().map(|f| f.id).collect();
    assert_eq!(
        ids,
        [
            "body",
            "content-type",
            "base64",
            "key",
            "partition",
            "headers"
        ]
    );
    type_text(&mut sim, r#"{"click":1}"#);
    go_to(&mut sim, "key");
    type_text(&mut sim, "user-7");
    go_to(&mut sim, "partition");
    type_text(&mut sim, "2");
    go_to(&mut sim, "headers");
    // One header per line, `name=value` or `name: value`; a value may hold `=`; `#` and blank lines are skipped.
    type_text(&mut sim, "trace=abc=1");
    sim.code(KeyCode::Enter);
    type_text(&mut sim, "# a note");
    sim.code(KeyCode::Enter);
    sim.code(KeyCode::Enter);
    type_text(&mut sim, "source: web");
    let (effect, call) = first_call(&ctrl_s(&mut sim));
    let ApiCall::Publish(spec) = &call else {
        panic!("{call:?}")
    };
    assert_eq!(spec.group_id.as_deref(), Some("user-7"));
    assert_eq!(spec.partition, Some(2));
    assert_eq!(
        spec.headers,
        [
            ("trace".to_owned(), "abc=1".to_owned()),
            ("source".to_owned(), "web".to_owned())
        ]
    );
    // The query is the one of `taba_client::stream::publish_record`.
    let query = query_of(&call);
    assert!(
        query.contains(&("groupId".to_owned(), "user-7".to_owned())),
        "{query:?}"
    );
    assert!(
        query.contains(&("partition".to_owned(), "2".to_owned())),
        "{query:?}"
    );
    assert!(
        query.contains(&(
            "headers".to_owned(),
            r#"{"trace":"abc=1","source":"web"}"#.to_owned()
        )),
        "{query:?}"
    );
    sim.answer(
        &effect,
        ok(r#"{"id":"01a1-r41","partition":2,"offset":41}"#),
    );
    assert!(sim.m.modal.is_none());
    let last = mon(&sim).messages.last.expect("the result is told").1;
    assert_eq!(last, "Published to partition 2 at offset 41");
}

/// UC: UC-CLI-043
#[test]
fn a_record_with_no_key_partition_or_headers_sends_none() {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "hello");
    let (_, call) = first_call(&ctrl_s(&mut sim));
    let query = query_of(&call);
    assert!(
        !query
            .iter()
            .any(|(k, _)| k == "groupId" || k == "partition" || k == "headers"),
        "{query:?}"
    );
}

/// UC: UC-CLI-043
#[test]
fn the_headers_and_the_partition_are_checked_in_the_form_and_point_at_the_wrong_line() {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    sim.press('p');
    type_text(&mut sim, "hello");
    // `events` has 6 partitions: 6 is out.
    go_to(&mut sim, "partition");
    type_text(&mut sim, "6");
    assert!(ctrl_s(&mut sim).is_empty());
    assert_eq!(form(&sim).fields[form(&sim).focus].id, "partition");
    assert_eq!(
        form(&sim).error.as_deref(),
        Some("Partition: a whole number from 0 to 5 (empty for the partition of the key).")
    );
    clear(&mut sim);
    go_to(&mut sim, "headers");
    for (text, line, reason) in [
        (
            "a=1\n\ntaba.trace=x",
            3,
            "names starting with taba. are kept by the server",
        ),
        ("a=1\nb=2\na=3", 3, "that name is already on a line above"),
        ("just text", 1, "write name=value"),
        ("a=1\n=2", 2, "write name=value"),
    ] {
        // The area is emptied (Ctrl+U empties a field) and typed again.
        clear(&mut sim);
        for c in text.chars() {
            if c == '\n' {
                sim.code(KeyCode::Enter);
            } else {
                sim.press(c);
            }
        }
        assert!(ctrl_s(&mut sim).is_empty(), "{text:?}");
        let editor = form(&sim);
        let error = editor.error.clone().unwrap_or_default();
        assert!(
            error.contains(&format!("line {line}")) && error.contains(reason),
            "{text:?}: {error}"
        );
        // The focus and the cursor go to the wrong line.
        let field = &editor.fields[editor.focus];
        assert_eq!(field.id, "headers");
        assert_eq!(field.line_col().0, line - 1, "{text:?}");
    }
}

/// UC: UC-CLI-043
#[test]
fn parse_headers_follows_the_rules_of_the_server() {
    assert_eq!(parse_headers(""), Ok(Vec::new()));
    assert_eq!(
        parse_headers(" a = 1 \n# skipped\n\nb: x=y\nc="),
        Ok(vec![
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "x=y".to_owned()),
            ("c".to_owned(), String::new()),
        ])
    );
    // A name that only looks like the prefix is fine; the prefix itself is not.
    assert!(parse_headers("tabak=1").is_ok());
    assert_eq!(
        parse_headers("taba.x=1"),
        Err((0, "editor.error.header-reserved"))
    );
    assert_eq!(header_count("a=1\n\n# c\nb=2"), 2);
}

/// UC: UC-CLI-044
#[test]
fn reading_a_stream_takes_a_partition_from_an_offset_and_goes_on_from_where_it_ended() {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    sim.press('/');
    assert!(matches!(form(&sim).purpose, Purpose::StreamRead { .. }));
    assert_eq!(form(&sim).text("partition"), "0");
    assert_eq!(form(&sim).text("from"), "earliest");
    assert_eq!(form(&sim).text("max"), "10");
    clear(&mut sim);
    type_text(&mut sim, "3");
    let (effect, call) = first_call(&ctrl_s(&mut sim));
    assert_eq!(
        call,
        ApiCall::ReadStream(crate::tui::api::StreamRead {
            topic: "events".into(),
            partition: Some(3),
            start: crate::tui::api::StreamStart::Earliest,
            max: 10,
        })
    );
    let query = query_of(&call);
    assert!(
        query.contains(&("partition".to_owned(), "3".to_owned())),
        "{query:?}"
    );
    assert!(
        query.contains(&("from".to_owned(), "earliest".to_owned())),
        "{query:?}"
    );
    // The read moves nothing: no hold is asked for.
    assert!(
        !query.iter().any(|(k, _)| k == "visibilityTimeout"),
        "{query:?}"
    );
    sim.answer(&effect, ok(&stream_page_json(3, 40, 2)));
    let rows = mon(&sim).messages.rows;
    assert_eq!(rows.len(), 2);
    // Newest first, as the browsing shows a partition; having gone to an offset, the view is not live.
    assert_eq!(rows[0].position, Some((3, 41)));
    assert_eq!(rows[1].position, Some((3, 40)));
    assert_eq!(rows[0].group.as_deref(), Some("user-41"));
    assert!(!mon(&sim).messages.live);
    assert_eq!(mon(&sim).partition, 3);
    assert_eq!(rows[0].headers.len(), 2);
    assert!(!is_held(&rows[0], sim.m.now));
    assert_eq!(
        mon(&sim).messages.last.expect("told").1,
        "Read 2 of partition 3: the next read starts at offset 42"
    );
    // Nothing of a record is acknowledged or given back.
    assert_eq!(gate(&sim.m, Action::MsgAck), Some("gate.stream-no-ack"));
    // The next read offers to go on from there.
    sim.press('/');
    assert_eq!(form(&sim).text("partition"), "3");
    assert_eq!(form(&sim).text("from"), "42");
    let (effect, call) = first_call(&ctrl_s(&mut sim));
    assert!(query_of(&call).contains(&("offset".to_owned(), "42".to_owned())));
    sim.answer(&effect, ok(&stream_page_json(3, 42, 0)));
    assert!(mon(&sim).messages.rows.is_empty());
    assert_eq!(
        mon(&sim).messages.last.expect("told").1,
        "Nothing from there in partition 3: the next record will be at offset 42"
    );
}

/// UC: UC-CLI-044, UC-CLI-058
#[test]
fn the_read_form_of_a_stream_checks_the_partition_the_start_and_the_number() {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    sim.press('/');
    for (id, typed, error) in [
        ("partition", "6", "Partition: a whole number from 0 to 5."),
        ("partition", "", "Partition: a whole number from 0 to 5."),
        (
            "from",
            "first",
            "From: earliest, latest, an offset, an instant (2026-12-07T14:05:00Z), a date, a time (14:05) or a time ago (15m, 2h, 1d).",
        ),
        ("max", "0", "How many: a whole number from 1 to 1000."),
        ("max", "1001", "How many: a whole number from 1 to 1000."),
    ] {
        sim.code(KeyCode::Esc);
        sim.press('/');
        go_to(&mut sim, id);
        clear(&mut sim);
        type_text(&mut sim, typed);
        assert!(ctrl_s(&mut sim).is_empty(), "{id}={typed}");
        assert_eq!(form(&sim).error.as_deref(), Some(error), "{id}={typed}");
        assert_eq!(form(&sim).fields[form(&sim).focus].id, id);
    }
    sim.code(KeyCode::Esc);
    // `latest`, an offset and a moment are taken.
    let wall = sim.m.wall_ms;
    for (typed, start) in [
        ("LATEST", crate::tui::api::StreamStart::Latest),
        ("7", crate::tui::api::StreamStart::Offset(7)),
        (
            "15m",
            crate::tui::api::StreamStart::Time(crate::tui::screens::tokens::rfc3339(
                wall - 15 * 60_000,
            )),
        ),
    ] {
        sim.press('/');
        go_to(&mut sim, "from");
        clear(&mut sim);
        type_text(&mut sim, typed);
        let (effect, call) = first_call(&ctrl_s(&mut sim));
        let ApiCall::ReadStream(read) = call else {
            panic!("{call:?}")
        };
        assert_eq!(read.start, start);
        sim.answer(&effect, ok(&stream_page_json(0, 7, 0)));
    }
}

/// The page of the browsing a list of effects asks for.
fn page_of(effects: &[Effect]) -> (Effect, crate::tui::api::StreamRead) {
    effects
        .iter()
        .find_map(|e| match e {
            Effect::Call {
                call: ApiCall::StreamPage(read),
                ..
            } => Some((e.clone(), read.clone())),
            _ => None,
        })
        .expect("a page of the browsing")
}

/// The reading of the partitions a list of effects asks for, answered with `json`; what that answer asks next.
fn answer_partitions(sim: &mut Sim, effects: &[Effect], json: &str) -> Vec<Effect> {
    let asked = effects
        .iter()
        .find(|e| {
            matches!(
                e,
                Effect::Call {
                    call: ApiCall::TopicPartitions(_),
                    ..
                }
            )
        })
        .expect("the partitions are read")
        .clone();
    sim.answer(&asked, ok(json))
}

fn positions(sim: &Sim) -> Vec<(u32, u64)> {
    mon(sim)
        .messages
        .rows
        .iter()
        .filter_map(|r| r.position)
        .collect()
}

/// `x` on a stream: the partitions are read first, then the last page of partition 0, shown newest first and still.
fn on_browsed_stream() -> Sim {
    let mut sim = Sim::on_stream_messages(Lang::EnUs);
    let opened = sim.log.clone();
    let asked = answer_partitions(&mut sim, &opened, &partitions_json(None));
    let (effect, read) = page_of(&asked);
    // Partition 0 keeps offsets 0 to 100: its last page is all of it.
    assert_eq!(read.partition, Some(0));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(0));
    assert_eq!(read.max, 100);
    sim.answer(&effect, ok(&stream_page_json(0, 0, 100)));
    sim
}

/// UC: UC-CLI-047
#[test]
fn a_stream_opens_on_the_newest_records_of_a_partition_newest_first_and_does_not_follow_them() {
    let mut sim = on_browsed_stream();
    let rows = positions(&sim);
    assert_eq!(rows.len(), 100);
    assert_eq!((rows[0], rows[99]), ((0, 99), (0, 0)));
    assert_eq!(mon(&sim).messages.selected, 0);
    assert!(!mon(&sim).messages.live, "only when it is asked for");
    // The menu's "Read messages" does not ask for the form: the stream is already being read.
    assert!(sim.m.modal.is_none());
    // → goes to partition 1 (offsets 10 to 200): its last page is 100 to 199.
    let (effect, read) = page_of(&sim.code(KeyCode::Right));
    assert_eq!(read.partition, Some(1));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(100));
    assert!(
        positions(&sim).is_empty(),
        "the rows of the other partition go"
    );
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    assert_eq!(positions(&sim)[0], (1, 199));
    assert_eq!(mon(&sim).partition, 1);
}

/// UC: UC-CLI-047
#[test]
fn going_down_reads_the_older_records_until_the_first_the_partition_keeps() {
    let mut sim = on_browsed_stream();
    let (effect, _) = page_of(&sim.code(KeyCode::Right));
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    // Near the bottom, the 90 older records the partition keeps (from 10) are asked for, once.
    let mut asked = Vec::new();
    for _ in 0..95 {
        asked.extend(sim.press('j'));
    }
    let pages: Vec<_> = asked
        .iter()
        .filter(|e| {
            matches!(
                e,
                Effect::Call {
                    call: ApiCall::StreamPage(_),
                    ..
                }
            )
        })
        .collect();
    assert_eq!(pages.len(), 1, "one page at a time");
    let (effect, read) = page_of(&asked);
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(10));
    assert_eq!(read.max, 90);
    let before = mon(&sim).messages.selected;
    sim.answer(&effect, ok(&stream_page_json(1, 10, 90)));
    let rows = positions(&sim);
    assert_eq!(rows.len(), 190);
    assert_eq!(rows[189], (1, 10));
    assert_eq!(
        mon(&sim).messages.selected,
        before,
        "the cursor stays on its record"
    );
    // The first record kept is shown: nothing more is asked for.
    let mut more = Vec::new();
    for _ in 0..100 {
        more.extend(sim.press('j'));
    }
    assert!(all_calls(&more).is_empty(), "{:?}", all_calls(&more));
    // Home goes back to the newest; they are shown already, so the cursor only moves.
    assert!(all_calls(&sim.code(KeyCode::Home)).is_empty());
    assert_eq!(mon(&sim).messages.selected, 0);
}

/// UC: UC-CLI-047
#[test]
fn live_the_appended_records_come_in_on_top_and_space_pauses_and_resumes() {
    let mut sim = on_browsed_stream();
    // Space follows the end, from the newest records on.
    let (effect, _) = page_of(&sim.press(' '));
    sim.answer(&effect, ok(&stream_page_json(0, 0, 100)));
    assert!(mon(&sim).messages.live);
    // The next reading: partition 0 ends at 150, so the 50 appended come in on top and the cursor follows them.
    let ticked = sim.tick(7_000);
    let asked = answer_partitions(&mut sim, &ticked, &grown_partitions_json(None, 50));
    let (effect, read) = page_of(&asked);
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(100));
    sim.answer(&effect, ok(&stream_page_json(0, 100, 50)));
    assert_eq!(positions(&sim)[0], (0, 149));
    assert_eq!(positions(&sim).len(), 150);
    assert_eq!(mon(&sim).messages.selected, 0);
    // Away from the top, the cursor stays on its record while the new ones come in above.
    for _ in 0..3 {
        sim.press('j');
    }
    let on = positions(&sim)[3];
    let ticked = sim.tick(13_000);
    let asked = answer_partitions(&mut sim, &ticked, &grown_partitions_json(None, 60));
    let (effect, _) = page_of(&asked);
    sim.answer(&effect, ok(&stream_page_json(0, 150, 10)));
    let msgs = mon(&sim).messages;
    assert_eq!(msgs.rows[msgs.selected].position, Some(on));
    // Space pauses: a reading that shows more asks for nothing.
    sim.press(' ');
    assert!(!mon(&sim).messages.live);
    let ticked = sim.tick(19_000);
    let asked = answer_partitions(&mut sim, &ticked, &grown_partitions_json(None, 80));
    assert!(all_calls(&asked).is_empty(), "{:?}", all_calls(&asked));
    // Space again goes back to the newest (the end is now 180), live.
    let (effect, read) = page_of(&sim.press(' '));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(80));
    sim.answer(&effect, ok(&stream_page_json(0, 80, 100)));
    assert_eq!(positions(&sim)[0], (0, 179));
    assert!(mon(&sim).messages.live);
}

/// UC: UC-CLI-047
#[test]
fn enter_on_a_partition_reads_its_records() {
    let mut sim = Sim::on_stream_partitions(Lang::EnUs, None);
    sim.press('j');
    let (_, read) = page_of(&sim.code(KeyCode::Enter));
    assert_eq!(mon(&sim).tab, TopicTab::Messages);
    // Partition 1 keeps 10 to 200.
    assert_eq!(read.partition, Some(1));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(100));
}

/// UC: UC-CLI-047
#[test]
fn end_reads_the_oldest_records_and_a_page_that_failed_is_told() {
    let mut sim = on_browsed_stream();
    let (effect, _) = page_of(&sim.code(KeyCode::Right));
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    // End: the oldest the partition keeps, with the cursor on the oldest; the view no longer follows the end.
    let (effect, read) = page_of(&sim.code(KeyCode::End));
    assert_eq!(read.start, crate::tui::api::StreamStart::Earliest);
    sim.answer(&effect, ok(&stream_page_json(1, 10, 100)));
    let rows = positions(&sim);
    assert_eq!(mon(&sim).messages.selected, rows.len() - 1);
    assert_eq!(rows[rows.len() - 1], (1, 10));
    assert!(!mon(&sim).messages.live);
    // A page that fails is a line; the rows stay.
    let mut asked = Vec::new();
    for _ in 0..95 {
        asked.extend(sim.press('k'));
    }
    let (effect, read) = page_of(&asked);
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(110));
    sim.answer(&effect, offline());
    assert_eq!(positions(&sim).len(), 100);
    assert!(mon(&sim)
        .messages
        .last
        .expect("told")
        .1
        .starts_with("Could not read the next page"));
}

/// UC: UC-CLI-047
#[test]
fn r_in_a_stream_reads_the_partition_again_from_the_newest_and_slash_goes_to_an_offset() {
    let mut sim = on_browsed_stream();
    for _ in 0..3 {
        sim.press('j');
    }
    // `r` asks for no form: the partition is read again from its newest records, and still not followed.
    let (_, read) = page_of(&sim.press('r'));
    assert!(sim.m.modal.is_none());
    assert_eq!(read.partition, Some(0));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(0));
    assert!(!mon(&sim).messages.live);
    // `/` opens the form to go to an offset.
    sim.press('/');
    assert!(matches!(form(&sim).purpose, Purpose::StreamRead { .. }));
    // A queue is not read from an offset.
    let mut queue = Sim::on_topic_messages(Lang::EnUs);
    assert!(all_calls(&queue.press('/')).is_empty());
    assert!(queue.m.modal.is_none());
    assert_eq!(
        gate(&queue.m, Action::MsgSeek),
        Some("gate.seek-stream-only")
    );
}

/// The line under the table: what the last action said.
fn last_line(sim: &Sim) -> String {
    mon(sim)
        .messages
        .last
        .map(|(_, text)| text)
        .unwrap_or_default()
}

/// UC: UC-CLI-056
#[test]
fn a_record_shows_when_it_was_published_and_a_group_marks_what_it_has_not_processed() {
    let mut sim = on_browsed_stream();
    let rows = mon(&sim).messages.rows;
    // The time of a record is when it was published, not when it was read (D344).
    assert_eq!(
        rows[0].published,
        crate::tui::i18n::parse_instant("2026-10-16T10:00:00.000Z")
    );
    // `c` shows the groups one after the other, by name: audit, billing, late, then none (D345).
    sim.press('c');
    assert_eq!(group_at(&mon(&sim)), Some(("audit", 100, 0)));
    sim.press('c');
    assert_eq!(mon(&sim).messages.group.as_deref(), Some("billing"));
    // In partition 0 billing committed 93: the records from 93 on are the 7 it has not processed.
    assert_eq!(group_at(&mon(&sim)), Some(("billing", 93, 7)));
    assert!(last_line(&sim).starts_with("Group of reference: billing."));
    // Nothing is read as the group: the key asks for nothing.
    assert!(all_calls(&sim.press('c')).is_empty());
    assert_eq!(group_at(&mon(&sim)), Some(("late", 40, 60)));
    // In partition 1 the group late has no offset.
    let (effect, _) = page_of(&sim.code(KeyCode::Right));
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    assert_eq!(group_at(&mon(&sim)), None);
    assert_eq!(mon(&sim).messages.group.as_deref(), Some("late"));
    sim.press('c');
    assert_eq!(mon(&sim).messages.group, None);
    assert_eq!(last_line(&sim), "No group of reference.");
    // A queue has no groups with offsets.
    let queue = Sim::on_topic_messages(Lang::EnUs);
    assert_eq!(
        gate(&queue.m, Action::MsgGroup),
        Some("gate.groups-stream-only")
    );
}

/// Empties the text of the Input modal.
fn clear_input(sim: &mut Sim) {
    for _ in 0..20 {
        sim.code(KeyCode::Backspace);
    }
}

/// UC: UC-CLI-057
#[test]
fn f_filters_a_stream_to_the_records_with_the_text_and_reads_the_older_ones() {
    let mut sim = on_browsed_stream();
    sim.press('f');
    assert!(matches!(
        &sim.m.modal,
        Some(Modal::Input(input)) if input.purpose == InputPurpose::MessageFind
    ));
    type_text(&mut sim, "USER-42");
    // Partition 0 keeps nothing older than the rows: nothing more is read.
    assert!(all_calls(&sim.code(KeyCode::Enter)).is_empty());
    // In any case, only the records with the text, and the view no longer follows the end.
    assert_eq!(positions(&sim), [(0, 42)]);
    assert!(!mon(&sim).messages.live);
    assert_eq!(
        last_line(&sim),
        "Filter USER-42: 1 found in 100 records read, down to the first one kept. Esc clears the filter."
    );
    // `n` reads further back, but there is nothing older.
    assert!(all_calls(&sim.press('n')).is_empty());
    // A header value is found too. Another text starts over on the newest records.
    sim.press('f');
    clear_input(&mut sim);
    type_text(&mut sim, "t-7");
    let (effect, read) = page_of(&sim.code(KeyCode::Enter));
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(0));
    sim.answer(&effect, ok(&stream_page_json(0, 0, 100)));
    let rows = positions(&sim);
    assert_eq!(rows.len(), 11, "t-7 and t-70 to t-79: {rows:?}");
    assert_eq!((rows[0], rows[10]), ((0, 79), (0, 7)));
    sim.press('f');
    clear_input(&mut sim);
    type_text(&mut sim, "user-17");
    let (effect, _) = page_of(&sim.code(KeyCode::Enter));
    sim.answer(&effect, ok(&stream_page_json(0, 0, 100)));
    assert_eq!(positions(&sim), [(0, 17)]);
    // Partition 1 (100 to 199, kept from 10) under the same filter: few rows, so the older page is read by itself.
    let (effect, _) = page_of(&sim.code(KeyCode::Right));
    let asked = sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    let expected: Vec<(u32, u64)> = (170..180).rev().map(|o| (1, o)).collect();
    assert_eq!(positions(&sim), expected);
    let (effect, read) = page_of(&asked);
    assert_eq!(read.start, crate::tui::api::StreamStart::Offset(10));
    assert_eq!(
        last_line(&sim),
        "Filter user-17: 10 found in 100 records read; reading older ones…"
    );
    sim.answer(&effect, ok(&stream_page_json(1, 10, 90)));
    let rows = positions(&sim);
    assert_eq!(rows.len(), 11, "{rows:?}");
    assert_eq!((rows[9], rows[10]), ((1, 170), (1, 17)));
    assert_eq!(
        last_line(&sim),
        "Filter user-17: 11 found in 190 records read, down to the first one kept. Esc clears the filter."
    );
    // An empty text clears the filter: every record again, from the newest.
    sim.press('f');
    clear_input(&mut sim);
    let (effect, _) = page_of(&sim.code(KeyCode::Enter));
    assert_eq!(mon(&sim).messages.find, None);
    assert!(!mon(&sim).messages.live);
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    assert_eq!(positions(&sim).len(), 100);
    // Esc clears a filter and keeps the dialog open; the next Esc closes it.
    sim.press('f');
    type_text(&mut sim, "user-17");
    let (effect, _) = page_of(&sim.code(KeyCode::Enter));
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    let (effect, _) = page_of(&sim.code(KeyCode::Esc));
    assert_eq!(mon(&sim).messages.find, None);
    assert_eq!(last_line(&sim), "Search ended.");
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    sim.press('f');
    type_text(&mut sim, "user-17");
    let (effect, _) = page_of(&sim.code(KeyCode::Enter));
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    // Space ends the filter too, and follows the newest records.
    let (effect, _) = page_of(&sim.code(KeyCode::Char(' ')));
    assert_eq!(mon(&sim).messages.find, None);
    assert!(mon(&sim).messages.live);
    sim.answer(&effect, ok(&stream_page_json(1, 100, 100)));
    assert_eq!(positions(&sim).len(), 100);
    sim.press('n');
    assert_eq!(notice(&sim), "Nothing is being looked for: f finds a text.");
}

/// UC: UC-CLI-057
#[test]
fn f_in_a_queue_goes_to_the_next_row_with_the_text() {
    let mut sim = on_browsed_stream();
    // The rows of a queue are not filtered: messages it holds stay in the list, and the search goes from row to row.
    if let Some(mon) = &mut sim.m.topics.monitor {
        mon.kind = TopicKind::Queue;
    }
    sim.press('f');
    type_text(&mut sim, "USER-4");
    sim.code(KeyCode::Enter);
    // From the row under the cursor down: user-49 (row 50) is the first.
    assert_eq!(positions(&sim).len(), 100);
    assert_eq!(mon(&sim).messages.selected, 50);
    assert_eq!(last_line(&sim), "Found USER-4: n finds the next one");
    sim.press('n');
    assert_eq!(mon(&sim).messages.selected, 51);
    // An empty text ends the search.
    sim.press('f');
    clear_input(&mut sim);
    sim.code(KeyCode::Enter);
    assert_eq!(mon(&sim).messages.find, None);
}

/// UC: UC-CLI-058
#[test]
fn slash_goes_to_the_partition_of_a_key_and_to_a_moment() {
    let mut sim = on_browsed_stream();
    sim.press('/');
    let ids: Vec<&str> = form(&sim).fields.iter().map(|f| f.id).collect();
    assert_eq!(ids, ["partition", "key", "from", "max"]);
    // A key chooses its partition over the one typed (murmur2, as the server does).
    go_to(&mut sim, "key");
    type_text(&mut sim, "user-42");
    go_to(&mut sim, "from");
    clear(&mut sim);
    type_text(&mut sim, "earliest");
    let (effect, call) = first_call(&ctrl_s(&mut sim));
    let ApiCall::ReadStream(read) = call else {
        panic!("{call:?}")
    };
    let partition = taba_client::stream::partition_of(b"user-42", 6);
    assert_eq!(read.partition, Some(partition));
    // The cursor goes to the newest record of the key.
    sim.answer(&effect, ok(&stream_page_json(partition, 40, 5)));
    let selected = mon(&sim).messages.selected;
    assert_eq!(
        mon(&sim).messages.rows[selected].position,
        Some((partition, 42))
    );
    assert_eq!(mon(&sim).partition, partition as usize);
    // A moment: the read starts at the first record published from it, and the cursor is on that record.
    sim.press('/');
    go_to(&mut sim, "from");
    clear(&mut sim);
    type_text(&mut sim, "2026-10-16T10:00:00Z");
    let (effect, call) = first_call(&ctrl_s(&mut sim));
    assert!(
        query_of(&call).contains(&("from".to_owned(), "2026-10-16T10:00:00Z".to_owned())),
        "{call:?}"
    );
    sim.answer(&effect, ok(&stream_page_json(partition, 30, 10)));
    let selected = mon(&sim).messages.selected;
    assert_eq!(
        mon(&sim).messages.rows[selected].position,
        Some((partition, 30))
    );
}

/// UC: UC-CLI-058
#[test]
fn a_moment_is_an_instant_a_date_a_time_of_today_or_a_time_ago() {
    // 2026-12-07 12:00:00 UTC.
    let wall = crate::tui::i18n::parse_instant("2026-12-07T12:00:00Z").expect("instant");
    for (typed, expected) in [
        ("2026-12-07T10:00:00-03:00", Some("2026-12-07T13:00:00Z")),
        ("2026-12-01", Some("2026-12-01T00:00:00Z")),
        ("14:05", Some("2026-12-07T14:05:00Z")),
        ("15m", Some("2026-12-07T11:45:00Z")),
        ("-2h", Some("2026-12-07T10:00:00Z")),
        ("1d", Some("2026-12-06T12:00:00Z")),
        ("30s", Some("2026-12-07T11:59:30Z")),
        ("first", None),
        ("2x", None),
    ] {
        assert_eq!(instant_of(typed, wall).as_deref(), expected, "{typed}");
    }
}

/// UC: UC-CLI-059
#[test]
fn r_moves_a_group_after_its_name_is_typed() {
    let mut sim = on_browsed_stream();
    sim.press('c');
    sim.press('c');
    // The cursor on offset 50 (row 49): the form offers the group of reference and that offset.
    for _ in 0..49 {
        sim.press('j');
    }
    sim.press('R');
    assert!(matches!(
        form(&sim).purpose,
        Purpose::ResetOffsets { partition: 0, .. }
    ));
    assert_eq!(form(&sim).text("group"), "billing");
    assert_eq!(form(&sim).text("to"), "50");
    // The form only asks for the confirmation: nothing is sent yet.
    assert!(all_calls(&ctrl_s(&mut sim)).is_empty());
    let Some(Modal::Confirm(confirm)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert_eq!(
        confirm.pending,
        Pending::ResetOffsets(
            "events".into(),
            "billing".into(),
            ResetTarget::Offset(0, 50)
        )
    );
    assert_eq!(
        confirm.typed.as_ref().map(|t| t.expected.as_str()),
        Some("billing")
    );
    // Enter does nothing until the name is typed.
    assert!(all_calls(&sim.code(KeyCode::Enter)).is_empty());
    type_text(&mut sim, "billing");
    let (effect, call) = first_call(&sim.code(KeyCode::Enter));
    let route = call.to_call();
    assert_eq!(
        (route.method, route.path.as_str()),
        ("PUT", "/topics/events/offsets")
    );
    assert_eq!(
        String::from_utf8(route.body).expect("text"),
        r#"{"consumerGroup":"billing","offsets":{"0":50}}"#
    );
    // The reply says where the group is, and the partitions are read again to show it.
    let after = sim.answer(&effect, ok(r#"{"offsets":{"0":50}}"#));
    assert_eq!(last_line(&sim), "Group billing moved: p0→50");
    assert!(all_calls(&after).contains(&ApiCall::TopicPartitions("events".into())));
    // The other targets: the whole stream to a moment, earliest or latest; the form checks what is typed.
    let wall = sim.m.wall_ms;
    for (typed, target) in [
        ("latest", ResetTarget::Latest),
        ("EARLIEST", ResetTarget::Earliest),
        (
            "1h",
            ResetTarget::Time(crate::tui::screens::tokens::rfc3339(wall - 3_600_000)),
        ),
    ] {
        sim.press('R');
        go_to(&mut sim, "to");
        clear(&mut sim);
        type_text(&mut sim, typed);
        ctrl_s(&mut sim);
        let Some(Modal::Confirm(confirm)) = &sim.m.modal else {
            panic!("{typed}: {:?}", sim.m.modal)
        };
        assert_eq!(
            confirm.pending,
            Pending::ResetOffsets("events".into(), "billing".into(), target)
        );
        sim.code(KeyCode::Esc);
    }
    sim.press('R');
    go_to(&mut sim, "to");
    clear(&mut sim);
    type_text(&mut sim, "soon");
    ctrl_s(&mut sim);
    assert_eq!(
        form(&sim).error.as_deref(),
        Some("To: earliest, latest, an offset, an instant, a date, a time (14:05) or a time ago (15m, 2h, 1d).")
    );
    sim.code(KeyCode::Esc);
    sim.press('R');
    clear(&mut sim);
    ctrl_s(&mut sim);
    assert_eq!(
        form(&sim).error.as_deref(),
        Some("Type the consumer group.")
    );
    sim.code(KeyCode::Esc);
    // Moving a group needs manage; a queue has no groups to move.
    sim.m.me.data = Some(Me {
        auth_enabled: true,
        root: false,
        name: Some("reader".into()),
        permissions: vec!["consume".into()],
    });
    assert_eq!(
        gate(&sim.m, Action::MsgReset),
        Some("gate.need-manage-reset")
    );
    let queue = Sim::on_topic_messages(Lang::EnUs);
    assert_eq!(
        gate(&queue.m, Action::MsgReset),
        Some("gate.groups-stream-only")
    );
}
