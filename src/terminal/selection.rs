//! Selecting text in a pane, with the mouse or whole (⌘A).

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Term, TermMode};
use eframe::egui::{Pos2, Response};

use super::render::Grid;
use super::screen_content::content_rows;
use super::session::{EventProxy, TerminalSession};

impl TerminalSession {
    /// Selects everything from the first line of history through the last one with anything on it
    /// (`terminal.select_all`); in a full-screen program, which has no history, its screen.
    pub fn select_all(&mut self) {
        let mut term = self.term.lock();
        select_all(&mut term);
        self.frame.has_selection = has_selection(&term);
    }
}

/// Whether any text is selected; a click leaves an empty selection behind.
pub(super) fn has_selection(term: &Term<EventProxy>) -> bool {
    term.selection.as_ref().is_some_and(|s| !s.is_empty())
}

fn select_all(term: &mut Term<EventProxy>) {
    let end = Point::new(Line(content_rows(term).max(1) as i32 - 1), term.last_column());
    let start = Point::new(term.topmost_line(), Column(0));
    let mut all = Selection::new(SelectionType::Simple, start, Side::Left);
    all.update(end, Side::Right);
    term.selection = Some(all);
}

/// Moves the end of the selection to `point`, or starts one there when there is none.
fn extend(term: &mut Term<EventProxy>, point: Point, side: Side) {
    match term.selection.as_mut() {
        Some(selection) => selection.update(point, side),
        None => term.selection = Some(Selection::new(SelectionType::Simple, point, side)),
    }
}

/// Selects with the mouse: a drag selects text, a double click a word, a triple click a line, and
/// a Shift+click or Shift+drag moves the end of the selection there. A plain click deselects and
/// leaves an empty selection for a Shift+click to start from, as the terminal keeps that on its
/// line as output scrolls.
pub(super) fn handle(response: &Response, session: &mut TerminalSession, grid: Grid, size: (u16, u16)) {
    let Some(pos) = response.interact_pointer_pos() else { return };
    let band = session.frame.band_rows as i32;
    let mut term = session.term.lock();
    let offset = term.grid().display_offset() as i32;
    // History rows shown above the viewport, as far as history reaches.
    let above = band.min(term.grid().history_size() as i32 - offset);
    let (point, side) = grid_point(grid, pos, size, offset, above);

    let shift = response.ctx.input(|i| i.modifiers.shift);
    // There Shift only keeps a drag from the program, so it starts a selection as any drag does.
    let mouse_program = term.mode().intersects(TermMode::MOUSE_MODE);
    if response.clicked() && shift {
        extend(&mut term, point, side);
    } else if response.double_clicked() {
        term.selection = Some(Selection::new(SelectionType::Semantic, point, side));
    } else if response.triple_clicked() {
        term.selection = Some(Selection::new(SelectionType::Lines, point, side));
    } else if response.drag_started() && shift && !mouse_program && term.selection.is_some() {
        extend(&mut term, point, side);
    } else if response.drag_started() {
        // A drag is only recognised a few points after the press, so start from where the button
        // went down: starting from here would leave out the first character.
        let origin = response.ctx.input(|i| i.pointer.press_origin()).unwrap_or(pos);
        let (start, start_side) = grid_point(grid, origin, size, offset, above);
        let mut selection = Selection::new(SelectionType::Simple, start, start_side);
        selection.update(point, side);
        term.selection = Some(selection);
    } else if response.dragged() {
        if let Some(selection) = term.selection.as_mut() {
            selection.update(point, side);
        }
    } else if response.clicked() {
        term.selection = Some(Selection::new(SelectionType::Simple, point, side));
    }
    // The frame was captured before this change; typing checks it to decide whether to clear.
    session.frame.has_selection = has_selection(&term);
}

/// The cell under `pos`, clamped to the viewport plus `above` rows of history drawn over it.
fn grid_point(
    grid: Grid,
    pos: Pos2,
    (cols, rows): (u16, u16),
    display_offset: i32,
    above: i32,
) -> (Point, Side) {
    let rel = pos - grid.origin;
    let col_f = (rel.x / grid.cell.x).clamp(0.0, cols as f32 - 0.01);
    let row = ((rel.y / grid.cell.y).floor() as i32).clamp(-above.max(0), rows as i32 - 1);
    let side = if col_f.fract() < 0.5 { Side::Left } else { Side::Right };
    (Point::new(Line(row - display_offset), Column(col_f as usize)), side)
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
