//! Settings → General: what new tabs and repositories open with, and the sidebar's rows.

use eframe::egui::{ComboBox, Ui};

use super::controls::{card, section_label, segmented};
use super::fields::picker_visuals;
use crate::model::{PaneKind, RepoLayout, Settings};
use crate::new_tab::NewTab;

const PICKER_WIDTH: f32 = 160.0;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Opening");
    card(ui, |card| {
        let keys = crate::keymap_hint::with_hint("New tab", "tab.new");
        card.row(&keys, "What the “+” button and the new-tab key open.", |ui| {
            let current = NewTab::chosen(settings);
            picker_visuals(ui);
            ComboBox::from_id_salt("new-tab").selected_text(current.label(settings)).width(PICKER_WIDTH).show_ui(
                ui,
                |ui| {
                    for what in NewTab::all(settings) {
                        if ui.selectable_label(what == current, what.label(settings)).clicked() {
                            what.choose(settings);
                        }
                    }
                },
            );
        });
        card.row("Repository", "What starts in one with nothing running.", |ui| {
            let agent = NewTab::DefaultAgent.label(settings);
            let options = [(PaneKind::Shell, "Terminal"), (PaneKind::Agent, agent.as_str())];
            segmented(ui, &mut settings.repo_opens, &options);
        });
    });

    section_label(ui, "Sidebar");
    card(ui, |card| {
        card.row("Repository rows", "Branch under the name in one row, or on a row of its own.", |ui| {
            let options = [(RepoLayout::Compact, "Compact"), (RepoLayout::Stacked, "Two rows")];
            segmented(ui, &mut settings.repo_layout, &options);
        });
    });
}
