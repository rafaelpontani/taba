use ratatui::crossterm::event::KeyCode;

use super::*;
use crate::tui::i18n::Lang;
use crate::tui::msg::Msg;
use crate::tui::testing::*;

const COMMITTED: &str =
    r#"{"id":"x","status":"committed","results":[{"topic":"invoices","id":"01a1-n1"}]}"#;

fn calls(effects: &[Effect]) -> Vec<ApiCall> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Call { call, .. } => Some(call.clone()),
            _ => None,
        })
        .collect()
}

fn notice(sim: &Sim) -> String {
    let notice = sim.m.notice.as_ref();
    notice.map(|n| n.text.clone()).unwrap_or_default()
}

fn the_draft(sim: &Sim) -> &Draft {
    draft(&sim.m).expect("a transaction is open")
}

fn shown(sim: &Sim) -> &Detail {
    match &sim.m.modal {
        Some(Modal::TransactionDetail(detail)) => detail,
        other => panic!("{other:?}"),
    }
}

/// `T` and `Enter`: the one call it makes.
fn send(sim: &mut Sim) -> Effect {
    sim.press('T');
    repeat(sim)
}

fn repeat(sim: &mut Sim) -> Effect {
    let effects = sim.code(KeyCode::Enter);
    assert_eq!(calls(&effects).len(), 1, "{effects:?}");
    effects[0].clone()
}

fn sent(effect: &Effect) -> (String, String) {
    match effect {
        Effect::Call {
            call: ApiCall::TransactionCommit(id, body),
            ..
        } => (id.clone(), body.clone()),
        other => panic!("{other:?}"),
    }
}

/// UC: UC-CLI-061
#[test]
fn t_begins_a_transaction_on_any_tab_and_nothing_is_sent() {
    let mut sim = Sim::root_with_status(Lang::EnUs);
    for tab in ['1', '2', '3', '4', '5', '6'] {
        sim.press(tab);
        assert!(calls(&sim.press('T')).is_empty());
        assert_eq!(sim.m.modal, Some(Modal::Transaction), "tab {tab}");
        assert!(the_draft(&sim).is_empty());
        // There is nothing to commit yet, and it says so.
        assert!(calls(&sim.code(KeyCode::Enter)).is_empty());
        assert!(notice(&sim).contains("empty"), "{}", notice(&sim));
        // `Esc` keeps it open; `d` ends an empty one at once.
        sim.code(KeyCode::Esc);
        assert!(draft(&sim.m).is_some());
        sim.press('T');
        assert!(calls(&sim.press('d')).is_empty());
        assert!(draft(&sim.m).is_none() && sim.m.modal.is_none());
    }
}

/// UC: UC-CLI-061
#[test]
fn a_transaction_with_something_asks_before_it_is_thrown_away() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    sim.press('T');
    sim.press('d');
    assert!(matches!(sim.m.modal, Some(Modal::Confirm(_))));
    sim.code(KeyCode::Esc);
    assert_eq!(the_draft(&sim).len(), 3);
    sim.press('T');
    sim.press('d');
    // The safe button has the focus: the other one has to be chosen.
    sim.code(KeyCode::Tab);
    let effects = sim.code(KeyCode::Enter);
    assert!(draft(&sim.m).is_none());
    assert!(calls(&effects).is_empty(), "nothing is called");
}

/// UC: UC-CLI-061
#[test]
fn a_token_that_neither_publishes_nor_consumes_cannot_begin_one() {
    let mut sim = Sim::new(Lang::EnUs);
    let effects = sim.tick(0);
    let me = me_plain().replace("\"publish\"", "\"create\"");
    sim.answer(&effects[0], ok(&me));
    sim.press('T');
    assert!(draft(&sim.m).is_none());
    assert!(notice(&sim).contains("publish"), "{}", notice(&sim));
}

