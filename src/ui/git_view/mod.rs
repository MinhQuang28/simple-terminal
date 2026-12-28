//! The Git view, laid out like Git Plus: a toolbar (view picker, sync button) over two rounded
//! panels — the changes list with the commit box at its foot, resizable, and the selected
//! file's diff — with failures and Undo floating at the bottom. It covers the repo's tabs and has
//! none of its own.

mod branch_button;
pub(super) mod colors;
mod commit_box;
mod commit_fields;
mod commit_menu;
mod commit_row;
mod diff_header;
mod diff_lines;
mod diff_pane;
mod file_list;
mod file_menu;
mod file_row;
mod history_detail;
mod history_list;
mod line_staging;
mod merge_dialog;
mod overlays;
mod status_header;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_branch_button;
mod toolbar;

use eframe::egui::{
    Align, Color32, CornerRadius, CursorIcon, FontId, Id, Layout, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use self::colors::{radius, spacing};
use self::icons::Icon;
use super::Action;
use super::design::{TEXT_SECONDARY, on_color};
use super::dialog_kit::{self, Tone};
use super::icons;
use super::workspace::Workspace;
use crate::git_plus::ops::GitOp;
use crate::git_view_store::{GitTab, RepoGit};
use crate::model::Repo;

/// The changes panel's width, as Git Plus's `ResizableColumn` starts and bounds it.
const COLUMN: f32 = 320.0;
const COLUMN_RANGE: (f32, f32) = (260.0, 520.0);

pub fn show(ui: &mut Ui, ws: &mut Workspace<'_>, repo: &Repo) {
    let area = ui.available_rect_before_wrap();
    ui.allocate_rect(area, Sense::hover());
    let Some(status) = ws.git.status(&repo.path) else {
        let mut child = ui.new_child(UiBuilder::new().max_rect(area.shrink(spacing::M)));
        child.label(
            RichText::new("Not a git repository").size(TEXT_SECONDARY).color(colors::secondary(&child)),
        );
        return;
    };
    ws.git_views.update(repo.id, &repo.path, status.generation);
    let state = ws.git_views.repo(repo.id);
    let inner = area.shrink(spacing::S);

    let bar = Rect::from_min_size(inner.min, vec2(inner.width(), toolbar::HEIGHT));
    let mut bar_ui =
        ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)));
    toolbar::show(&mut bar_ui, repo, &status, state, ws.actions);

    let body = inner.with_min_y(bar.bottom() + spacing::S);
    let width = column_width(ui, body);
    let left = body.with_max_x(body.left() + width);
    let right = body.with_min_x(left.right() + spacing::S);
    panel(ui, left);
    panel(ui, right);
    let mut diff_ui =
        ui.new_child(UiBuilder::new().max_rect(right.shrink(1.0)).layout(Layout::top_down(Align::Min)));
    diff_ui.set_clip_rect(right.shrink2(vec2(1.0, radius::L as f32 / 2.0)).with_min_y(right.top() + 1.0));
    match state.tab {
        GitTab::Changes => {
            let settings = &ws.state.settings;
            let defaults = commit_box::Defaults {
                summary: &settings.commit_summary,
                description: &settings.commit_description,
            };
            changes_panel(ui, left.shrink(1.0), repo, state, &status, &defaults, ws.actions);
            diff_pane::show(&mut diff_ui, repo, state, ws.actions);
        }
        GitTab::History => {
            history_panel(ui, left.shrink(1.0), repo, &mut state.history, ws.actions);
            history_detail::show(&mut diff_ui, repo, &mut state.history);
            commit_menu::dialog(ui, repo, &mut state.history, ws.actions);
        }
    }
    overlays::show(ui, area, repo, state, ws.actions);
    confirm_discard(ui, repo, state, ws.actions);
    merge_dialog::show(ui, repo, &mut state.merge, state.busy.is_some(), ws.actions);
}

/// Git Plus's `.panel()`: a rounded block a shade above the window, with a hairline edge.
fn panel(ui: &Ui, rect: Rect) {
    let r = CornerRadius::same(radius::L);
    ui.painter().rect(
        rect,
        r,
        colors::panel_background(ui),
        Stroke::new(1.0, colors::separator(ui)),
        StrokeKind::Inside,
    );
}

