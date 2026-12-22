//! Settings → Editor: the built-in editor, and the program ⌘-clicked files open in.

use eframe::egui::Ui;

use super::controls::{card, section_label};
use super::fields::text_field;
use crate::model::Settings;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Built-in editor");
    card(ui, |card| {
        card.switch(
            "Word wrap",
            "Wrap long lines instead of scrolling sideways.",
            &mut settings.editor_word_wrap,
        );
    });

    section_label(ui, "External editor");
    card(ui, |card| {
        card.row(
            "Open files with",
            "For ⌘-clicked paths and ⌘⏎ in a file tab. A shell command with {path}, {line} and {col}. \
             Empty uses VS Code, or the built-in editor without it.",
            |ui| {
                text_field(ui, &mut settings.external_editor, "code -g {path}:{line}:{col}", 280.0, true);
            },
        );
    });
}
