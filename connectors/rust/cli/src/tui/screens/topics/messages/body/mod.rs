//! Reading the body of the open message (doc 20b, "Messages of a topic"): it scrolls by the lines on the screen, and
//! `/` looks for a text in it, with every match highlighted. The lines are cut here, not by the widget, so the keys,
//! the scroll bar and the highlights agree on where each piece of the text is.

use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState};
use ratatui::Frame;

use crate::tui::i18n;
use crate::tui::keymap;
use crate::tui::model::{BodyView, Messages, Modal, Model, Reading, Received};
use crate::tui::view::widgets::centered;

/// The dialog of the open message on a screen of this size.
pub fn dialog_area(area: Rect) -> Rect {
    centered(area, 96, area.height.saturating_sub(2))
}

/// The parts of the inside of the dialog: state, facts, body, last result and keys.
pub fn parts(inner: Rect) -> [Rect; 5] {
    Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner)
}

/// The body cut to a width: the lines of the text, the rows they take on the screen and where the text looked for is.
struct Page {
    lines: Vec<String>,
    /// Each row of the screen: its line and the bytes of it.
    rows: Vec<(usize, Range<usize>)>,
    hits: Vec<(usize, Range<usize>)>,
    /// How many rows fit.
    height: usize,
    /// The way of seeing the body that was asked for could be used.
    applied: bool,
    /// Only the start of the body is kept.
    cut: bool,
}

impl Page {
    fn new(row: &Received, messages: &Messages, area: Rect) -> Page {
        let (lines, applied) = super::format::lines(&row.raw, messages.view);
        // A tab has no width on the screen: the indentation would disappear.
        let lines: Vec<String> = lines
            .into_iter()
            .map(|line| line.replace('\t', "    "))
            .collect();
        let cut = row.raw.len() < row.size;
        let notices = u16::from(!applied) + u16::from(cut);
        // The borders, and a column for the scroll bar.
        let width = usize::from(area.width.saturating_sub(3)).max(1);
        let height = usize::from(area.height.saturating_sub(2 + notices)).max(1);
        let rows = lines
            .iter()
            .enumerate()
            .flat_map(|(n, line)| wrap(line, width).into_iter().map(move |piece| (n, piece)))
            .collect();
        let hits = lines
            .iter()
            .enumerate()
            .flat_map(|(n, line)| {
                matches(line, &messages.reading.find)
                    .into_iter()
                    .map(move |hit| (n, hit))
            })
            .collect();
        Page {
            lines,
            rows,
            hits,
            height,
            applied,
            cut,
        }
    }

    fn last_scroll(&self) -> usize {
        self.rows.len().saturating_sub(self.height)
    }

    /// The row of the screen where a match starts.
    fn row_of(&self, hit: usize) -> Option<usize> {
        let (line, found) = self.hits.get(hit)?;
        // The rows are in the order of the text, and a long body may have many matches: no walk for each one.
        let after = self
            .rows
            .partition_point(|(n, piece)| (*n, piece.start) <= (*line, found.start));
        after.checked_sub(1)
    }

    /// The scroll that shows a match: the one in use when it is already on the screen.
    fn showing(&self, hit: usize, scroll: usize) -> usize {
        match self.row_of(hit) {
            Some(row) if row < scroll || row >= scroll + self.height => {
                row.saturating_sub(self.height / 2).min(self.last_scroll())
            }
            _ => scroll.min(self.last_scroll()),
        }
    }
}

/// The columns a character takes.
fn columns(c: char) -> usize {
    if c.is_ascii() {
        1
    } else {
        Span::raw(c.to_string()).width()
    }
}

/// The pieces of a line that fit a width, cut after a space when there is one.
fn wrap(line: &str, width: usize) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let (mut start, mut used, mut space) = (0, 0, None);
    // The indentation is not a place to cut: it would leave an empty row.
    let mut words = false;
    for (at, c) in line.char_indices() {
        let wide = columns(c);
        if used + wide > width && at > start {
            let end = space.take().unwrap_or(at);
            pieces.push(start..end);
            start = end;
            used = line[start..at].chars().map(columns).sum();
        }
        used += wide;
        if c != ' ' {
            words = true;
        } else if words {
            space = Some(at + 1);
        }
    }
    pieces.push(start..line.len());
    pieces
}

/// Where a text is in a line, in any case.
fn matches(line: &str, text: &str) -> Vec<Range<usize>> {
    let wanted = text.to_lowercase();
    if wanted.is_empty() {
        return Vec::new();
    }
    // A letter may change its number of bytes with its case: each byte of the lower case knows where it came from.
    let mut lower = String::with_capacity(line.len());
    let mut origin = Vec::with_capacity(line.len() + 1);
    for (at, c) in line.char_indices() {
        for l in c.to_lowercase() {
            lower.push(l);
            origin.resize(lower.len(), at);
        }
    }
    origin.push(line.len());
    lower
        .match_indices(&wanted)
        .map(|(at, found)| origin[at]..origin[at + found.len()])
        .filter(|hit| !hit.is_empty())
        .collect()
}

