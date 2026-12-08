use super::*;
use crate::tui::i18n::Lang;
use crate::tui::screens::gateways;
use crate::tui::testing::*;

/// The text of some lines, with their spans joined.
fn text_of(lines: &[Line<'_>]) -> String {
    lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// UC: UC-CLI-052
#[test]
fn the_popup_says_off_when_the_gateway_is_off() {
    let sim = Sim::on_gateways(Lang::EnUs);
    let rows = gateways::rows(&sim.m);
    let off = rows[1].gateway.as_ref().unwrap();
    let detail = text_of(&detail_lines(&sim.m, &rows[1].node, off));
    assert!(detail.contains("State: off"), "{detail}");
    assert!(detail.contains("Port: —"), "{detail}");

    let on = rows[0].gateway.as_ref().unwrap();
    let detail = text_of(&detail_lines(&sim.m, &rows[0].node, on));
    assert!(detail.contains("State: on"), "{detail}");
    assert!(detail.contains("Port: 9324"), "{detail}");
    assert!(detail.contains("Accepted, total: 12"), "{detail}");
    assert!(detail.contains("Refused: 1"), "{detail}");
}

/// UC: UC-CLI-052
#[test]
fn the_popup_says_the_same_thing_in_portuguese() {
    let sim = Sim::on_gateways(Lang::PtBr);
    let rows = gateways::rows(&sim.m);
    let off = rows[1].gateway.as_ref().unwrap();
    let detail = text_of(&detail_lines(&sim.m, &rows[1].node, off));
    assert!(detail.contains("Estado: desligado"), "{detail}");
    assert!(detail.contains("Porta: —"), "{detail}");
}
