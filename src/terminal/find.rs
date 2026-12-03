use std::sync::{Arc, Mutex};

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::search::{Match, RegexSearch};
use eframe::egui::{Align, Frame, Layout, Margin, Rect, Response, Ui, pos2, vec2};

use super::render::Grid;
use super::session::{EventProxy, TerminalSession};
use super::style::TerminalStyle;
use crate::find_box::{self, FindOptions};

const MAX_COUNTED: usize = 999;
/// The find box plus the popup frame around it.
const BAR_WIDTH: f32 = find_box::WIDTH + 2.0 * 7.0 + 2.0;
const BAR_HEIGHT: f32 = 40.0;

/// In-pane search; the current match becomes the terminal selection so ⌘C copies it.
#[derive(Default)]
pub struct FindState {
    pub open: bool,
    query: String,
    options: FindOptions,
    compiled: Option<Arc<Mutex<(String, RegexSearch)>>>,
    current: Option<Match>,
    total: usize,
    /// Set by a keystroke, cleared once the matches were counted for it.
    unsearched: bool,
    /// Matches on view, for the frame generation, scroll offset and pattern they were found with.
    visible: Option<((u64, usize, String), Vec<Match>)>,
    /// Line the next search starts from instead of the top of the view (a match picked in the
    /// search across panes).
    from_line: Option<i32>,
}

impl FindState {
    /// Opens the bar on `query` and goes to its first match from `line` on.
    pub fn reveal(&mut self, query: &str, options: FindOptions, line: i32) {
        self.open = true;
        self.query = query.to_string();
        self.options = options;
        self.unsearched = true;
        self.from_line = Some(line);
    }

    fn regex(&mut self) -> Option<Arc<Mutex<(String, RegexSearch)>>> {
        let pattern = find_box::pattern(&self.query, self.options);
        let fresh = self.compiled.as_ref().is_some_and(|c| c.lock().map(|c| c.0 == pattern).unwrap_or(false));
        if !fresh {
            let regex = RegexSearch::new(&pattern).ok()?;
            self.compiled = Some(Arc::new(Mutex::new((pattern, regex))));
        }
        self.compiled.clone()
    }
}

/// Draws the find bar and match highlights over `rect`; handles Enter/⇧Enter/Esc.
pub fn overlay(
    ui: &mut Ui,
    session: &mut TerminalSession,
    state: &mut FindState,
    rect: Rect,
    grid: Grid,
    pane: &Response,
    style: &TerminalStyle<'_>,
) {
    let bar = Rect::from_min_size(
        pos2(rect.right() - BAR_WIDTH - 10.0, rect.top() + 8.0),
        vec2(BAR_WIDTH, BAR_HEIGHT),
    );
    let mut step = None;
    let mut changed = false;
    let mut close = false;
    ui.scope_builder(
        eframe::egui::UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            Frame::popup(ui.style()).inner_margin(Margin::symmetric(7, 5)).show(ui, |ui| {
                let status = match state.total {
                    _ if state.query.is_empty() => String::new(),
                    0 => "No results".into(),
                    1 => "1 result".into(),
                    total if total >= MAX_COUNTED => format!("{MAX_COUNTED}+ results"),
                    total => format!("{total} results"),
                };
                let found = find_box::show(ui, &mut state.query, &mut state.options, &status);
                // Count once per edit, deferred until the box has a query; this used to re-count
                // every frame whenever the box lost focus with no match.
                state.unsearched |= found.changed;
                if state.unsearched && !state.query.is_empty() {
                    changed = true;
                    state.unsearched = false;
                }
                if ui.memory(|m| m.focused().is_none()) {
                    found.edit.request_focus();
                }
                step = match found.step {
                    0 => None,
                    back if back < 0 => Some(Direction::Left),
                    _ => Some(Direction::Right),
                };
                close = found.close;
            });
        },
    );
    if close {
        state.open = false;
        state.current = None;
        session.term.lock().selection = None;
        pane.request_focus();
        return;
    }
    let Some(regex) = state.regex() else { return };
    let Ok(mut regex) = regex.lock() else { return };
    let mut term = session.term.lock();
    if changed {
        state.current = None;
        state.total = count_matches(&term, &mut regex.1);
        step = Some(Direction::Right);
        // Lines move up as output arrives, so this lands on the match or the next one after it.
        if let Some(line) = state.from_line.take() {
            let origin = Point::new(Line(line.max(term.topmost_line().0)), Column(0));
            state.current = term.search_next(&mut regex.1, origin, Direction::Right, Side::Left, None);
            step = None;
            if let Some(m) = &state.current {
                scroll_into_pane(&mut term, *m.start(), session.frame.band_rows);
                let mut selection = Selection::new(SelectionType::Simple, *m.start(), Side::Left);
                selection.update(*m.end(), Side::Right);
                term.selection = Some(selection);
            }
        }
    }
    if let Some(direction) = step.filter(|_| !state.query.is_empty()) {
        state.current = next_match(&term, &mut regex.1, state.current.as_ref(), direction);
        if let Some(m) = &state.current {
            scroll_into_pane(&mut term, *m.start(), session.frame.band_rows);
            let mut selection = Selection::new(SelectionType::Simple, *m.start(), Side::Left);
            selection.update(*m.end(), Side::Right);
            term.selection = Some(selection);
        }
    }
    if !state.query.is_empty() {
        let color = style.theme.accent().gamma_multiply(0.35);
        // Searched again only when the screen, the scroll position or the pattern changed.
        let key = (session.frame.generation, term.grid().display_offset(), regex.0.clone());
        let visible = match &mut state.visible {
            Some((k, matches)) if *k == key => matches,
            slot => &mut slot.insert((key, visible_matches(&term, &mut regex.1, session.frame.band_rows))).1,
        };
        for m in visible.iter().filter(|m| state.current.as_ref() != Some(m)) {
            for (row, cols) in rows_of(&term, m) {
                ui.painter().rect_filled(grid.cell_rect(row, cols.0, cols.1 - cols.0), 2.0, color);
            }
        }
    }
}