/// The page of the open message on the screen of the model.
fn page(m: &Model) -> Option<Page> {
    let messages = &m.topics.monitor.as_ref()?.messages;
    let row = open_row(messages)?;
    let dialog = dialog_area(Rect::new(0, 0, m.size.0, m.size.1));
    let [_, _, area, _, _] = parts(Block::bordered().inner(dialog));
    Some(Page::new(row, messages, area))
}

/// The message under the cursor, which is the one that is open.
pub fn open_row(messages: &Messages) -> Option<&Received> {
    let rows = &messages.rows;
    rows.get(messages.selected.min(rows.len().saturating_sub(1)))
}

fn reading(m: &mut Model) -> Option<&mut Reading> {
    m.topics
        .monitor
        .as_mut()
        .map(|mon| &mut mon.messages.reading)
}

/// A message was opened: from the top, or on the text the list was searched for, when the body has it.
pub fn open(m: &mut Model) {
    let Some(mon) = &mut m.topics.monitor else {
        return;
    };
    let find = mon.messages.find.as_ref().map(|f| f.text.clone());
    mon.messages.reading = Reading {
        find: find.unwrap_or_default(),
        ..Reading::default()
    };
    if page(m).is_none_or(|page| page.hits.is_empty()) {
        if let Some(reading) = reading(m) {
            reading.find.clear();
        }
    }
    seek(m);
}

/// The body is shown in another way: from the top, or on the first match.
pub fn reshaped(m: &mut Model) {
    if let Some(reading) = reading(m) {
        reading.scroll = 0;
    }
    seek(m);
}

/// Goes to the first match from the top of the screen down, or to the first of all.
fn seek(m: &mut Model) {
    let Some(page) = page(m) else { return };
    let Some(reading) = reading(m) else { return };
    let from = reading.scroll;
    reading.hit = (0..page.hits.len())
        .find(|hit| page.row_of(*hit).is_some_and(|row| row >= from))
        .unwrap_or(0);
    reading.scroll = page.showing(reading.hit, from);
}

/// Goes to the next match, or to the previous one, round the ends.
fn step(m: &mut Model, forward: bool) {
    let Some(page) = page(m) else { return };
    let Some(reading) = reading(m) else { return };
    let count = page.hits.len();
    if count == 0 {
        return;
    }
    let hit = reading.hit.min(count - 1);
    reading.hit = (hit + if forward { 1 } else { count - 1 }) % count;
    reading.scroll = page.showing(reading.hit, reading.scroll);
}

/// Scrolls by lines (negative is up).
pub fn scroll(m: &mut Model, lines: isize) {
    let Some(page) = page(m) else { return };
    let Some(reading) = reading(m) else { return };
    reading.scroll = reading
        .scroll
        .min(page.last_scroll())
        .saturating_add_signed(lines)
        .min(page.last_scroll());
}

/// `true` while the keys are typed into the search of the open message.
pub fn typing(m: &Model) -> bool {
    matches!(m.modal, Some(Modal::Message))
        && m.topics
            .monitor
            .as_ref()
            .is_some_and(|mon| mon.messages.reading.typing)
}

fn edit(m: &mut Model, change: impl FnOnce(&mut String)) {
    if let Some(reading) = reading(m) {
        change(&mut reading.find);
    }
    seek(m);
}

/// Text typed or pasted into the search.
pub fn insert(m: &mut Model, text: &str) {
    edit(m, |find| {
        find.extend(text.chars().filter(|c| !c.is_control()));
    });
}

/// The keys that read the body; `false` when the key is not one of them.
pub fn key(m: &mut Model, event: KeyEvent) -> bool {
    let screen = page(m).map_or(1, |page| page.height.saturating_sub(1).max(1));
    let screen = isize::try_from(screen).unwrap_or(1);
    let typing = typing(m);
    match event.code {
        KeyCode::PageUp => scroll(m, -screen),
        KeyCode::PageDown => scroll(m, screen),
        KeyCode::Home => scroll(m, isize::MIN),
        KeyCode::End => scroll(m, isize::MAX),
        KeyCode::Up if typing => step(m, false),
        KeyCode::Down if typing => step(m, true),
        KeyCode::Up => scroll(m, -1),
        KeyCode::Down => scroll(m, 1),
        _ if typing => typed(m, event),
        KeyCode::Char('k') => scroll(m, -1),
        KeyCode::Char('j') => scroll(m, 1),
        KeyCode::Char('n') => step(m, true),
        KeyCode::Char('N') => step(m, false),
        KeyCode::Char('/') => {
            if let Some(reading) = reading(m) {
                reading.typing = true;
            }
        }
        _ => return false,
    }
    true
}

