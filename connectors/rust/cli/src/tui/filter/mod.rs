//! The filter of the lists (doc 20b, "The filter"): the same on every tab. `/` starts typing, each key already
//! filters, an empty text shows everything again, and the filter stays on while the person opens an item, comes back
//! or goes to another tab. Each tab keeps its own text. This file is the state, the keys and the line it is drawn on;
//! what of an item is searched is up to the `visible` of each screen.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::tui::effect::Effect;
use crate::tui::keymap::{self, Action};
use crate::tui::model::{ClusterView, Model, Pane, Tab, TABS};
use crate::tui::screens::{cluster, gateways, profiles, tokens, topics, transactions};
use crate::tui::update::dispatch;

/// The text each tab is filtered by, and whether the keys go to it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filters {
    /// The keys are typed into the filter of the tab, instead of being shortcuts.
    pub typing: bool,
    texts: [String; TABS.len()],
}

impl Filters {
    pub fn text(&self, tab: Tab) -> &str {
        &self.texts[tab.index()]
    }

    /// Whether an item with these texts is shown on a tab: every word of the filter is in one of them, ignoring case.
    pub fn accepts(&self, tab: Tab, item: &[&str]) -> bool {
        let wanted = self.text(tab).to_lowercase();
        if wanted.trim().is_empty() {
            return true;
        }
        let item: Vec<String> = item.iter().map(|text| text.to_lowercase()).collect();
        wanted
            .split_whitespace()
            .all(|word| item.iter().any(|text| text.contains(word)))
    }
}

/// `true` while the list of the tab is on the screen: the charts, the messages and the details are not filtered here.
pub fn listing(m: &Model) -> bool {
    match m.tab {
        Tab::Cluster => m.cluster.view == ClusterView::List,
        Tab::Topics => m.topics.monitor.is_none(),
        Tab::Gateways => m.gateways.charts.is_none(),
        Tab::Tokens | Tab::Transactions | Tab::Profiles => true,
    }
}

/// `true` when the keys are being typed into the filter.
pub fn typing(m: &Model) -> bool {
    m.filters.typing && listing(m)
}

/// `true` when the list on the screen is filtered by some text.
pub fn active(m: &Model) -> bool {
    listing(m) && !m.filters.text(m.tab).is_empty()
}

/// `/`: the next keys go to the filter, after what it already has.
pub fn start(m: &mut Model) {
    m.filters.typing = true;
    if m.tab == Tab::Cluster {
        // The filter is of the nodes, so the arrows go through them.
        m.cluster.pane = Pane::Nodes;
    }
}

/// Changes the text of the tab. The row under the cursor stays under it while it is shown, also when the filter is
/// cleared afterwards: looking for an item and clearing the filter leaves the cursor on it.
fn edit(m: &mut Model, change: impl FnOnce(&mut String)) {
    let gateway = gateways::selected_row(m);
    change(&mut m.filters.texts[m.tab.index()]);
    match m.tab {
        Tab::Cluster => {
            if let Some(row) = cluster::selected_row(m) {
                m.cluster.node = Some(row.id);
            }
        }
        Tab::Topics => {
            if let Some(topic) = topics::selected(m) {
                m.topics.selected = Some(topic.name);
            }
        }
        Tab::Tokens => {
            if let Some(token) = tokens::selected(m) {
                m.tokens.selected = Some(token.id);
            }
        }
        Tab::Profiles => {
            if let Some((name, _)) = profiles::selected(m) {
                m.profiles.selected = Some(name);
            }
        }
        Tab::Transactions => {
            let rows = transactions::visible(m);
            if let Some((info, _)) = rows.get(transactions::selected_index(m, &rows)) {
                m.transactions.selected = Some(info.id.clone());
            }
        }
        Tab::Gateways => {
            let place = |row: &gateways::Row| {
                let protocol = row.gateway.as_ref().map(|g| g.protocol.clone());
                (row.node.clone(), protocol)
            };
            let wanted = gateway.as_ref().map(place);
            m.gateways.selected = gateways::visible(m)
                .iter()
                .position(|row| Some(place(row)) == wanted)
                .unwrap_or(0);
        }
    }
}

/// Shows everything again.
pub fn clear(m: &mut Model) {
    m.filters.typing = false;
    edit(m, String::clear);
}

/// Text typed or pasted into the filter.
pub fn insert(m: &mut Model, text: &str) {
    edit(m, |filter| {
        filter.extend(text.chars().filter(|c| !c.is_control()));
    });
}

/// A key while typing: the characters go to the filter and the arrows go through what it shows.
pub fn key(m: &mut Model, event: KeyEvent) -> Vec<Effect> {
    let shortcut = keymap::ctrl_of(&event) || keymap::alt_of(&event);
    match event.code {
        KeyCode::Char('c') if keymap::ctrl_of(&event) => return dispatch(m, Action::Quit),
        KeyCode::Right if shortcut => return dispatch(m, Action::TabNext),
        KeyCode::Left if shortcut => return dispatch(m, Action::TabPrev),
        _ if shortcut => {}
        KeyCode::Char(c) => insert(m, c.encode_utf8(&mut [0; 4])),
        KeyCode::Backspace if m.filters.text(m.tab).is_empty() => m.filters.typing = false,
        KeyCode::Backspace => edit(m, |filter| {
            filter.pop();
        }),
        KeyCode::Enter | KeyCode::Tab => m.filters.typing = false,
        KeyCode::Esc => clear(m),
        KeyCode::Up => return dispatch(m, Action::Up),
        KeyCode::Down => return dispatch(m, Action::Down),
        KeyCode::PageUp => return dispatch(m, Action::PageUp),
        KeyCode::PageDown => return dispatch(m, Action::PageDown),
        KeyCode::Home => return dispatch(m, Action::First),
        KeyCode::End => return dispatch(m, Action::Last),
        KeyCode::F(1) => return dispatch(m, Action::Help),
        _ => {}
    }
    Vec::new()
}

/// How many items the list shows, and how many there are.
fn counts(m: &Model) -> (usize, usize) {
    match m.tab {
        Tab::Cluster => (cluster::visible(m).len(), cluster::rows(m).len()),
        Tab::Topics => (topics::visible(m).len(), topics::listed(m).count()),
        Tab::Tokens => (
            tokens::visible(m).len(),
            m.tokens.list.data.as_ref().map_or(0, Vec::len),
        ),
        Tab::Profiles => (profiles::visible(m).len(), m.profiles.file.profiles.len()),
        Tab::Gateways => (gateways::visible(m).len(), gateways::rows(m).len()),
        Tab::Transactions => (transactions::visible(m).len(), transactions::rows(m).len()),
    }
}

/// The line under the tabs while the list is filtered: the text, how many items it leaves and how to clear it.
pub fn draw_bar(f: &mut Frame, area: Rect, m: &Model) {
    let tx = m.tx();
    let th = m.theme;
    let (shown, total) = counts(m);
    let count = tx.tw("filter.count", &[("shown", &shown), ("total", &total)]);
    let mut spans = vec![
        Span::styled(" / ", th.key()),
        Span::styled(m.filters.text(m.tab).to_owned(), th.title()),
    ];
    if typing(m) {
        spans.push(Span::styled("▏", th.accent()));
    }
    spans.push(Span::styled(
        format!("  {count}"),
        if shown == 0 {
            th.warning()
        } else {
            th.accent()
        },
    ));
    if !typing(m) {
        spans.push(Span::styled(format!("  {}", tx.t("filter.keys")), th.dim()));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

#[cfg(test)]
mod tests;
