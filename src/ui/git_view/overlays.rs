//! Git Plus's floating layer at the bottom of the view: the failure banner (what went wrong,
//! git's output under Show Details, one-click fixes) and the toast that offers Undo.

use eframe::egui::{Align2, Area, Frame, Margin, Order, Rect, RichText, ScrollArea, Ui, pos2};

use super::colors::{self, git_colors, radius, spacing};
use super::icons::{self, Icon};
use crate::git_plus::explain::Fix;
use crate::git_plus::ops::GitOp;
use crate::git_view_store::RepoGit;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::{TEXT_BODY, TEXT_SECONDARY};

pub(super) fn show(ui: &mut Ui, area: Rect, repo: &Repo, state: &mut RepoGit, actions: &mut Vec<Action>) {
    if state.error.is_some() {
        failure(ui, area, repo, state, actions);
    } else if state.undo.is_some() {
        toast(ui, area, repo, state, actions);
    }
}

/// Floats `add` in a framed card centred above the bottom of `area`. An `Area` pivoted on its
/// bottom edge, so the card grows upward while its content still lays out top to bottom.
fn floating(
    ui: &mut Ui,
    area: Rect,
    id: eframe::egui::Id,
    width: f32,
    tint: Option<eframe::egui::Color32>,
    (round, margin): (u8, Margin),
    add: impl FnOnce(&mut Ui),
) {
    let width = width.min(area.width() - 2.0 * spacing::L);
    let fill = ui.visuals().window_fill;
    let fill = tint.map_or(fill, |t| fill.lerp_to_gamma(t, 0.18));
    let frame = Frame::new()
        .fill(fill)
        .stroke(eframe::egui::Stroke::new(1.0, colors::separator(ui)))
        .corner_radius(round)
        .inner_margin(margin)
        .shadow(ui.visuals().popup_shadow);
    Area::new(id)
        .order(Order::Middle)
        .fixed_pos(pos2(area.center().x, area.bottom() - 20.0))
        .pivot(Align2::CENTER_BOTTOM)
        .constrain_to(area)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.set_max_width(width);
            frame.show(ui, add);
        });
}

fn failure(ui: &mut Ui, area: Rect, repo: &Repo, state: &mut RepoGit, actions: &mut Vec<Action>) {
    let Some(error) = state.error.clone() else { return };
    let red = git_colors(ui).deleted;
    let details_id = ui.scope_id().with(("git-failure-details", repo.id));
    let mut details: bool = ui.data(|d| d.get_temp(details_id).unwrap_or(false));
    let mut dismiss = false;
    let id = ui.scope_id().with(("git-failure", repo.id));
    floating(ui, area, id, 560.0, Some(red), (radius::L, Margin::same(spacing::M as i8)), |ui| {
        ui.set_width(ui.max_rect().width());
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Error, 18.0, red);
            ui.vertical(|ui| {
                ui.label(RichText::new(&error.title).size(TEXT_BODY).strong());
                ui.label(RichText::new(&error.hint).size(TEXT_SECONDARY).color(colors::secondary(ui)));
            });
            crate::ui::widgets::right_aligned(ui, |ui| {
                dismiss = icons::button(ui, Icon::Close, "Dismiss").clicked()
            });
        });
        if details {
            Frame::new()
                .fill(colors::header_background(ui))
                .corner_radius(radius::S)
                .inner_margin(spacing::S)
                .show(ui, |ui| {
                    ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                        ui.label(RichText::new(&error.detail).size(TEXT_SECONDARY).monospace());
                    });
                });
        }
        ui.horizontal(|ui| {
            if super::small_button(ui, if details { "Hide Details" } else { "Show Details" }, false).clicked()
            {
                details = !details;
            }
            if super::small_button(ui, "Copy", false).clicked() {
                ui.ctx().copy_text(error.detail.clone());
            }
            crate::ui::widgets::right_aligned(ui, |ui| {
                for (index, fix) in error.fixes.iter().enumerate().rev() {
                    if super::small_button(ui, &fix.label(), index == 0).clicked() && state.busy.is_none() {
                        actions.push(Action::Git {
                            repo: repo.id,
                            op: match fix {
                                Fix::Sync(sync) => GitOp::Sync(sync.clone()),
                                Fix::RemoveLock(path) => GitOp::RemoveLock(path.clone()),
                            },
                        });
                    }
                }
            });
        });
    });
    ui.data_mut(|d| d.insert_temp(details_id, details));
    if dismiss {
        state.error = None;
    }
}

/// "✓ Committed 1a2b3c | Undo  ✕" in a capsule; it stays until used, dismissed or replaced.
fn toast(ui: &mut Ui, area: Rect, repo: &Repo, state: &mut RepoGit, actions: &mut Vec<Action>) {
    let Some(undo) = state.undo.clone() else { return };
    let mut dismiss = false;
    let id = ui.scope_id().with(("git-undo", repo.id));
    floating(ui, area, id, 520.0, None, (22, Margin::symmetric(spacing::L as i8, 10)), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = spacing::S;
            icons::show(ui, Icon::Clean, 16.0, git_colors(ui).added);
            ui.label(RichText::new(&undo.message).size(TEXT_BODY).strong());
            ui.separator();
            // An outlined pill in the accent, so "Undo" reads as the action it is.
            let accent = colors::accent(ui);
            let undo_button =
                crate::ui::widgets::tinted_text_button(ui, &undo.label, TEXT_BODY, accent, accent);
            if undo_button.clicked() && state.busy.is_none() {
                actions.push(Action::Git { repo: repo.id, op: undo.op.clone() });
                dismiss = true;
            }
            dismiss |= icons::button(ui, Icon::Close, "Dismiss").clicked();
        });
    });
    if dismiss {
        state.undo = None;
    }
}
