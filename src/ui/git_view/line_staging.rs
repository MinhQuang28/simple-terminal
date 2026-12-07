//! Staging, unstaging or discarding picked diff lines or a whole hunk as partial patches, and
//! Git Plus's floating bar for the picked lines.

use std::collections::HashSet;

use eframe::egui::{Align, Frame, Key, Layout, Margin, Rect, RichText, Ui, UiBuilder, vec2};

use super::colors::{self, git_colors};
use super::diff_lines::{Kind, Row};
use super::icons::{self, Icon};
use crate::git_plus::ops::GitOp;
use crate::git_plus::patch;
use crate::git_plus::working_tree::{Area, ChangedFile};
use crate::git_view_store::RepoGit;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::dialog_kit::{self, Tone};

#[derive(Clone, Copy)]
pub(super) enum HunkAction {
    Stage,
    Unstage,
    Discard,
}

/// Toggles line `id`; with ⇧ selects every change line from the last picked one to it.
pub(super) fn pick_line(state: &mut RepoGit, rows: &[Row], id: usize, extend: bool) {
    let anchor = state.lines.iter().max().copied();
    match (extend, anchor) {
        (true, Some(anchor)) => {
            let (from, to) = (anchor.min(id), anchor.max(id));
            let changed = rows.iter().filter(|r| matches!(r.kind, Kind::Added | Kind::Removed));
            state.lines.extend(changed.map(|r| r.id).filter(|i| (from..=to).contains(i)));
        }
        _ => {
            if !state.lines.remove(&id) {
                state.lines.insert(id);
            }
        }
    }
}

/// "3 lines selected | Discard  [Stage Lines]  ✕" floating at the bottom of the diff; Esc clears.
pub(super) fn floating_bar(
    ui: &mut Ui,
    panel: Rect,
    repo: &Repo,
    state: &mut RepoGit,
    file: &ChangedFile,
    raw: &str,
    actions: &mut Vec<Action>,
) {
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        state.lines.clear();
        return;
    }
    let slot =
        Rect::from_center_size(panel.center_bottom() - vec2(0.0, 40.0), vec2(panel.width().min(460.0), 48.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(slot).layout(Layout::top_down(Align::Center)));
    let mut chosen = None;
    Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(eframe::egui::Stroke::new(1.0, colors::separator(ui)))
        .corner_radius(22)
        .shadow(ui.visuals().popup_shadow)
        .inner_margin(Margin::symmetric(14, 8))
        .show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let n = state.lines.len();
                ui.label(
                    RichText::new(format!("{n} line{} selected", if n == 1 { "" } else { "s" })).strong(),
                );
                ui.separator();
                if file.area == Area::Staged {
                    if dialog_kit::button(ui, "Unstage Lines", Tone::Primary).clicked() {
                        chosen = Some(HunkAction::Unstage);
                    }
                } else {
                    if file.status != '?'
                        && super::hunk_button(ui, Icon::Close, "Discard", Some(git_colors(ui).deleted))
                            .clicked()
                    {
                        chosen = Some(HunkAction::Discard);
                    }
                    if dialog_kit::button(ui, "Stage Lines", Tone::Primary).clicked() {
                        chosen = Some(HunkAction::Stage);
                    }
                }
                if icons::button(ui, Icon::Close, "Clear selection (Esc)").clicked() {
                    state.lines.clear();
                }
            });
        });
    if let Some(op) = chosen.and_then(|action| patch_op(file, raw, &state.lines, action)) {
        actions.push(Action::Git { repo: repo.id, op });
    }
}

pub(super) fn patch_op(
    file: &ChangedFile,
    raw: &str,
    lines: &HashSet<usize>,
    action: HunkAction,
) -> Option<GitOp> {
    let (cached, reverse) = match action {
        HunkAction::Stage => (true, false),
        HunkAction::Unstage => (true, true),
        HunkAction::Discard => (false, true),
    };
    let patch = patch::build(raw, lines, reverse)?;
    Some(GitOp::Patch { file: file.clone(), patch, cached, reverse })
}
