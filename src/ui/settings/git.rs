//! Settings → Git: the default commit message, as Git Plus's Settings → Commit offers it.

use eframe::egui::{TextEdit, Ui};

use super::controls::{card, section_label};
use crate::model::Settings;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Default commit message");
    card(ui, |card| {
        card.row(
            "Summary",
            "Every new commit message starts with this, e.g. \"chore: update code\".",
            |ui| {
                ui.add(
                    TextEdit::singleline(&mut settings.commit_summary)
                        .hint_text("Empty")
                        .desired_width(300.0),
                );
            },
        );
        card.block(|ui| {
            ui.label("Description");
            ui.add(
                TextEdit::multiline(&mut settings.commit_description)
                    .hint_text("Empty")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        });
    });
}