/// The changes panel's width, dragged at the gap beside it and kept for the session.
fn column_width(ui: &Ui, body: Rect) -> f32 {
    let id = Id::unique("git-view-column");
    let max = COLUMN_RANGE.1.min(body.width() / 2.0).max(COLUMN_RANGE.0);
    let width: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(COLUMN).clamp(COLUMN_RANGE.0, max);
    let handle = Rect::from_min_size(pos2(body.left() + width, body.top()), vec2(spacing::S, body.height()));
    let response =
        ui.interact(handle, id.with("handle"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    let width = (width + response.drag_delta().x).clamp(COLUMN_RANGE.0, max);
    ui.data_mut(|d| d.insert_temp(id, width));
    width
}

/// Attention header, sections, and the commit box at the foot under a separator.
fn changes_panel(
    ui: &mut Ui,
    rect: Rect,
    repo: &Repo,
    state: &mut RepoGit,
    status: &crate::git_status::GitStatus,
    defaults: &commit_box::Defaults,
    actions: &mut Vec<Action>,
) {
    // The commit box sits at the foot, as tall as it was last frame.
    let height_id = Id::unique(("git-commit-height", repo.id));
    let height: f32 = ui.data(|d| d.get_temp(height_id)).unwrap_or(190.0);
    let foot = rect.with_min_y(rect.bottom() - height);
    ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, colors::separator(ui)));
    let mut commit_ui =
        ui.new_child(UiBuilder::new().max_rect(foot.shrink(spacing::M)).layout(Layout::top_down(Align::Min)));
    commit_box::show(&mut commit_ui, repo, state, status, defaults, actions);
    let used = commit_ui.min_rect().height() + 2.0 * spacing::M;
    if (used - height).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(height_id, used));
        ui.ctx().request_repaint();
    }

    let top = rect.with_max_y(foot.top()).shrink2(vec2(spacing::S, spacing::S));
    let mut list = ui.new_child(UiBuilder::new().max_rect(top).layout(Layout::top_down(Align::Min)));
    let tree = state.tree.clone();
    let conflicts = tree.as_ref().map_or(0, |t| t.conflicted.len());
    let progress = state.progress.clone();
    status_header::show(&mut list, repo, status, progress.as_ref(), conflicts, state.busy.is_some(), actions);
    if tree.as_ref().is_some_and(|t| !t.is_empty()) {
        file_list::filter(&mut list, state);
        list.add_space(spacing::XS);
    }
    ScrollArea::vertical().id_salt(("git-files", repo.id)).auto_shrink(false).show(
        &mut list,
        |ui| match &tree {
            Some(tree) => {
                file_list::show(ui, repo, state, tree, actions);
                if tree.is_empty() {
                    ui.add_space(ui.available_height() / 2.0 - 20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No local changes").color(colors::secondary(ui)))
                    });
                }
            }
            None => drop(ui.label(RichText::new("Reading changes…").color(colors::secondary(ui)))),
        },
    );
}

/// The commit list over the selected commit's files, as Git Plus lays them by default.
fn history_panel(
    ui: &mut Ui,
    rect: Rect,
    repo: &Repo,
    h: &mut crate::git_view_history::History,
    actions: &mut Vec<Action>,
) {
    let split = rect.top() + rect.height() * 0.6;
    let list = Rect::from_min_max(rect.min, pos2(rect.right(), split)).shrink(spacing::S);
    let mut list_ui = ui.new_child(UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)));
    history_list::show(&mut list_ui, repo, h, actions);
    ui.painter().hline(rect.x_range(), split, Stroke::new(1.0, colors::separator(ui)));
    let files = Rect::from_min_max(pos2(rect.left(), split + 1.0), rect.max)
        .shrink2(vec2(0.0, radius::L as f32 / 2.0));
    let mut files_ui = ui.new_child(UiBuilder::new().max_rect(files).layout(Layout::top_down(Align::Min)));
    files_ui.set_clip_rect(files);
    history_detail::files(&mut files_ui, repo, h);
}

/// Asks before discarding: the changes can still be brought back with Undo right after.
fn confirm_discard(ui: &Ui, repo: &Repo, state: &mut RepoGit, actions: &mut Vec<Action>) {
    let Some(files) = state.confirm_discard.clone() else { return };
    if files.is_empty() {
        state.confirm_discard = None;
        return;
    }
    let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    paths.dedup();
    let response = dialog_kit::modal(ui.ctx(), |ui| {
        let title = match paths.len() {
            1 => format!("Discard changes to {}?", paths[0]),
            n => format!("Discard changes to {n} files?"),
        };
        dialog_kit::title(ui, &title);
        dialog_kit::description(ui, "Untracked files are deleted. You can undo this right after.");
        dialog_kit::footer(ui, &[("Discard", Tone::Destructive)], true)
    });
    if response.inner.action == Some(0) {
        actions.push(Action::Git { repo: repo.id, op: GitOp::Discard(files) });
        state.confirm_discard = None;
    } else if response.inner.cancel || response.should_close() {
        state.confirm_discard = None;
    }
}

/// A small capsule button (Git Plus's `.controlSize(.small)`), accent-filled when `prominent`.
pub(super) fn small_button(ui: &mut Ui, label: &str, prominent: bool) -> Response {
    let font = FontId::proportional(12.5);
    let text = ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 20.0, 24.0), Sense::click());
    let enabled = ui.is_enabled();
    let (fill, ink) = match prominent {
        true => (colors::accent(ui), on_color(colors::accent(ui))),
        false => (colors::header_background(ui), ui.visuals().text_color()),
    };
    let fill = if enabled && response.hovered() { fill.lerp_to_gamma(Color32::WHITE, 0.08) } else { fill };
    let dim = if enabled { 1.0 } else { 0.45 };
    let stroke = if prominent { Stroke::NONE } else { Stroke::new(1.0, colors::separator(ui)) };
    ui.painter().rect(rect, CornerRadius::same(12), fill.gamma_multiply(dim), stroke, StrokeKind::Inside);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, ink.gamma_multiply(dim));
    response
}

/// Git Plus's `HunkActionButton`: icon and a short label in a small glass capsule.
pub(super) fn hunk_button(ui: &mut Ui, icon: Icon, label: &str, tint: Option<Color32>) -> Response {
    let ink = tint.unwrap_or(ui.visuals().text_color());
    let font = FontId::proportional(11.0);
    let text = ui.painter().layout_no_wrap(label.to_string(), font, ink);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 32.0, 20.0), Sense::click());
    let fill =
        if response.hovered() { colors::bar_hover(ui) } else { ui.visuals().window_fill.gamma_multiply(0.7) };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        fill,
        Stroke::new(1.0, colors::separator(ui)),
        StrokeKind::Inside,
    );
    icons::paint(
        ui,
        Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(12.0, 12.0)),
        icon,
        ink,
    );
    ui.painter().galley(pos2(rect.left() + 24.0, rect.center().y - text.size().y / 2.0), text, ink);
    response
}
