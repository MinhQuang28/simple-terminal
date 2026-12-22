use eframe::egui::Ui;

use super::controls::{card, section_label, segmented};
use super::fields::{number_field, text_field};
use crate::model::{CursorShape, Settings};

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Cursor");
    card(ui, |card| {
        card.row("Cursor shape", "Used unless the running program asks for another shape.", |ui| {
            segmented(
                ui,
                &mut settings.cursor_shape,
                &[
                    (CursorShape::Block, "Block"),
                    (CursorShape::Beam, "Bar"),
                    (CursorShape::Underline, "Underline"),
                ],
            );
        });
        card.switch(
            "Blinking cursor",
            "Blink the cursor while a terminal pane is focused.",
            &mut settings.cursor_blink,
        );
    });

    section_label(ui, "Scrolling and input");
    card(ui, |card| {
        card.row("Scrollback lines", "History kept per pane; applies to open panes too.", |ui| {
            number_field(ui, &mut settings.scrollback_lines, 500..=200_000, 1000.0, "");
        });
        card.switch(
            "Copy on select",
            "Copy selected text as soon as you release.",
            &mut settings.copy_on_select,
        );
        card.switch(
            "Option as Meta",
            "Send ⌥+key as Esc-prefixed keys, as Emacs expects.",
            &mut settings.option_as_meta,
        );
    });

    section_label(ui, "Panes and shell");
    card(ui, |card| {
        card.switch(
            "Dim inactive panes",
            "In a split tab, fade the panes you are not typing in.",
            &mut settings.dim_inactive_panes,
        );
        card.row("Shell program", "Started as a login shell. Empty uses $SHELL.", |ui| {
            text_field(ui, &mut settings.shell, "$SHELL", 280.0, true);
        });
    });
}
