//! Git Plus's Changes list: a filter capsule, Conflicts / Staged / Changes sections with their
//! uppercase headers and count badges, and the rows. Click selects (⌘ adds, ⇧ extends),
//! double-click or the row button stages and unstages, Space does it for the selection and ⌫
//! discards it after asking. Right-click for the same and more.

use eframe::egui::{
    Align2, CornerRadius, FontId, Key, Popup, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2,
};

use super::colors::{self, spacing};
use super::file_row;
use super::icons::{self, Icon};
use crate::git_plus::ops::GitOp;
use crate::git_plus::working_tree::{Area, ChangedFile, WorkingTree};
use crate::git_view_store::{FileId, RepoGit, file_id};
use crate::model::Repo;
use crate::ui::context_menu::Item;
use crate::ui::Action;

/// The filter field, as a capsule; shown while there are changes.
pub fn filter(ui: &mut Ui, state: &mut RepoGit) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover()).0;
    let r = CornerRadius::same(14);
    ui.painter().rect(
        rect,
        r,
        colors::header_background(ui),
        Stroke::new(1.0, colors::separator(ui)),
        StrokeKind::Inside,
    );
    let field = TextEdit::singleline(&mut state.filter)
        .hint_text("Filter")
        .frame(eframe::egui::Frame::NONE)
        .desired_width(rect.width() - 24.0);
    ui.put(rect.shrink2(vec2(12.0, 4.0)), field);
}

/// The folder every change lives in, when there is exactly one (and it isn't the root): shown
/// once above the list instead of under each row.
pub fn shared_folder(tree: &WorkingTree) -> Option<String> {
    let mut all = [&tree.conflicted, &tree.staged, &tree.unstaged].into_iter().flatten();
    let dir = all.next()?.path.rsplit_once('/')?.0.to_string();
    all.all(|f| f.path.rsplit_once('/').is_some_and(|(d, _)| d == dir)).then_some(dir)
}

pub fn show(ui: &mut Ui, repo: &Repo, state: &mut RepoGit, tree: &WorkingTree, actions: &mut Vec<Action>) {
    let op = |op| Action::Git { repo: repo.id, op };
    let filter = state.filter.to_lowercase();
    let keep = |files: &[ChangedFile]| -> Vec<ChangedFile> {
        files
            .iter()
            .filter(|f| filter.is_empty() || f.path.to_lowercase().contains(&filter))
            .cloned()
            .collect()
    };
    let (conflicted, staged, unstaged) = (keep(&tree.conflicted), keep(&tree.staged), keep(&tree.unstaged));
    let shared = shared_folder(tree);
    if let Some(dir) = &shared {
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Folder, 13.0, colors::secondary(ui));
            ui.label(RichText::new(dir).size(11.5).color(colors::secondary(ui)));
        })
        .response
        .on_hover_text(format!("All changed files are in {dir}/"));
    }
    let shows_folder = shared.is_none();
    if !conflicted.is_empty() {
        header(ui, "Conflicts", conflicted.len(), |_| {});
        rows(ui, repo, state, &conflicted, shows_folder, actions);
    }
    // Hidden while nothing is staged, as in Git Plus.
    if !staged.is_empty() {
        header(ui, "Staged", staged.len(), |ui| {
            if icons::button(ui, Icon::Minus, "Unstage all").clicked() {
                actions.push(op(GitOp::UnstageAll));
            }
        });
        rows(ui, repo, state, &staged, shows_folder, actions);
    }
    let mut discard_all = false;
    header(ui, "Changes", unstaged.len(), |ui| {
        if !tree.is_empty() {
            let more = icons::button(ui, Icon::More, "More");
            Popup::menu(&more).show(|ui| {
                discard_all = Item::new(Icon::Trash, "Discard All Changes…").danger().clicked(ui);
            });
        }
        if !tree.unstaged.is_empty() && icons::button(ui, Icon::Plus, "Stage all").clicked() {
            actions.push(op(GitOp::StageAll));
        }
    });
    rows(ui, repo, state, &unstaged, shows_folder, actions);
    if discard_all {
        state.confirm_discard = Some(tree.unstaged.iter().chain(&tree.staged).cloned().collect());
    }
    keys(ui, repo, state, tree, actions);
}

