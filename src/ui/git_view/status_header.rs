//! Git Plus's `RepoStatusHeader`: one line shown only when the branch needs attention (an
//! operation stopped on conflicts, diverged, not published), with the next step beside it.

use eframe::egui::{CornerRadius, Frame, Margin, RichText, Ui};

use super::colors::{self, git_colors, header_background, radius, spacing};
use super::icons::{self, Icon};
use crate::git_plus::conflict::{InProgress, Operation};
use crate::git_plus::ops::GitOp;
use crate::git_status::GitStatus;
use crate::git_sync::Sync;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::TEXT_SECONDARY;

pub(super) fn show(
    ui: &mut Ui,
    repo: &Repo,
    status: &GitStatus,
    progress: Option<&InProgress>,
    conflicts: usize,
    busy: bool,
    actions: &mut Vec<Action>,
) {
    let op = |op| Action::Git { repo: repo.id, op };
    let tints = git_colors(ui);
    if let Some(progress) = progress {
        let noun = progress.operation.noun();
        let text = match (progress.operation, conflicts) {
            (Operation::Rebase, 0) => format!("Rebasing {} onto {}", progress.theirs, progress.ours),
            (Operation::Merge, 0) => format!("Merging {} into {}", progress.theirs, progress.ours),
            (_, 0) => format!("Ready to finish the {noun}"),
            (_, 1) => "1 conflicted file".to_string(),
            (_, n) => format!("{n} conflicted files"),
        };
        banner(ui, Icon::Error, tints.conflict, &text, |ui| {
            if super::small_button(ui, "Abort", false).clicked() && !busy {
                actions.push(op(GitOp::Abort(progress.operation)));
            }
            let ready = conflicts == 0 && !busy;
            if ui.add_enabled_ui(ready, |ui| super::small_button(ui, "Continue", true)).inner.clicked()
                && ready
            {
                actions.push(op(GitOp::Continue(progress.operation)));
            }
        });
    } else if status.ahead > 0 && status.behind > 0 {
        let text = format!("Diverged ↑{} ↓{}", status.ahead, status.behind);
        banner(ui, Icon::Diverged, tints.modified, &text, |ui| {
            let more = icons::button(ui, Icon::More, "More ways to combine");
            eframe::egui::Popup::menu(&more).show(|ui| {
                if ui.add_enabled(!busy, eframe::egui::Button::new("Merge")).clicked() {
                    actions.push(op(GitOp::Sync(Sync::PullMerge)));
                }
                if ui.add_enabled(!busy, eframe::egui::Button::new("Force Push (with Lease)")).clicked() {
                    actions.push(op(GitOp::Sync(Sync::ForcePush)));
                }
            });
            if super::small_button(ui, "Rebase", true).clicked() && !busy {
                actions.push(op(GitOp::Sync(Sync::PullRebase)));
            }
        })
    } else if let (false, Some(remote)) = (status.upstream, status.publish_to.clone()) {
        banner(ui, Icon::CloudOff, colors::secondary(ui), "Not published yet", |ui| {
            if super::small_button(ui, "Publish", true).clicked() && !busy {
                actions.push(op(GitOp::Sync(Sync::Publish(remote))));
            }
        });
    }
}

fn banner(ui: &mut Ui, icon: Icon, tint: eframe::egui::Color32, text: &str, buttons: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(header_background(ui))
        .corner_radius(CornerRadius::same(radius::S))
        .inner_margin(Margin { left: spacing::M as i8, right: spacing::S as i8, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing::S;
                icons::show(ui, icon, 15.0, tint);
                ui.label(RichText::new(text).size(TEXT_SECONDARY).strong());
                crate::ui::widgets::right_aligned(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = spacing::XS;
                    buttons(ui);
                });
            });
        });
    ui.add_space(spacing::S);
}
