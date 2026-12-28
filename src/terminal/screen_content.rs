use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::session::EventProxy;

/// Rows of the screen, from its top through the last one with anything on it or the visible
/// cursor. Measured on the screen itself rather than the scrolled viewport, so scrolling into
/// history doesn't change it.
pub fn content_rows(term: &Term<EventProxy>) -> usize {
    let grid = term.grid();
    let lines = term.screen_lines() as i32;
    let last_used = (0..lines).rev().find(|&l| grid[Line(l)].into_iter().any(is_visible)).unwrap_or(-1);
    // A hidden cursor paints nothing, so where a program parks it doesn't extend the content.
    let cursor = if term.mode().contains(TermMode::SHOW_CURSOR) { grid.cursor.point.line.0 } else { -1 };
    (last_used.max(cursor) + 1) as usize
}

/// Text that marks the banner Claude Code or Antigravity draws when a session starts.
const BANNER_MARKS: &[&str] = &["Claude Code", "Antigravity CLI"];
/// A banner is a handful of rows; a taller first block is something else.
const MAX_BANNER_ROWS: i32 = 8;

/// Rows from the top of the screen through Claude Code's banner, when the screen starts with it
/// and an empty row follows; 0 otherwise.
pub fn banner_rows(term: &Term<EventProxy>) -> usize {
    let grid = term.grid();
    let text = |line: i32| grid[Line(line)].into_iter().map(|c| c.c).collect::<String>();
    let lines = (term.screen_lines() as i32).min(MAX_BANNER_ROWS + 2);
    let Some(first) = (0..lines).find(|&l| !text(l).trim().is_empty()) else { return 0 };
    let Some(end) = (first..lines).find(|&l| text(l).trim().is_empty()) else { return 0 };
    let marked = (first..end).any(|l| BANNER_MARKS.iter().any(|mark| text(l).contains(mark)));
    if marked && end - first <= MAX_BANNER_ROWS { end as usize } else { 0 }
}

/// The last screen row with words on it, trimmed: what a program printed before it exited.
/// Rows of only borders or symbols (a TUI's frame) are passed over.
pub fn last_text_line(term: &Term<EventProxy>) -> Option<String> {
    let grid = term.grid();
    (0..term.screen_lines() as i32).rev().find_map(|l| {
        let text: String = grid[Line(l)]
            .into_iter()
            .filter(|c| !c.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER))
            .map(|c| c.c)
            .collect();
        let text = text.trim();
        text.chars().any(char::is_alphanumeric).then(|| text.to_string())
    })
}

/// Whether the cursor stands right behind a word or what ends one, as after typing it.
pub fn cursor_behind_word(term: &Term<EventProxy>) -> bool {
    let cursor = term.grid().cursor.point;
    let Some(before) = cursor.column.0.checked_sub(1) else { return false };
    let c = term.grid()[cursor.line][Column(before)].c;
    c.is_alphanumeric() || ",.:;!?)]".contains(c)
}

/// The glyph a cell holding `c` shows. The terminal leaves a tab in the first blank cell it skips
/// (Antigravity moves its cursor that way); drawn as text it would shift the rest of the row.
pub fn shown(c: char) -> char {
    if c == '\t' { ' ' } else { c }
}

/// Whether the cell shows anything: a glyph, a decoration (drawn even on spaces), or a background
/// that differs from the pane's.
fn is_visible(cell: &Cell) -> bool {
    shown(cell.c) != ' '
        || cell.zerowidth().is_some()
        || cell.flags.intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
        || cell.bg != Color::Named(NamedColor::Background)
}

#[cfg(test)]
#[path = "screen_content_tests.rs"]
mod tests;

/// The text of the last `max` lines, history included, each with its line number (negative in
/// the history), for searching outside the terminal's lock.
pub fn text_lines(term: &Term<EventProxy>, max: usize) -> Vec<(i32, String)> {
    let bottom = content_rows(term).max(1) as i32 - 1;
    let top = (bottom - max as i32 + 1).max(-(term.grid().history_size() as i32));
    let last = Column(term.columns().saturating_sub(1));
    (top..=bottom)
        .map(|line| {
            (line, term.bounds_to_string(Point::new(Line(line), Column(0)), Point::new(Line(line), last)))
        })
        .map(|(line, text)| (line, text.trim_end().to_string()))
        .collect()
}
