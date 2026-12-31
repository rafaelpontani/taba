//! The small pieces the screens share (doc 34, `view/widgets`): popup placement, scrolling text with its bar, the
//! selected row, the "incomplete" seal and the missing-permission notice.

use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Cell, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap,
};
use ratatui::Frame;

use crate::tui::api::{Missing, Severity};
use crate::tui::model::{short_id, Fail, Model};
use crate::tui::theme::Theme;

/// A rectangle of at most `width` × `height`, centered in `area`.
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let [_, row, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height),
        Constraint::Fill(1),
    ])
    .areas(area);
    let [_, cell, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(width),
        Constraint::Fill(1),
    ])
    .areas(row);
    cell
}

/// Clears a popup's area and draws its frame; returns the inside.
pub fn popup(f: &mut Frame, area: Rect, title: &str, style: Style) -> Rect {
    f.render_widget(Clear, area);
    let block = Block::bordered()
        .title(format!(" {title} "))
        .border_style(style);
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

/// Text that scrolls by `offset` lines; the bar shows only when the text is longer than the area (TUI-FRM-04).
/// Returns the offset actually used (clamped).
pub fn scrolling(f: &mut Frame, area: Rect, lines: Vec<Line<'static>>, offset: u16) -> u16 {
    let total = lines.len();
    let height = usize::from(area.height);
    let max = total.saturating_sub(height);
    let used = usize::from(offset).min(max);
    let overflow = total > height;
    let text_area = if overflow && area.width > 2 {
        Rect {
            width: area.width - 1,
            ..area
        }
    } else {
        area
    };
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((u16::try_from(used).unwrap_or(u16::MAX), 0)),
        text_area,
    );
    if overflow {
        let mut state = ScrollbarState::new(max).position(used);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight),
            area,
            &mut state,
        );
    }
    u16::try_from(used).unwrap_or(u16::MAX)
}

/// The seal of an incomplete read: which nodes did not answer, and why (D-TUI-10).
pub fn partial_seal(m: &Model, theme: Theme, missing: &[Missing]) -> Line<'static> {
    let tx = m.tx();
    let names: Vec<String> = missing
        .iter()
        .map(|n| {
            let short = short_id(&n.node_id);
            if n.reason.is_empty() {
                short
            } else {
                format!("{short} ({})", n.reason)
            }
        })
        .collect();
    let text = if names.is_empty() {
        tx.t("seal.partial")
    } else {
        tx.tw("seal.partial-nodes", &[("nodes", &names.join(", "))])
    };
    Line::from(Span::styled(
        format!("{} {text}", theme.icon(Severity::Warning)),
        theme.warning(),
    ))
}

/// The explanation of a refused call (TUI-FRM-10): what is missing, in words.
pub fn denied_text(m: &Model, fail: &Fail) -> String {
    let tx = m.tx();
    match fail.required.as_deref() {
        Some("root") => tx.t("denied.root"),
        Some(permission) => tx.tw("denied.permission", &[("permission", &permission)]),
        None if fail.status == 401 => tx.t("denied.unauthorized"),
        None => tx.t("denied.generic"),
    }
}

/// A name cut to fit `room`, in the middle: names of a family share the start, and what tells them apart is often the
/// end (`-dead-letter`, `-eu`).
pub fn squeeze(name: &str, room: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= room {
        return name.to_owned();
    }
    let Some(kept) = room.checked_sub(1) else {
        return String::new();
    };
    let tail = kept / 2;
    let start: String = chars[..kept - tail].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}…{end}")
}

/// The cell of the name in a table, `width` columns wide, and the height of its row. A long name is cut on every row but
/// the selected one, which grows as many lines as the whole name needs (up to `max_lines`).
pub fn name_cell(
    theme: Theme,
    name: &str,
    width: usize,
    selected: bool,
    max_lines: usize,
) -> (Cell<'static>, u16) {
    // The marker of the selected row takes two columns.
    let room = width.saturating_sub(2).max(1);
    if !selected {
        return (Cell::from(format!("  {}", squeeze(name, room))), 1);
    }
    let whole: Vec<char> = squeeze(name, room * max_lines.max(1)).chars().collect();
    let lines: Vec<Line> = whole
        .chunks(room)
        .enumerate()
        .map(|(i, part)| {
            let marker = if i == 0 { theme.selector() } else { "  " };
            Line::from(format!("{marker}{}", part.iter().collect::<String>()))
        })
        .collect();
    let height = u16::try_from(lines.len().max(1)).unwrap_or(1);
    (Cell::from(lines), height)
}

/// The rows a table of `capacity` lines shows: the first one and how many. The selected row is always whole among
/// them; `height` is how many lines it takes, and the others take one.
pub fn rows_window(
    selected: Option<usize>,
    capacity: usize,
    height: impl Fn(usize) -> u16,
) -> (usize, usize) {
    let Some(at) = selected else {
        return (0, capacity);
    };
    let extra = usize::from(height(at)).saturating_sub(1);
    let shown = capacity.saturating_sub(extra).max(1);
    (at.saturating_sub(shown - 1), shown)
}

pub fn centered_line(text: impl Into<String>, style: Style) -> Paragraph<'static> {
    Paragraph::new(Line::from(Span::styled(text.into(), style))).alignment(Alignment::Center)
}

/// A short form of a node id for tables: the first eight characters.
pub fn short(id: &str) -> String {
    short_id(id)
}

#[cfg(test)]
mod tests;