/// UC: UC-CLI-062
#[test]
fn the_keys_of_the_messages_wait_in_the_transaction_and_the_same_key_takes_out() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('T');
    sim.code(KeyCode::Esc);
    sim.press('r');
    sim.code(KeyCode::Enter);
    let effects = sim.code(KeyCode::Enter);
    assert_eq!(
        calls(&effects),
        [ApiCall::Receive("orders".to_owned(), HOLD_SECS, 10)],
        "there is time to put it together"
    );
    sim.answer(&effects[0], ok(&messages_json(4)));

    let fate = |sim: &Sim, n: u32| fate_of(&sim.m, "orders", &format!("01a1-m{n}"));
    assert!(calls(&sim.press('a')).is_empty(), "nothing is sent");
    assert_eq!(fate(&sim, 1), Some(Fate::Ack));
    sim.press('v');
    assert_eq!(fate(&sim, 1), Some(Fate::Release), "the last one counts");
    sim.press('D');
    assert_eq!(fate(&sim, 1), Some(Fate::DeadLetter));
    sim.press('D');
    assert_eq!(fate(&sim, 1), None, "the same key takes it out");
    sim.press('D');
    // `A` takes the ones that were not decided yet, and leaves the others.
    assert!(calls(&sim.press('A')).is_empty());
    assert_eq!(fate(&sim, 1), Some(Fate::DeadLetter));
    assert_eq!(the_draft(&sim).count(Fate::Ack), 3);
}

/// UC: UC-CLI-062
#[test]
fn without_a_transaction_the_keys_do_what_they_always_did() {
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('r');
    sim.code(KeyCode::Enter);
    let effects = sim.code(KeyCode::Enter);
    assert_eq!(
        calls(&effects),
        [ApiCall::Receive("orders".to_owned(), 30, 10)]
    );
    sim.answer(&effects[0], ok(&messages_json(2)));
    assert!(calls(&sim.press('D')).is_empty());
    assert!(notice(&sim).contains('T'), "it says how: {}", notice(&sim));
    let effects = sim.press('a');
    assert!(matches!(calls(&effects)[..], [ApiCall::Ack(..)]));
    sim.answer(&effects[0], ok("{}"));
    sim.press('p');
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    assert!(editor.fields.iter().all(|f| f.id != "transaction"));
}

/// UC: UC-CLI-063
#[test]
fn a_publication_waits_in_the_transaction_unless_its_box_is_cleared() {
    use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
    let ctrl_s = || Msg::Key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
    let mut sim = Sim::on_topic_messages(Lang::EnUs);
    sim.press('T');
    sim.code(KeyCode::Esc);
    sim.press('p');
    sim.press('7');
    assert!(calls(&sim.send(ctrl_s())).is_empty(), "nobody sees it yet");
    assert!(sim.m.modal.is_none());
    assert_eq!(the_draft(&sim).publish.len(), 1);
    assert_eq!(the_draft(&sim).publish[0].topic, "orders");

    sim.press('p');
    sim.press('8');
    let Some(Modal::Editor(editor)) = &sim.m.modal else {
        panic!("{:?}", sim.m.modal)
    };
    let steps = editor.fields.iter().position(|f| f.id == "transaction");
    for _ in 0..steps.expect("the box") {
        sim.code(KeyCode::Tab);
    }
    sim.press(' ');
    let asked = calls(&sim.send(ctrl_s()));
    assert!(matches!(asked[..], [ApiCall::Publish(_)]), "{asked:?}");
    assert_eq!(the_draft(&sim).publish.len(), 1);
}

/// UC: UC-CLI-064
#[test]
fn the_commit_is_one_call_and_then_the_messages_are_settled_and_its_result_is_shown() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let id = the_draft(&sim).id.clone();
    let call = send(&mut sim);
    let (sent_id, body) = sent(&call);
    assert_eq!(sent_id, id);
    assert_eq!(
        body,
        format!(
            r#"{{"id":"{id}","settle":[{{"topic":"orders","id":"01a1-m1","receiptToken":"rt-1","action":"ack"}},{{"topic":"orders","id":"01a1-m2","receiptToken":"rt-2","action":"release"}}],"publish":[{{"topic":"invoices","body":"{}","bodyEncoding":"base64","contentType":"application/json"}}]}}"#,
            taba_client::base64::encode(br#"{"invoice":1}"#)
        )
    );
    // While it is on its way nothing of it changes.
    assert!(calls(&sim.code(KeyCode::Enter)).is_empty());
    sim.code(KeyCode::Delete);
    assert_eq!(the_draft(&sim).len(), 3);

    sim.answer(&call, ok(&COMMITTED.replace("\"x\"", &format!("\"{id}\""))));
    assert!(draft(&sim.m).is_none());
    let detail = shown(&sim);
    assert_eq!(detail.id, id);
    let outcome = detail.outcome.as_ref().unwrap();
    assert_eq!(outcome.status, TxnStatus::Committed);
    assert_eq!(outcome.results[0].id.as_deref(), Some("01a1-n1"));
    let messages = &sim.m.topics.monitor.as_ref().unwrap().messages;
    assert_eq!(messages.last, None, "nothing waits for the commit any more");
    let rows = &messages.rows;
    let state: Vec<(bool, bool)> = rows
        .iter()
        .map(|r| (r.acked, r.held_until.is_some()))
        .collect();
    assert_eq!(
        state,
        [(true, false), (false, false), (false, true), (false, true)],
        "only the ones of the transaction changed"
    );
}