/// Scrolls so `point` is on a pane row: the viewport plus the `band` history rows drawn above it.
/// `Term::scroll_to_point` only knows the viewport, whose last `band` rows lie below the pane.
fn scroll_into_pane(term: &mut Term<EventProxy>, point: Point, band: usize) {
    let (band, lines) = (band as i32, term.screen_lines() as i32);
    let row = point.line.0 + term.grid().display_offset() as i32;
    if row < -band {
        term.scroll_display(Scroll::Delta(-band - row));
    } else if row >= lines - band {
        term.scroll_display(Scroll::Delta(lines - band - 1 - row));
    }
}

fn next_match(
    term: &Term<EventProxy>,
    regex: &mut RegexSearch,
    current: Option<&Match>,
    direction: Direction,
) -> Option<Match> {
    let (origin, side) = match (current, direction) {
        (Some(m), Direction::Right) => (*m.end(), Side::Right),
        (Some(m), Direction::Left) => (*m.start(), Side::Left),
        (None, _) => (Point::new(Line(-(term.grid().display_offset() as i32)), Column(0)), Side::Left),
    };
    term.search_next(regex, origin, direction, side, None)
}

fn count_matches(term: &Term<EventProxy>, regex: &mut RegexSearch) -> usize {
    let mut origin = Point::new(term.topmost_line(), Column(0));
    let mut count = 0;
    while count < MAX_COUNTED {
        let Some(m) = term.search_next(regex, origin, Direction::Right, Side::Left, None) else { break };
        if count > 0 && *m.start() <= origin {
            break;
        }
        count += 1;
        origin = *m.end();
        if origin.column.0 + 1 < term.columns() {
            origin.column.0 += 1;
        } else if origin.line < term.bottommost_line() {
            origin = Point::new(origin.line + 1, Column(0));
        } else {
            break;
        }
    }
    count
}

/// Matches on the viewport and the `above` rows of history drawn over it.
fn visible_matches(term: &Term<EventProxy>, regex: &mut RegexSearch, above: usize) -> Vec<Match> {
    let offset = term.grid().display_offset() as i32;
    let top = Line(-offset - above as i32).max(term.topmost_line());
    let bottom = Line(term.screen_lines() as i32 - 1 - offset);
    let mut origin = Point::new(top, Column(0));
    let mut matches = Vec::new();
    while matches.len() < 500 {
        let limit = Some(term.screen_lines() + above);
        let Some(m) = term.search_next(regex, origin, Direction::Right, Side::Left, limit) else {
            break;
        };
        if m.start().line > bottom || (!matches.is_empty() && *m.start() <= origin) {
            break;
        }
        origin = *m.end();
        if origin.column.0 + 1 < term.columns() {
            origin.column.0 += 1;
        } else {
            origin = Point::new(origin.line + 1, Column(0));
        }
        matches.push(m);
    }
    matches
}

/// Viewport rows and column ranges a match covers.
fn rows_of(term: &Term<EventProxy>, m: &Match) -> Vec<(i32, (usize, usize))> {
    let offset = term.grid().display_offset() as i32;
    let (start, end) = (m.start(), m.end());
    (start.line.0..=end.line.0)
        .map(|line| {
            let from = if line == start.line.0 { start.column.0 } else { 0 };
            let to = if line == end.line.0 { end.column.0 + 1 } else { term.columns() };
            (line + offset, (from, to))
        })
        .collect()
}
