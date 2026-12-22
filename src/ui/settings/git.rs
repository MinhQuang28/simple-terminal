//! Settings → Git: the default commit message, as Git Plus's Settings → Commit offers it.

use eframe::egui::{TextEdit, Ui};

use super::controls::{card, section_label};
use super::fields::{picker_visuals, text_field};
use crate::model::Settings;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Default commit message");
    card(ui, |card| {
        card.row(
            "Summary",
            "Every new commit message starts with this, e.g. \"chore: update code\".",
            |ui| {
                text_field(ui, &mut settings.commit_summary, "Empty", 280.0, false);
            },
        );
        card.block(|ui| {
            ui.label("Description");
            picker_visuals(ui);
            ui.add(
                TextEdit::multiline(&mut settings.commit_description)
                    .hint_text("Empty")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        });
    });
}