/// UC: UC-CLI-064
#[test]
fn an_answer_does_not_take_away_what_was_opened_meanwhile() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    sim.code(KeyCode::Esc);
    sim.press('?');
    let help = sim.m.modal.clone();
    assert!(help.is_some());
    sim.answer(&call, ok(COMMITTED));
    assert_eq!(sim.m.modal, help);
    assert!(draft(&sim.m).is_none());
    assert!(!notice(&sim).is_empty());
}

/// UC: UC-CLI-065
#[test]
fn an_aborted_one_stays_open_with_the_item_marked_to_be_fixed_and_sent_as_another() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    let (first, _) = sent(&call);
    sim.tick(2_000);
    sim.answer(
        &call,
        fail(
            409,
            "transaction.aborted",
            r#"{"code":"transaction.aborted","message":"aborted","details":[{"field":"settle[1]","code":"receipt.invalid","message":"the receipt is no longer valid"}]}"#,
        ),
    );
    assert_eq!(sim.m.modal, Some(Modal::Transaction));
    let kept = the_draft(&sim);
    assert_eq!((kept.len(), kept.phase), (3, Phase::Editing));
    assert_eq!((kept.wrong, kept.selected), (Some(1), 1));
    let error = kept.error.clone().unwrap();
    assert!(error.contains("no longer valid"), "{error}");
    assert_ne!(kept.id, first, "that id is answered for");
    let mine = &sim.m.transactions.mine[0];
    assert_eq!(mine.info.id, first);
    assert_eq!(mine.info.status, TxnStatus::Aborted);
    assert_eq!(mine.info.reason.as_deref(), Some("receipt.invalid"));

    // The cursor is on it: `Del` takes it out, and the rest goes.
    sim.code(KeyCode::Delete);
    let (second, body) = sent(&repeat(&mut sim));
    assert_ne!(second, first);
    assert!(!body.contains("01a1-m2") && body.contains("01a1-m1"));
}

/// UC: UC-CLI-065
#[test]
fn a_refused_one_was_never_a_transaction() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    sim.answer(&call, fail(404, "topic.not-found", "{}"));
    assert_eq!(the_draft(&sim).phase, Phase::Editing);
    assert!(the_draft(&sim).error.is_some());
    assert!(sim.m.transactions.mine.is_empty());
}

/// UC: UC-CLI-066
#[test]
fn with_no_answer_only_the_same_id_is_repeated_until_it_is_decided() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    let first = sent(&call);
    sim.answer(&call, offline());
    assert_eq!(the_draft(&sim).phase, Phase::Unknown);
    // Nothing of it can change now, here or in the messages.
    sim.code(KeyCode::Delete);
    sim.code(KeyCode::Esc);
    sim.press('a');
    assert_eq!(the_draft(&sim).len(), 3);
    assert!(notice(&sim).contains("already sent"), "{}", notice(&sim));

    let call = send(&mut sim);
    assert_eq!(sent(&call), first);
    // An error that does not decide it does not free it either.
    sim.answer(&call, fail(429, "rate-limit.exceeded", "{}"));
    assert_eq!(the_draft(&sim).phase, Phase::Unknown);
    let call = repeat(&mut sim);
    assert_eq!(sent(&call), first);
    sim.answer(&call, ok(COMMITTED));
    assert!(draft(&sim.m).is_none());
}

/// UC: UC-CLI-066
#[test]
fn one_still_being_applied_is_asked_about_until_it_ends() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    let (id, _) = sent(&call);
    let answer = |status: &str| format!(r#"{{"id":"{id}","status":"{status}","results":[]}}"#);
    sim.answer(&call, ok(&answer("committing")));
    let asks = |effects: Vec<Effect>| {
        let about = ApiCall::Transaction(id.clone());
        effects
            .into_iter()
            .find(|e| calls(std::slice::from_ref(e)) == [about.clone()])
    };
    let ask = asks(sim.tick(2_000)).expect("it is asked about");
    sim.answer(&ask, ok(&answer("committing")));
    assert!(asks(sim.tick(2_500)).is_none(), "once a second");
    let ask = asks(sim.tick(3_100)).expect("again");
    sim.answer(&ask, ok(&answer("committed")));
    let status = shown(&sim).outcome.as_ref().unwrap().status;
    assert_eq!(status, TxnStatus::Committed, "the open window follows");
    assert!(asks(sim.tick(10_000)).is_none(), "it ended");
}

