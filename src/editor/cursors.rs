//! The editor's selection, read from and written to egui's `TextEdit` state.

use eframe::egui::{Id, TextEdit, Ui};

use super::commands::Sel;

/// The editor's selection as (anchor, cursor).
pub fn primary(ui: &Ui, id: Id) -> Sel {
    let state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    state.cursor.char_range().map_or((0, 0), |r| (r.secondary.index.into(), r.primary.index.into()))
}
