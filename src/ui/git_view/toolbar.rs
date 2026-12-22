//! Git Plus's toolbar over the panels: the view picker (Changes, History), the branch button,
//! and the sync button, which says what to do next (Pull 2, Push 1, Publish, Fetch) and keeps the
//! other ways to sync in its menu.

use eframe::egui::{
    Align2, CornerRadius, FontId, Popup, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};

use super::colors::{self, bar_hover, separator};
use super::icons::{self, Icon};
use crate::git_plus::ops::GitOp;
use crate::git_status::GitStatus;
use crate::git_sync::Sync;
use crate::git_view_store::{GitTab, RepoGit};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::TEXT_BODY;

pub const HEIGHT: f32 = 30.0;

pub(super) fn show(
    ui: &mut Ui,
    repo: &Repo,
    status: &GitStatus,
    state: &mut RepoGit,
    actions: &mut Vec<Action>,
) {
    // Straight into the bar's own row, one control high: a nested `horizontal` starts shorter
    // than the controls and pushes them down, leaving more room above the row than below it.
    ui.spacing_mut().item_spacing.x = crate::ui::design::space::S;
    let mut index = state.tab as usize;
    segmented(ui, &["Changes", "History"], &mut index);
    state.tab = if index == 1 { GitTab::History } else { GitTab::Changes };
    match &state.switching {
        Some(target) => super::branch_button::pending(ui, target),
        None => super::branch_button::show(ui, repo, &status.branch, &mut state.merge, actions),
    }
    sync_button(ui, repo, status, state.busy.as_deref(), actions);
}

/// A capsule of choices with the current one filled, like a segmented `Picker`.
pub(super) fn segmented(ui: &mut Ui, items: &[&str], current: &mut usize) {
    let font = FontId::proportional(TEXT_BODY);
    let widths: Vec<f32> = items
        .iter()
        .map(|t| {
            ui.painter().layout_no_wrap(t.to_string(), font.clone(), ui.visuals().text_color()).size().x
                + 28.0
        })
        .collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, HEIGHT), Sense::hover());
    capsule(ui, rect);
    let mut x = rect.left() + 3.0;
    for (index, (item, width)) in items.iter().zip(&widths).enumerate() {
        let cell = Rect::from_min_size(eframe::egui::pos2(x, rect.top() + 3.0), vec2(*width, HEIGHT - 6.0));
        let response = ui.interact(cell, ui.scope_id().with(("segment", index)), Sense::click());
        if response.clicked() {
            *current = index;
        }
        let r = CornerRadius::same(((HEIGHT - 6.0) / 2.0) as u8);
        let on = index == *current;
        if on {
            ui.painter().rect_filled(cell, r, selected_fill(ui));
        } else if response.hovered() {
            ui.painter().rect_filled(cell, r, bar_hover(ui));
        }
        // The picked view in full ink, the other muted until hovered, as in every switch.
        let ink =
            if on || response.hovered() { ui.visuals().strong_text_color() } else { colors::secondary(ui) };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *item, font.clone(), ink);
        response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
        x += width;
    }
}

/// The pill every toolbar control sits in: the raised fill of a secondary button, so the view
/// switch, the branch and the sync button read as one row of the app's own buttons.
pub(super) fn capsule(ui: &Ui, rect: Rect) {
    let radius = CornerRadius::same((rect.height() / 2.0) as u8);
    ui.painter().rect(rect, radius, crate::ui::design::raised_fill(ui), Stroke::NONE, StrokeKind::Inside);
}

/// The picked segment, raised out of its capsule as in the app's other switches.
fn selected_fill(ui: &Ui) -> eframe::egui::Color32 {
    let visuals = ui.visuals();
    visuals.window_fill.lerp_to_gamma(visuals.text_color(), 0.24)
}