/// UC: UC-CLI-067
#[test]
fn e_holds_every_message_of_the_transaction_for_longer() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    sim.tick(60_000);
    sim.press('T');
    let effects: Vec<Effect> = sim.press('e');
    let held = |id: &str, receipt: &str| {
        ApiCall::Visibility("orders".into(), id.into(), receipt.into(), HOLD_SECS)
    };
    assert_eq!(
        calls(&effects),
        [held("01a1-m1", "rt-1"), held("01a1-m2", "rt-2")]
    );
    sim.answer(&effects[0], ok("{}"));
    sim.answer(&effects[1], fail(409, "receipt.invalid", "{}"));
    let settle = &the_draft(&sim).settle;
    assert_eq!(settle[0].held_until, 180_000);
    assert_eq!(settle[1].held_until, 0, "it is no longer held");
}

/// UC: UC-CLI-068
#[test]
fn the_tab_lists_the_transactions_of_the_cluster_and_opens_one() {
    let mut sim = Sim::on_transactions(Lang::EnUs);
    let ids: Vec<String> = rows(&sim.m).into_iter().map(|(i, _)| i.id).collect();
    assert_eq!(ids[0], "payments-1", "what is in progress is on top");
    assert!(ids[1].ends_with("c1") && ids[3].ends_with("c3"), "{ids:?}");
    // The two nodes together.
    assert_eq!(sim.m.transactions.totals(), Some((2360.0, 50.0)));
    assert!(sim.m.transactions.committed.is_some());

    // A Kafka one has nothing more to read.
    assert!(calls(&sim.code(KeyCode::Enter)).is_empty());
    assert_eq!(shown(&sim).id, "payments-1");
    sim.code(KeyCode::Esc);
    sim.press('j');
    let effects = sim.code(KeyCode::Enter);
    assert_eq!(calls(&effects), [ApiCall::Transaction(ids[1].clone())]);
    sim.answer(
        &effects[0],
        ok(&format!(
            r#"{{"id":"{}","status":"committed","results":[{{"topic":"events","partition":2,"offset":7}},{{"topic":"fanout","deliveries":[{{"topic":"orders","id":"a"}}]}}]}}"#,
            ids[1]
        )),
    );
    let results = &shown(&sim).outcome.as_ref().unwrap().results;
    assert_eq!(results[0].place, Some((2, 7)));
    assert_eq!(results[1].deliveries, Some(vec!["orders".to_owned()]));

    // It is read only while the tab is open.
    sim.code(KeyCode::Esc);
    sim.press('4');
    assert!(!sim.poll(60_000).contains(&ApiCall::Transactions));
}

/// UC: UC-CLI-068
#[test]
fn slash_opens_one_by_its_id() {
    let mut sim = Sim::on_transactions(Lang::EnUs);
    sim.press('/');
    for c in "abc".chars() {
        sim.press(c);
    }
    let effects = sim.code(KeyCode::Enter);
    assert_eq!(calls(&effects), [ApiCall::Transaction("abc".to_owned())]);
    sim.answer(&effects[0], fail(404, "transaction.not-found", "{}"));
    let fail = shown(&sim).fail.as_ref().unwrap();
    assert_eq!(fail.code, "transaction.not-found");
}

/// UC: UC-CLI-068
#[test]
fn without_admin_the_tab_has_the_ones_of_this_session() {
    let mut sim = Sim::plain_with_nodes(Lang::EnUs);
    sim.press('6');
    let asked = sim.poll(1_000);
    assert!(!asked.contains(&ApiCall::Transactions), "{asked:?}");
    sim.press('T');
    add_publication(&mut sim.m, invoice());
    let call = repeat(&mut sim);
    let (id, _) = sent(&call);
    sim.answer(&call, ok(&COMMITTED.replace("\"x\"", &format!("\"{id}\""))));
    let rows = rows(&sim.m);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].0.id.as_str(), rows[0].1), (id.as_str(), true));
}

/// UC: UC-CLI-061
#[test]
fn another_profile_starts_without_the_transaction() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    sim.m
        .reconnect("other".to_owned(), "https://other:8080".to_owned());
    assert!(draft(&sim.m).is_none());
}