/// `STAGED (2)` in small caps with a count capsule, its buttons at the right.
fn header(ui: &mut Ui, title: &str, count: usize, buttons: impl FnOnce(&mut Ui)) {
    ui.add_space(spacing::XS);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let secondary = colors::secondary(ui);
    let text = ui.painter().layout_no_wrap(title.to_uppercase(), FontId::proportional(11.0), secondary);
    let x = rect.left() + 4.0;
    let text_width = text.size().x;
    ui.painter().galley(eframe::egui::pos2(x, rect.center().y - text.size().y / 2.0), text, secondary);
    let count = ui.painter().layout_no_wrap(count.to_string(), FontId::proportional(11.0), secondary);
    let badge = Rect::from_min_size(
        eframe::egui::pos2(x + text_width + 6.0, rect.center().y - 8.0),
        vec2(count.size().x + 12.0, 16.0),
    );
    ui.painter().rect_filled(badge, CornerRadius::same(8), secondary.gamma_multiply(0.18));
    ui.painter().text(
        badge.center(),
        Align2::CENTER_CENTER,
        count.text(),
        FontId::proportional(11.0),
        secondary,
    );
    let mut child = ui.new_child(
        eframe::egui::UiBuilder::new()
            .max_rect(rect.with_min_x(badge.right()))
            .layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 2.0;
    buttons(&mut child);
}

fn rows(
    ui: &mut Ui,
    repo: &Repo,
    state: &mut RepoGit,
    files: &[ChangedFile],
    shows_folder: bool,
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.y = 1.0;
    for file in files {
        let id = file_id(file);
        let selected = state.selected.contains(&id);
        let response = file_row::show(ui, file, selected, shows_folder);
        let row = &response.row;
        if response.toggle || (row.double_clicked() && file.area != Area::Conflicted) {
            actions.push(Action::Git { repo: repo.id, op: toggle_op(file.area, vec![file.clone()]) });
        } else if row.clicked() {
            click(ui, state, files, id);
        }
        row.context_menu(|ui| super::file_menu::show(ui, repo, state, file, actions));
    }
}

/// Selection as in Finder: plain click selects one, ⌘ toggles, ⇧ extends within the section.
fn click(ui: &Ui, state: &mut RepoGit, files: &[ChangedFile], id: FileId) {
    let modifiers = ui.input(|i| i.modifiers);
    if modifiers.command {
        match state.selected.iter().position(|s| *s == id) {
            Some(index) => drop(state.selected.remove(index)),
            None => state.selected.push(id),
        }
    } else if modifiers.shift
        && let Some(anchor) = state.selected.last().and_then(|a| files.iter().position(|f| file_id(f) == *a))
        && let Some(target) = files.iter().position(|f| file_id(f) == id)
    {
        let (from, to) = (anchor.min(target), anchor.max(target));
        state.selected = files[from..=to].iter().map(file_id).collect();
        if target < anchor {
            state.selected.reverse();
        }
    } else {
        state.selected = vec![id];
    }
}

fn toggle_op(area: Area, files: Vec<ChangedFile>) -> GitOp {
    if area == Area::Staged { GitOp::Unstage(files) } else { GitOp::Stage(files) }
}

/// Space stages or unstages the selection and ⌫ asks to discard it, while no field has focus.
fn keys(ui: &Ui, repo: &Repo, state: &mut RepoGit, tree: &WorkingTree, actions: &mut Vec<Action>) {
    if state.selected.is_empty() || ui.memory(|m| m.focused().is_some()) {
        return;
    }
    let files = super::file_menu::targets(state, tree, None);
    let Some(area) = files.first().map(|f| f.area) else { return };
    if ui.input(|i| i.key_pressed(Key::Space)) && area != Area::Conflicted {
        let same: Vec<ChangedFile> = files.iter().filter(|f| f.area == area).cloned().collect();
        actions.push(Action::Git { repo: repo.id, op: toggle_op(area, same) });
    }
    if ui.input(|i| i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete)) {
        state.confirm_discard = Some(files.into_iter().filter(|f| f.area != Area::Conflicted).collect());
    }
}
