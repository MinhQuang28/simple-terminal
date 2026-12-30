//! Git Plus's "Current Branch" button: the branch name, large, in a capsule. Clicked, it lists the
//! branches to switch to (or a new one to create from the filter), each with a menu to merge or
//! rebase, and offers "Merge into <branch>…" at its foot.

use eframe::egui::{
    Align, Align2, Button, FontId, Key, Layout, Popup, PopupCloseBehavior, Rect, RectAlign, Response,
    RichText, ScrollArea, Sense, TextEdit, Ui, vec2,
};

use super::colors::{self, spacing};
use super::icons::{self, Icon};
use super::toolbar::{HEIGHT, capsule};
use crate::git_plus::branches::{self, BranchList, Strategy};
use crate::git_plus::ops::GitOp;
use crate::git_view_merge::MergeDialog;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::background_read;
use crate::ui::context_menu::{Item, divider};
use crate::ui::design::{MENU_PADDING, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, surface_frame};
use crate::ui::spinner::{loading_spinner, loading_spinner_at};

const POPUP_WIDTH: f32 = 340.0;
const LIST_HEIGHT: f32 = 340.0;
/// The spinner while the branches are read for the first time.
const LOADING: f32 = 14.0;

pub(super) fn show(
    ui: &mut Ui,
    repo: &Repo,
    branch: &str,
    merge: &mut Option<MergeDialog>,
    actions: &mut Vec<Action>,
) {
    // egui remembers one open popup at a time, and a branch's right-click menu is one: the list
    // keeps its own state, so the menu opens over it instead of replacing it. It holds the pass
    // that last drew the list, so one left behind with the Git view doesn't come back with it.
    let open_id = ui.scope_id().with(("branches-open", repo.id));
    let pass = ui.ctx().cumulative_pass_nr();
    let was_open = ui.data(|d| d.get_temp::<u64>(open_id)).is_some_and(|drawn| drawn + 1 >= pass);
    let response = button(ui, branch, was_open, false);
    let popup_id = Popup::default_response_id(&response);
    let (list_id, filter_id) = (popup_id.with(("branches", repo.id)), popup_id.with("filter"));
    let open = was_open != response.clicked();
    if !open {
        background_read::closed(ui, list_id);
        ui.data_mut(|d| {
            d.remove::<u64>(open_id);
            d.remove::<String>(filter_id);
        });
        return;
    }
    // A click while a branch's menu is open belongs to that menu.
    let menu_open = was_open && Popup::is_any_open(ui.ctx());
    let mut done = false;
    let shown = Popup::from_response(&response)
        .open(true)
        .align(RectAlign::BOTTOM_START)
        .gap(6.0)
        .layout(Layout::top_down_justified(Align::Min))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(surface_frame(ui.visuals(), MENU_PADDING))
        .width(POPUP_WIDTH)
        .show(|ui| {
            let path = repo.path.clone();
            let list = background_read::latest(ui, list_id, move || branches::list(&path));
            let mut filter = ui.data_mut(|d| d.get_temp::<String>(filter_id)).unwrap_or_default();
            let field = ui.add(
                TextEdit::singleline(&mut filter)
                    .hint_text("Filter or create branch")
                    .margin(vec2(8.0, 6.0))
                    .desired_width(f32::INFINITY),
            );
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            ui.add_space(spacing::XS);
            let list = match list.as_deref() {
                Some(Ok(list)) => list,
                None => {
                    ui.vertical_centered(|ui| loading_spinner(ui, LOADING));
                    return;
                }
                Some(Err(err)) => {
                    ui.label(RichText::new(err).size(TEXT_SECONDARY).color(colors::secondary(ui)));
                    return;
                }
            };
            let current = list.current.clone().unwrap_or_else(|| branch.to_string());
            let name = filter.trim();
            let creatable = !name.is_empty() && !name.contains(' ') && !list.local.iter().any(|b| b == name);
            if creatable
                && (row(
                    ui,
                    Icon::Plus,
                    &format!("Create branch “{name}”"),
                    Some(&format!("from {current}")),
                    false,
                )
                .clicked()
                    || entered)
            {
                actions.push(Action::SwitchBranch { repo: repo.id, branch: name.to_string(), create: true });
                done = true;
            }
            let query = name.to_lowercase();
            let matches = |b: &&String| query.is_empty() || b.to_lowercase().contains(&query);
            ScrollArea::vertical().max_height(LIST_HEIGHT).show(ui, |ui| {
                let local: Vec<&String> = list.local.iter().filter(matches).collect();
                if !local.is_empty() {
                    header(ui, "Local branches");
                }
                for name in local {
                    let is_current = *name == current;
                    let icon = if is_current { Icon::Check } else { Icon::Branch };
                    let detail = is_current.then_some("current");
                    let response = row(ui, icon, name, detail, is_current);
                    let mut switch = response.clicked() && !is_current && !menu_open;
                    response.context_menu(|ui| {
                        switch |=
                            !is_current && Item::new(Icon::Branch, &format!("Switch to {name}")).clicked(ui);
                        done |= branch_menu(ui, repo, name, list, !is_current, merge);
                    });
                    if switch {
                        actions.push(Action::SwitchBranch {
                            repo: repo.id,
                            branch: name.clone(),
                            create: false,
                        });
                        done = true;
                    }
                }
                let remote: Vec<&String> = list.remote_only().filter(matches).collect();
                if !remote.is_empty() {
                    header(ui, "Remote branches");
                }
                for name in remote {
                    let response = row(ui, Icon::Cloud, name, None, false);
                    let mut track = response.clicked() && !menu_open;
                    response.context_menu(|ui| {
                        track |= Item::new(Icon::Branch, "Check Out as Local Branch").clicked(ui);
                        done |= branch_menu(ui, repo, name, list, true, merge);
                    });
                    if track {
                        actions.push(Action::Git { repo: repo.id, op: GitOp::Track(name.clone()) });
                        done = true;
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Merge, 14.0, colors::accent(ui));
                let label = RichText::new(format!("Merge into {current}…")).color(colors::accent(ui));
                if ui.add(Button::new(label).frame(false)).clicked() {
                    let (repo, list) = (&repo.path, list.clone());
                    *merge = Some(MergeDialog::open(repo, list, None, Strategy::default(), ui.ctx()));
                    done = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let hint = RichText::new("Right-click a branch for more").size(TEXT_CAPTION);
                    crate::ui::widgets::hint_if_fits(ui, hint.color(colors::secondary(ui)));
                });
            });
        });
    done |= !menu_open && shown.is_some_and(|s| s.response.should_close());
    ui.data_mut(|d| {
        if done {
            d.remove::<u64>(open_id);
        } else {
            d.insert_temp(open_id, pass);
        }
    });
}