/// A key while typing: nothing reaches the actions of the message, so a `d` never deletes it.
fn typed(m: &mut Model, event: KeyEvent) {
    let shortcut = keymap::ctrl_of(&event) || keymap::alt_of(&event);
    let empty = page(m).is_none() || reading(m).is_none_or(|r| r.find.is_empty());
    match event.code {
        KeyCode::Char(c) if !shortcut => insert(m, c.encode_utf8(&mut [0; 4])),
        KeyCode::Backspace if !empty => edit(m, |find| {
            find.pop();
        }),
        KeyCode::Enter | KeyCode::Tab | KeyCode::Esc | KeyCode::Backspace => {
            if let Some(reading) = reading(m) {
                reading.typing = false;
                if event.code == KeyCode::Esc {
                    reading.find.clear();
                }
            }
        }
        _ => {}
    }
}

/// The body in its box: the way it is shown on top, the search and the rows on the screen below.
pub fn draw(f: &mut Frame, area: Rect, m: &Model, messages: &Messages, row: &Received) {
    let tx = m.tx();
    let th = m.theme;
    let page = Page::new(row, messages, area);
    let reading = &messages.reading;
    let scroll = reading.scroll.min(page.last_scroll());
    let current = reading.hit.min(page.hits.len().saturating_sub(1));

    let mode = match messages.view {
        BodyView::Sent => tx.t("messages.dialog.as-sent"),
        BodyView::Formatted => tx.t("messages.dialog.formatted"),
        BodyView::Base64 => tx.t("messages.dialog.base64"),
    };
    let mut search = vec![Span::styled(" / ", th.key())];
    if reading.typing || !reading.find.is_empty() {
        search.push(Span::styled(reading.find.clone(), th.title()));
        if reading.typing {
            search.push(Span::styled("▏", th.accent()));
        }
        if !reading.find.is_empty() {
            let shown = if page.hits.is_empty() { 0 } else { current + 1 };
            let count = tx.tw(
                "filter.count",
                &[("shown", &shown), ("total", &page.hits.len())],
            );
            let style = if page.hits.is_empty() {
                th.warning()
            } else {
                th.accent()
            };
            search.push(Span::styled(format!("  {count} "), style));
        }
        if !reading.typing {
            search.push(Span::styled(
                format!(" {} ", tx.t("messages.dialog.find-keys")),
                th.dim(),
            ));
        }
    } else {
        search.push(Span::raw(format!("{} ", tx.t("messages.dialog.find"))));
    }
    let mut block = Block::bordered()
        .title(format!(" {mode} "))
        .title_bottom(Line::from(search));
    let overflow = page.last_scroll() > 0;
    if overflow {
        let place = tx.tw(
            "messages.dialog.place",
            &[
                ("from", &(scroll + 1)),
                ("to", &(scroll + page.height).min(page.rows.len())),
                ("total", &page.rows.len()),
            ],
        );
        block = block.title_bottom(Line::from(format!(" {place} ")).right_aligned());
    }
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut text = Vec::new();
    if !page.applied {
        text.push(Line::from(Span::styled(
            tx.t("messages.dialog.not-formattable"),
            th.warning(),
        )));
    }
    for (line, piece) in page.rows.iter().skip(scroll).take(page.height) {
        let mut spans = Vec::new();
        let mut from = piece.start;
        for (n, (_, hit)) in page
            .hits
            .iter()
            .enumerate()
            .filter(|(_, (l, hit))| l == line && hit.start < piece.end && hit.end > piece.start)
        {
            let start = hit.start.max(piece.start);
            let end = hit.end.min(piece.end);
            spans.push(Span::raw(page.lines[*line][from..start].to_owned()));
            spans.push(Span::styled(
                page.lines[*line][start..end].to_owned(),
                th.found(n == current),
            ));
            from = end;
        }
        spans.push(Span::raw(page.lines[*line][from..piece.end].to_owned()));
        text.push(Line::from(spans));
    }
    if page.cut {
        text.push(Line::from(Span::styled(
            tx.tw(
                "messages.truncated",
                &[("size", &i18n::group(m.lang, row.size as u64))],
            ),
            th.dim(),
        )));
    }
    f.render_widget(Paragraph::new(text), inner);
    if overflow {
        let mut state = ScrollbarState::new(page.last_scroll()).position(scroll);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight),
            inner,
            &mut state,
        );
    }
}

#[cfg(test)]
mod tests;
