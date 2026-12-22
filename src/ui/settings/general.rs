//! Settings → General: what new tabs and repositories open with, and the sidebar's rows.

use eframe::egui::Ui;

use super::controls::{card, section_label, segmented};
use crate::model::{PaneKind, RepoLayout, Settings};

const PANE_KINDS: [(PaneKind, &str); 2] = [(PaneKind::Shell, "Terminal"), (PaneKind::Agent, "Claude Code")];

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Opening");
    card(ui, |card| {
        card.row("New tab", "What the new-tab key starts.", |ui| {
            segmented(ui, &mut settings.new_tab, &PANE_KINDS);
        });
        card.row("Repository", "What starts in one with nothing running.", |ui| {
            segmented(ui, &mut settings.repo_opens, &PANE_KINDS);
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