/// Merge, rebase and copy for `name`; merging and rebasing only when it isn't the current one.
/// True when one was picked.
fn branch_menu(
    ui: &mut Ui,
    repo: &Repo,
    name: &str,
    list: &BranchList,
    other: bool,
    merge: &mut Option<MergeDialog>,
) -> bool {
    let mut picked = false;
    if other {
        let current = list.current.as_deref().unwrap_or("HEAD");
        let ctx = ui.ctx().clone();
        let mut open = |strategy| {
            let branch = Some(name.to_string());
            *merge = Some(MergeDialog::open(&repo.path, list.clone(), branch, strategy, &ctx));
            picked = true;
        };
        if Item::new(Icon::Merge, &format!("Merge {name} into {current}…")).clicked(ui) {
            open(Strategy::Merge);
        }
        if Item::new(Icon::Push, &format!("Rebase {current} onto {name}…")).clicked(ui) {
            open(Strategy::Rebase);
        }
        divider(ui);
    }
    if Item::new(Icon::Copy, "Copy Name").clicked(ui) {
        ui.ctx().copy_text(name.to_string());
        picked = true;
    }
    picked
}

/// The button while git switches to `target`: its name already, dimmed, with a spinner for the
/// icon, and no menu to open.
pub(super) fn pending(ui: &mut Ui, target: &str) {
    button(ui, target, false, true).on_hover_text(format!("Switching to {target}…"));
}

/// The capsule: branch icon and the name, larger and bolder than the other toolbar labels.
fn button(ui: &mut Ui, branch: &str, open: bool, pending: bool) -> Response {
    let font = FontId::proportional(TEXT_BODY + 1.0);
    let ink = if pending { colors::secondary(ui) } else { ui.visuals().strong_text_color() };
    let text = ui.painter().layout_no_wrap(branch.to_string(), font, ink);
    // Icon, name, then a chevron that says it opens a menu.
    let width = 14.0 + 18.0 + 8.0 + text.size().x + 8.0 + 12.0 + 12.0;
    let sense = if pending { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), sense);
    capsule(ui, rect);
    if !pending && (response.hovered() || open) {
        ui.painter().rect_filled(rect.shrink(2.0), ((HEIGHT - 4.0) / 2.0) as u8, colors::bar_hover(ui));
    }
    let chevron = Rect::from_center_size(rect.right_center() - vec2(12.0 + 6.0, 0.0), vec2(12.0, 12.0));
    icons::paint(ui, chevron, Icon::ChevronDown, colors::secondary(ui));
    let icon = Rect::from_center_size(rect.left_center() + vec2(14.0 + 9.0, 0.0), vec2(18.0, 18.0));
    if pending {
        loading_spinner_at(ui, icon.shrink(2.0));
    } else {
        icons::paint(ui, icon, Icon::Branch, ink);
    }
    // Drawn twice a hair apart: egui has no semibold weight.
    let at = rect.left_center() + vec2(40.0, -text.size().y / 2.0);
    ui.painter().galley(at, text.clone(), ink);
    ui.painter().galley(at + vec2(0.4, 0.0), text, ink);
    if pending { response } else { response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand) }
}

fn header(ui: &mut Ui, title: &str) {
    ui.add_space(spacing::XS);
    let text = RichText::new(title.to_uppercase()).size(TEXT_CAPTION).strong();
    ui.label(text.color(colors::secondary(ui)));
}

/// A full-width row: icon, name, and a detail at the right.
fn row(ui: &mut Ui, icon: Icon, title: &str, detail: Option<&str>, lit: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, crate::ui::design::RADIUS_ROW, colors::row_hover(ui));
    }
    let tint = if lit { colors::accent(ui) } else { colors::secondary(ui) };
    let glyph = Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(15.0, 15.0));
    icons::paint(ui, glyph, icon, tint);
    let font = FontId::proportional(TEXT_BODY);
    let ink = ui.visuals().text_color();
    ui.painter().text(rect.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, title, font, ink);
    if let Some(detail) = detail {
        let font = FontId::proportional(TEXT_CAPTION);
        let at = rect.right_center() - vec2(8.0, 0.0);
        ui.painter().text(at, Align2::RIGHT_CENTER, detail, font, colors::secondary(ui));
    }
    response
}
