use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::tui::i18n::Lang;
use crate::tui::msg::Msg;
use crate::tui::testing::*;

fn type_text(sim: &mut Sim, text: &str) {
    for c in text.chars() {
        sim.press(c);
    }
}

fn topics_shown(sim: &Sim) -> Vec<String> {
    topics::visible(&sim.m)
        .into_iter()
        .map(|t| t.name)
        .collect()
}

/// UC: UC-CLI-080
#[test]
fn each_key_filters_and_an_empty_text_shows_everything_again() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    let all = topics_shown(&sim);
    assert_eq!(all, ["fanout", "orders", "replies"]);
    sim.press('/');
    assert_eq!(topics_shown(&sim), all, "nothing typed, nothing filtered");

    // `r`, `e` and `p` are shortcuts of the list; here they are only text.
    sim.press('r');
    assert_eq!(topics_shown(&sim), ["orders", "replies"]);
    sim.press('E');
    assert_eq!(
        topics_shown(&sim),
        ["replies"],
        "without Enter, in any case"
    );
    assert!(sim.m.modal.is_none());

    sim.code(KeyCode::Backspace);
    assert_eq!(topics_shown(&sim), ["orders", "replies"]);
    sim.code(KeyCode::Backspace);
    assert_eq!(topics_shown(&sim), all);
    assert!(typing(&sim.m), "still typing: another text can follow");
    sim.code(KeyCode::Backspace);
    assert!(!typing(&sim.m), "with nothing to delete, the keys are back");
}

/// UC: UC-CLI-080
#[test]
fn every_word_has_to_be_in_the_item() {
    let mut filters = Filters::default();
    filters.texts[Tab::Topics.index()] = "  PAY eu ".to_owned();
    assert!(filters.accepts(Tab::Topics, &["shop-payments-eu"]));
    assert!(filters.accepts(Tab::Topics, &["payments", "eu-west"]));
    assert!(!filters.accepts(Tab::Topics, &["shop-payments-us"]));
    assert!(filters.accepts(Tab::Tokens, &["anything"]), "another tab");
}

/// UC: UC-CLI-081
#[test]
fn the_filter_stays_on_while_the_person_goes_around() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    sim.press('/');
    type_text(&mut sim, "ord");
    sim.code(KeyCode::Enter);
    assert!(!typing(&sim.m));

    // Into the queue and back.
    sim.press('g');
    assert!(sim.m.topics.monitor.is_some());
    assert!(!active(&sim.m), "the charts are not a list");
    sim.code(KeyCode::Esc);
    assert!(sim.m.topics.monitor.is_none());
    assert_eq!(topics_shown(&sim), ["orders"]);

    // To another tab, which has its own filter, and back.
    sim.press('4');
    assert!(!active(&sim.m));
    sim.press('2');
    assert_eq!(topics_shown(&sim), ["orders"]);

    // `/` goes on from the text; `Esc` on the list shows everything, with the cursor on the same item.
    sim.press('/');
    sim.press('e');
    assert_eq!(sim.m.filters.text(Tab::Topics), "orde");
    sim.code(KeyCode::Enter);
    sim.code(KeyCode::Esc);
    assert_eq!(topics_shown(&sim).len(), 3);
    assert_eq!(topics::selected(&sim.m).unwrap().name, "orders");
}

/// UC: UC-CLI-080
#[test]
fn the_arrows_go_through_the_list_while_typing_and_delete_does_nothing() {
    let mut sim = Sim::on_topics(Lang::EnUs);
    sim.press('/');
    sim.press('r');
    assert_eq!(topics::selected(&sim.m).unwrap().name, "orders");
    sim.code(KeyCode::Down);
    assert_eq!(topics::selected(&sim.m).unwrap().name, "replies");
    sim.code(KeyCode::Delete);
    assert!(
        sim.m.modal.is_none(),
        "it deletes a topic outside the filter"
    );
    assert!(typing(&sim.m));

    sim.send(Msg::Paste("eplies\n".to_owned()));
    assert_eq!(sim.m.filters.text(Tab::Topics), "replies");

    // A tab change ends the typing: its digits and letters are shortcuts again.
    sim.send(Msg::Key(KeyEvent::new(KeyCode::Right, KeyModifiers::ALT)));
    assert_eq!(sim.m.tab, Tab::Tokens);
    assert!(!sim.m.filters.typing);
    let effects = {
        sim.press('/');
        sim.send(Msg::Key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
        )))
    };
    assert_eq!(effects, [Effect::Quit]);
}

/// UC: UC-CLI-082
#[test]
fn it_is_the_same_on_every_tab() {
    let mut cluster_tab = Sim::root_with_status(Lang::EnUs);
    cluster_tab.press('/');
    let last = NODE_B;
    type_text(&mut cluster_tab, last);
    assert_eq!(counts(&cluster_tab.m).0, 1);
    // What the actions act on is the node that is shown.
    assert_eq!(cluster::selected_row(&cluster_tab.m).unwrap().id, last);
    type_text(&mut cluster_tab, "zzz");
    assert_eq!(cluster::selected_row(&cluster_tab.m), None);
    assert_eq!(
        cluster::gate(&cluster_tab.m, Action::Drain),
        Some(cluster::Gate::NoNode)
    );

    let mut tokens_tab = Sim::on_tokens(Lang::EnUs);
    tokens_tab.press('/');
    type_text(&mut tokens_tab, "bil");
    assert_eq!(counts(&tokens_tab.m), (1, 3));

    let mut gateways_tab = Sim::on_gateways(Lang::EnUs);
    let nodes = nodes_json();
    gateways_tab.read_gateways(&nodes);
    let total = counts(&gateways_tab.m).1;
    gateways_tab.press('/');
    type_text(&mut gateways_tab, "amqp");
    let shown = gateways::visible(&gateways_tab.m);
    assert!(!shown.is_empty() && shown.len() < total, "{shown:?}");
    assert!(shown.iter().all(|row| row.first), "each names its node");
    let chosen = gateways::selected_row(&gateways_tab.m).unwrap();
    gateways_tab.code(KeyCode::Esc);
    assert_eq!(
        gateways::selected_row(&gateways_tab.m).unwrap().gateway,
        chosen.gateway
    );

    let mut transactions_tab = Sim::on_transactions(Lang::EnUs);
    let (all, _) = counts(&transactions_tab.m);
    transactions_tab.press('/');
    type_text(&mut transactions_tab, "aborted");
    let shown = transactions::visible(&transactions_tab.m);
    assert!(!shown.is_empty() && shown.len() < all, "{shown:?}");
}

/// UC: UC-CLI-082
#[test]
fn the_profiles_are_filtered_by_name_and_address() {
    let mut options = options(Lang::EnUs);
    for (name, url) in [
        ("dev", "http://localhost:8080"),
        ("prod", "https://taba.example"),
    ] {
        let mut profile = crate::profile::Profile::default();
        profile.set("url", url).unwrap();
        options.profiles.profiles.push((name.to_owned(), profile));
    }
    let mut sim = Sim::with_options(options);
    sim.press('4');
    sim.press('/');
    type_text(&mut sim, "example");
    assert_eq!(profiles::selected(&sim.m).unwrap().0, "prod");
    sim.code(KeyCode::Up);
    assert_eq!(
        profiles::selected(&sim.m).unwrap().0,
        "prod",
        "the only one"
    );
    type_text(&mut sim, "zzz");
    assert!(profiles::selected(&sim.m).is_none());
}