/// UC: UC-CLI-064
#[test]
fn a_new_id_is_a_guid_v7_of_the_moment() {
    let (a, b) = (random_id(1_792_065_600_000), random_id(1_792_065_600_000));
    assert_ne!(a, b);
    let parts: Vec<usize> = a.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12]);
    let time = u64::from_str_radix(&a.replace('-', "")[..12], 16).unwrap();
    assert_eq!(time, 1_792_065_600_000);
    assert!(a[14..].starts_with('7'));
    assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"), "{a}");
}

/// UC: UC-CLI-072
#[test]
fn an_opened_transaction_shows_its_items_and_marks_the_one_that_aborted_it() {
    let mut sim = Sim::on_transactions(Lang::EnUs);
    sim.press('j');
    let effects = sim.code(KeyCode::Enter);
    let id = shown(&sim).id.clone();
    sim.answer(
        &effects[0],
        ok(&format!(
            r#"{{"id":"{id}","status":"aborted","results":[],"reason":{{"item":"settle[1]","code":"message.stale-receipt","message":"stale"}},"settle":[{{"topic":"orders","id":"m-1","action":"ack"}},{{"topic":"orders","id":"m-2","action":"release"}}],"publish":[{{"topic":"invoices"}}],"offsets":[{{"topic":"clicks","partition":3,"consumerGroup":"billing","offset":12}}]}}"#
        )),
    );
    let outcome = shown(&sim).outcome.clone().unwrap();
    assert_eq!(outcome.count(), 4);
    let screen = screen_text(&sim.m, 120, 40);
    for text in ["m-1", "m-2", "invoices", "billing · clicks", "offset 12"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    let marked: Vec<&str> = screen.lines().filter(|l| l.contains("✖")).collect();
    assert!(marked.iter().any(|l| l.contains("m-2")), "{screen}");
    assert!(!marked.iter().any(|l| l.contains("m-1")), "{screen}");
    // The arrows go through the items and stop at the last one.
    sim.code(KeyCode::Down);
    assert_eq!(shown(&sim).selected, 1);
    sim.code(KeyCode::End);
    sim.code(KeyCode::Down);
    assert_eq!(shown(&sim).selected, 3);
    sim.code(KeyCode::Esc);
    assert!(sim.m.modal.is_none());
}

/// UC: UC-CLI-072
#[test]
fn one_of_this_session_also_shows_what_its_messages_say() {
    let mut sim = Sim::with_transaction(Lang::EnUs);
    let call = send(&mut sim);
    let (id, _) = sent(&call);
    sim.answer(&call, ok(&COMMITTED.replace("\"x\"", &format!("\"{id}\""))));
    let items = shown(&sim).outcome.as_ref().unwrap().items.clone().unwrap();
    assert_eq!(items.settle.len(), 2);
    assert_eq!(items.settle[1].action, "release");
    let mine = &sim.m.transactions.mine[0];
    assert!(mine.settled[0].contains("order"), "{:?}", mine.settled);
    let screen = screen_text(&sim.m, 120, 40);
    assert!(screen.contains(&mine.published[0][..8]), "{screen}");
}

/// Whether the list was read at this instant; the reading is answered.
fn list_read(sim: &mut Sim, now: u64) -> bool {
    let asked = sim.tick(now).into_iter().find(|e| {
        matches!(
            e,
            Effect::Call {
                call: ApiCall::Transactions,
                ..
            }
        )
    });
    if let Some(call) = &asked {
        sim.answer(call, ok(crate::tui::testing::transactions_json()));
    }
    asked.is_some()
}

/// UC: UC-CLI-073
#[test]
fn the_list_stays_as_it_was_opened_until_live_is_asked_for() {
    let mut sim = Sim::on_transactions(Lang::EnUs);
    assert!(!list_read(&mut sim, 30_000));
    // `r` reads it once.
    sim.press('r');
    assert!(list_read(&mut sim, 31_000));
    assert!(!list_read(&mut sim, 60_000));
    // Space follows it, again and again, and stops it.
    sim.press(' ');
    assert!(sim.m.transactions.live);
    assert!(list_read(&mut sim, 61_000));
    assert!(list_read(&mut sim, 91_000));
    sim.press(' ');
    assert!(!list_read(&mut sim, 121_000));
    // Coming back shows the ones of that moment.
    sim.press('4');
    assert!(!list_read(&mut sim, 122_000));
    sim.press('6');
    assert!(list_read(&mut sim, 123_000));
}

fn screen_text(m: &Model, width: u16, height: u16) -> String {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::tui::view::view(f, m)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                + "\n"
        })
        .collect()
}
