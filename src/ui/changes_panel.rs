//! The Code sidebar's Source Control entry, now a way into the Git view, and the Library view.

use std::sync::Arc;

use eframe::egui::{RichText, ScrollArea, Ui};

use super::Action;
use super::design::TEXT_SECONDARY;
use super::library_panel;
use super::widgets::muted;
use crate::git_status::GitStatus;
use crate::library_cache::LibraryCache;
use crate::model::{AppState, Repo, SidePanel};

/// The library, or a summary of the changes with the button that opens the Git view.
pub(super) fn body(
    ui: &mut Ui,
    state: &AppState,
    repo: &Repo,
    panel: SidePanel,
    status: Option<Arc<GitStatus>>,
    library: &LibraryCache,
    actions: &mut Vec<Action>,
) {
    ScrollArea::vertical().id_salt(("side-panel", panel)).auto_shrink(false).show(ui, |ui| match panel {
        SidePanel::Library => library_panel::show(ui, repo, &state.settings, library, actions),
        _ => source_control(ui, status.as_deref(), actions),
    });
}

fn source_control(ui: &mut Ui, status: Option<&GitStatus>, actions: &mut Vec<Action>) {
    let Some(status) = status else {
        ui.label(RichText::new("Not a git repository").color(muted(ui)));
        return;
    };
    let text = match status.files.len() {
        0 => format!("No changes on {}", status.branch),
        1 => format!("1 change on {}", status.branch),
        n => format!("{n} changes on {}", status.branch),
    };
    ui.label(RichText::new(text).size(TEXT_SECONDARY).color(muted(ui)));
    ui.add_space(8.0);
    let label = crate::keymap_hint::with_hint("Open Git View", "view.git");
    if ui.button(label).clicked() {
        actions.push(Action::ShowGit);
    }
}
