//! Git Plus's "Merge into <current branch>" dialog: pick a branch, see what it brings and what
//! would conflict, then merge, squash or rebase.

use eframe::egui::{Align2, FontId, Rect, RichText, ScrollArea, Sense, Ui, vec2};

use super::colors::{self, git_colors, spacing};
use super::icons::{self, Icon};
use super::toolbar::segmented;
use crate::git_plus::branches::Strategy;
use crate::git_plus::ops::GitOp;
use crate::git_view_merge::{MergeDialog, Preview};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::{TEXT_BODY, TEXT_SECONDARY};
use crate::ui::dialog_kit::{self, Tone};

const LIST_HEIGHT: f32 = 240.0;

pub(super) fn show(ui: &Ui, repo: &Repo, slot: &mut Option<MergeDialog>, busy: bool, actions: &mut Vec<Action>) {
    let Some(dialog) = slot.as_mut() else { return };
    let ctx = ui.ctx().clone();
    let response = dialog_kit::modal(&ctx, |ui| {
        dialog_kit::title(ui, &format!("Merge into {}", dialog.current()));
        let field = dialog_kit::field(ui, &mut dialog.filter, "Filter branches", false);
        dialog_kit::focus_initially(ui, &field);
        let mut picked = None;
        ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            let candidates = dialog.candidates();
            if candidates.is_empty() {
                ui.label(RichText::new("No other branches").color(colors::secondary(ui)));
            }
            for name in candidates {
                let selected = dialog.selected.as_ref() == Some(name);
                let icon = if dialog.is_local(name) { Icon::Branch } else { Icon::Cloud };
                if row(ui, icon, name, selected).clicked() {
                    picked = Some(name.clone());
                }
            }
        });
        if let Some(name) = picked {
            dialog.select(&repo.path, name, &ctx);
        }
        let mut index = Strategy::ALL.iter().position(|s| *s == dialog.strategy).unwrap_or(0);
        let labels = Strategy::ALL.map(Strategy::label);
        ui.horizontal(|ui| segmented(ui, &labels, &mut index));
        dialog.strategy = Strategy::ALL[index];
        let preview = dialog.preview();
        summary(ui, dialog, preview.as_ref());
        let ready = !busy && preview.as_ref().is_some_and(|p| p.incoming > 0);
        let label = match &dialog.selected {
            Some(branch) => dialog.strategy.action(branch, dialog.current()),
            None => "Merge".into(),
        };
        let mut start = false;
        let cancel = dialog_kit::actions_row(ui, |ui| {
            ui.add_enabled_ui(ready, |ui| start = dialog_kit::button(ui, &label, Tone::Primary).clicked());
            dialog_kit::button(ui, "Cancel", Tone::Secondary).clicked()
        });
        (start, cancel)
    });
    let close = response.should_close();
    let (start, cancel) = response.inner;
    if cancel || close {
        *slot = None;
        return;
    }
    if !start {
        return;
    }
    let Some(dialog) = slot.take() else { return };
    let Some(branch) = dialog.selected.clone() else { return };
    let op = GitOp::Merge { branch, into: dialog.current().to_string(), strategy: dialog.strategy };
    actions.push(Action::Git { repo: repo.id, op });
}

/// What the merge will do: nothing to bring, a clean merge, or the files that will conflict.
fn summary(ui: &mut Ui, dialog: &MergeDialog, preview: Option<&Preview>) {
    let colors = git_colors(ui);
    let secondary = colors::secondary(ui);
    let (icon, text, tint) = match (&dialog.selected, preview) {
        (None, _) => (Icon::Search, "Choose a branch to merge.".to_string(), secondary),
        (Some(_), None) => (Icon::Fetch, "Checking for conflicts…".to_string(), secondary),
        (Some(branch), Some(p)) if p.incoming == 0 => {
            (Icon::Check, format!("{} is already up to date with {branch}.", dialog.current()), secondary)
        }
        (Some(_), Some(Preview { conflicts: Some(files), .. })) if !files.is_empty() => {
            let n = files.len();
            let them = if n == 1 { "it" } else { "them" };
            let s = if n == 1 { "" } else { "s" };
            (Icon::Error, format!("{n} conflicted file{s}; you'll resolve {them} next."), colors.conflict)
        }
        (Some(_), Some(p)) => {
            let s = if p.incoming == 1 { "" } else { "s" };
            match p.conflicts {
                Some(_) => (Icon::Check, format!("No conflicts; {} commit{s} will be merged.", p.incoming), colors.added),
                None => (Icon::Check, format!("{} commit{s} will be merged.", p.incoming), secondary),
            }
        }
    };
    ui.horizontal(|ui| {
        icons::show(ui, icon, 14.0, tint);
        ui.label(RichText::new(text).size(TEXT_SECONDARY).color(tint));
    });
    if let Some(files) = preview.and_then(|p| p.conflicts.as_ref()).filter(|f| !f.is_empty()) {
        let more = if files.len() > 4 { " …" } else { "" };
        let list = files.iter().take(4).cloned().collect::<Vec<_>>().join(", ") + more;
        ui.label(RichText::new(list).monospace().size(TEXT_SECONDARY).color(secondary));
    }
}

fn row(ui: &mut Ui, icon: Icon, name: &str, selected: bool) -> eframe::egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 5.0, colors::accent(ui).gamma_multiply(0.25));
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 5.0, colors::row_hover(ui));
    }
    let glyph = Rect::from_center_size(rect.left_center() + vec2(spacing::M + 2.0, 0.0), vec2(15.0, 15.0));
    icons::paint(ui, glyph, icon, colors::secondary(ui));
    let ink = ui.visuals().text_color();
    let at = rect.left_center() + vec2(spacing::M + 18.0, 0.0);
    ui.painter().text(at, Align2::LEFT_CENTER, name, FontId::proportional(TEXT_BODY), ink);
    response
}
