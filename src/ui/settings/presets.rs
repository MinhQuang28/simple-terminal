//! Launch presets: commands offered in each repo's new-tab menu, such as a dev server or a
//! second agent beside Claude.

use eframe::egui::{RichText, Ui};

use super::controls::{card, section_label};
use super::fields::text_field;
use crate::model::{LaunchPreset, Settings};
use crate::ui::dialog_kit::{Tone, button};
use crate::ui::widgets::{glyph_button, muted};

const NAME_WIDTH: f32 = 130.0;
const COMMAND_WIDTH: f32 = 240.0;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Launch presets");
    card(ui, |card| {
        card.block(|ui| {
            ui.label(
                RichText::new(
                    "Commands to start in a new tab, such as a dev server. Tick Agent for one like Codex, \
                     so it joins the Agents list.",
                )
                .color(muted(ui)),
            );
            ui.add_space(8.0);
            let mut remove = None;
            for (i, preset) in settings.presets.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        text_field(ui, &mut preset.name, "Name", NAME_WIDTH, false);
                        text_field(ui, &mut preset.command, "npm run dev", COMMAND_WIDTH, true);
                        ui.checkbox(&mut preset.agent, "Agent");
                        if glyph_button(ui, "×").on_hover_text("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                settings.presets.remove(i);
            }
            if button(ui, "Add preset", Tone::Secondary).clicked() {
                settings.presets.push(LaunchPreset::default());
            }
        });
    });
}