/// The next step for the branch, with its icon.
fn suggestion(status: &GitStatus) -> (Icon, String, Sync) {
    match Sync::of(status) {
        Some(Sync::Pull) => (Icon::Pull, format!("Pull {}", status.behind), Sync::Pull),
        Some(Sync::Push) => (Icon::Push, format!("Push {}", status.ahead), Sync::Push),
        Some(Sync::Publish(remote)) => (Icon::Push, "Publish".into(), Sync::Publish(remote)),
        _ => (Icon::Fetch, "Fetch".into(), Sync::Fetch),
    }
}

/// `[↓ Pull 2 | ⌄]`: the main half runs the suggestion, the chevron opens every sync action.
fn sync_button(ui: &mut Ui, repo: &Repo, status: &GitStatus, busy: Option<&str>, actions: &mut Vec<Action>) {
    let (icon, label, next) = suggestion(status);
    let font = FontId::proportional(TEXT_BODY);
    let text = ui.painter().layout_no_wrap(label, font, ui.visuals().strong_text_color());
    let main_width = 12.0 + 18.0 + 6.0 + text.size().x + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(main_width + 34.0, HEIGHT), Sense::hover());
    capsule(ui, rect);
    let main = rect.with_max_x(rect.left() + main_width);
    let more = rect.with_min_x(main.right());
    let main_response = half(ui, main, repo, "sync-main").on_hover_text(busy.unwrap_or_default());
    let more_response = half(ui, more, repo, "sync-more");
    ui.painter().vline(main.right(), main.y_range().shrink(7.0), Stroke::new(1.0, separator(ui)));
    let ink = if busy.is_some() { colors::secondary(ui) } else { ui.visuals().strong_text_color() };
    let icon_rect = Rect::from_center_size(main.left_center() + vec2(12.0 + 9.0, 0.0), vec2(18.0, 18.0));
    match busy {
        // While git runs the label stays; the icon turns instead, one turn a second.
        Some(_) => {
            let angle = ui.input(|i| i.time) as f32 * std::f32::consts::TAU;
            icons::paint_rotated(ui, icon_rect, Icon::Fetch, ink, angle);
            ui.ctx().request_repaint();
        }
        None => icons::paint(ui, icon_rect, icon, ink),
    }
    ui.painter().galley(main.left_center() + vec2(36.0, -text.size().y / 2.0), text, ink);
    icons::paint(
        ui,
        Rect::from_center_size(more.center(), vec2(14.0, 14.0)),
        Icon::ChevronDown,
        colors::secondary(ui),
    );
    let sync = |sync| Action::Git { repo: repo.id, op: GitOp::Sync(sync) };
    if main_response.clicked() && busy.is_none() {
        actions.push(sync(next));
    }
    Popup::menu(&more_response).show(|ui| {
        ui.set_min_width(200.0);
        let mut item = |ui: &mut Ui, label: &str, action: Sync| {
            if ui.add_enabled(busy.is_none(), eframe::egui::Button::new(label)).clicked() {
                actions.push(sync(action));
            }
        };
        item(ui, "Fetch", Sync::Fetch);
        ui.separator();
        item(ui, "Pull (Rebase)", Sync::PullRebase);
        item(ui, "Pull (Merge)", Sync::PullMerge);
        ui.separator();
        match (status.upstream, status.publish_to.clone()) {
            (false, Some(remote)) => item(ui, "Publish Branch", Sync::Publish(remote)),
            _ => item(ui, "Push", Sync::Push),
        }
        if status.upstream {
            item(ui, "Force Push (with Lease)", Sync::ForcePush);
        }
    });
}

fn half(ui: &mut Ui, rect: Rect, repo: &Repo, name: &str) -> Response {
    let response = ui
        .interact(rect, ui.scope_id().with((name, repo.id)), Sense::click())
        .on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    if response.hovered() {
        ui.painter().rect_filled(
            rect.shrink(2.0),
            CornerRadius::same(((rect.height() - 4.0) / 2.0) as u8),
            bar_hover(ui),
        );
    }
    response
}
