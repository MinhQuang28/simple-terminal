//! Git Plus's "Merge into <current branch>" dialog: pick a branch, see what it brings and what
//! would conflict, then merge, squash or rebase.

use eframe::egui::{Align2, CornerRadius, FontId, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui, vec2};

use super::colors::{self, git_colors};
use super::icons::{self, Icon};
use crate::git_plus::branches::Strategy;
use crate::git_plus::ops::GitOp;
use crate::git_view_merge::{MergeDialog, Preview};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::{self, RADIUS_ROW, ROW_HEIGHT, TEXT_BODY, TEXT_SECONDARY, space};
use crate::ui::dialog_kit::{self, Tone};

const LIST_HEIGHT: f32 = 200.0;

pub(super) fn show(
    ui: &Ui,
    repo: &Repo,
    slot: &mut Option<MergeDialog>,
    busy: bool,
    actions: &mut Vec<Action>,
) {
    let Some(dialog) = slot.as_mut() else { return };
    let ctx = ui.ctx().clone();
    let response = dialog_kit::modal(&ctx, |ui| {
        let current = dialog.current().to_string();
        let about = format!("Bring another branch's work into {current}");
        design::header(ui, &format!("Merge into {current}"), Some(&about), |_| {});
        design::section_label(ui, "Branch");
        let field = dialog_kit::field(ui, &mut dialog.filter, "Filter branches", false);
        dialog_kit::focus_initially(ui, &field);
        if let Some(name) = branch_list(ui, dialog) {
            dialog.select(&repo.path, name, &ctx);
        }
        ui.add_space(space::XS);
        design::section_label(ui, "Strategy");
        let index = Strategy::ALL.iter().position(|s| *s == dialog.strategy).unwrap_or(0);
        let options = Strategy::ALL.map(|s| (s.label(), None));
        if let Some(picked) = design::segmented(ui, &options, index) {
            dialog.strategy = Strategy::ALL[picked];
        }
        let note = RichText::new(explain(dialog.strategy, &current)).size(TEXT_SECONDARY);
        ui.label(note.color(colors::secondary(ui)));
        ui.add_space(space::XS);
        let preview = dialog.preview();
        summary(ui, dialog, preview.as_ref());
        let ready = !busy && preview.as_ref().is_some_and(|p| p.incoming > 0);
        let label = match &dialog.selected {
            Some(branch) => dialog.strategy.action(branch, &current),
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

/// What `strategy` does to `current`, in a line under the switch.
fn explain(strategy: Strategy, current: &str) -> String {
    match strategy {
        Strategy::Merge => format!("Keeps every commit and records the merge as a commit on {current}."),
        Strategy::Squash => format!("Stages all the changes on {current} as one; you write the commit."),
        Strategy::Rebase => format!("Replays {current}'s own commits on top of the branch; no merge commit."),
    }
}

/// The branches to pick from, in a bordered list; returns the one clicked.
fn branch_list(ui: &mut Ui, dialog: &MergeDialog) -> Option<String> {
    let mut picked = None;
    Frame::new()
        .stroke(Stroke::new(1.0, design::hairline(ui)))
        .corner_radius(CornerRadius::same(RADIUS_ROW + 2))
        .inner_margin(Margin::same(space::XS as i8))
        .show(ui, |ui| {
            ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let candidates = dialog.candidates();
                if candidates.is_empty() {
                    design::empty_state(ui, "No other branches");
                }
                for name in candidates {
                    let selected = dialog.selected.as_ref() == Some(name);
                    let icon = if dialog.is_local(name) { Icon::Branch } else { Icon::Cloud };
                    if row(ui, icon, name, selected).clicked() {
                        picked = Some(name.clone());
                    }
                }
            });
        });
    picked
}

/// What the merge will do: nothing to bring, a clean merge, or the files that will conflict, in
/// a box tinted by how it will go. Before a branch is picked, a muted hint instead.
fn summary(ui: &mut Ui, dialog: &MergeDialog, preview: Option<&Preview>) {
    let colors = git_colors(ui);
    let secondary = colors::secondary(ui);
    let Some(branch) = &dialog.selected else {
        ui.label(RichText::new("Pick a branch to see what it brings.").size(TEXT_SECONDARY).color(secondary));
        return;
    };
    let (icon, text, tint) = match preview {
        None => (Icon::Fetch, "Checking for conflicts…".to_string(), secondary),
        Some(p) if p.incoming == 0 => {
            (Icon::Check, format!("{} is already up to date with {branch}.", dialog.current()), secondary)
        }
        Some(Preview { conflicts: Some(files), .. }) if !files.is_empty() => {
            let n = files.len();
            let them = if n == 1 { "it" } else { "them" };
            let s = if n == 1 { "" } else { "s" };
            (Icon::Error, format!("{n} conflicted file{s}; you'll resolve {them} next."), colors.conflict)
        }
        Some(p) => {
            let s = if p.incoming == 1 { "" } else { "s" };
            let text = match p.conflicts {
                Some(_) => format!("No conflicts; {} commit{s} will be merged.", p.incoming),
                None => format!("{} commit{s} will be merged.", p.incoming),
            };
            (Icon::Check, text, colors.added)
        }
    };
    Frame::new()
        .fill(tint.gamma_multiply(0.10))
        .corner_radius(CornerRadius::same(RADIUS_ROW + 2))
        .inner_margin(Margin::symmetric(space::M as i8, space::S as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = space::XS;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                icons::show(ui, icon, 14.0, tint);
                ui.label(RichText::new(text).size(TEXT_SECONDARY).color(tint));
            });
            if let Some(files) = preview.and_then(|p| p.conflicts.as_ref()).filter(|f| !f.is_empty()) {
                let more = if files.len() > 4 { " …" } else { "" };
                let list = files.iter().take(4).cloned().collect::<Vec<_>>().join(", ") + more;
                ui.label(RichText::new(list).monospace().size(TEXT_SECONDARY).color(secondary));
            }
        });
}

/// A branch: its icon and name, the picked one in the accent with a check at the right.
fn row(ui: &mut Ui, icon: Icon, name: &str, selected: bool) -> eframe::egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let accent = colors::accent(ui);
    if selected {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_ROW), accent.gamma_multiply(0.18));
    } else if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_ROW), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let tint = if selected { accent } else { colors::secondary(ui) };
    let glyph = Rect::from_center_size(rect.left_center() + vec2(space::M + 6.0, 0.0), vec2(15.0, 15.0));
    icons::paint(ui, glyph, icon, tint);
    let ink = if selected { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let at = rect.left_center() + vec2(space::M + 6.0 + 16.0, 0.0);
    ui.painter().text(at, Align2::LEFT_CENTER, name, FontId::proportional(TEXT_BODY), ink);
    if selected {
        let at = rect.right_center() - vec2(space::M, 0.0);
        ui.painter().text(at, Align2::RIGHT_CENTER, "✓", FontId::proportional(TEXT_BODY), accent);
    }
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}
