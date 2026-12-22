//! The changed-file context menu: stage or unstage the selection, pick a side of a conflict,
//! open or copy the path, discard.

use eframe::egui::Ui;

use crate::git_plus::ops::GitOp;
use crate::git_plus::working_tree::{Area, ChangedFile, WorkingTree};
use crate::git_view_store::{RepoGit, file_id};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::context_menu::{Item, divider};
use crate::ui::icons::Icon;

/// The selected files, or just `file` when it isn't among them.
pub(super) fn targets(state: &RepoGit, tree: &WorkingTree, file: Option<&ChangedFile>) -> Vec<ChangedFile> {
    let all = [&tree.conflicted, &tree.staged, &tree.unstaged].into_iter().flatten();
    match file {
        Some(file) if !state.selected.contains(&file_id(file)) => vec![file.clone()],
        _ => all.filter(|f| state.selected.contains(&file_id(f))).cloned().collect(),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { one.to_string() } else { format!("{many} {n} Files") }
}

pub(super) fn show(
    ui: &mut Ui,
    repo: &Repo,
    state: &mut RepoGit,
    file: &ChangedFile,
    actions: &mut Vec<Action>,
) {
    let Some(tree) = state.tree.clone() else { return };
    let files = targets(state, &tree, Some(file));
    let op = |op| Action::Git { repo: repo.id, op };
    if file.area == Area::Conflicted {
        if let Some(progress) = &state.progress {
            if Item::new(Icon::Check, &format!("Use Modified File from {}", progress.ours)).clicked(ui) {
                actions.push(op(GitOp::UseSide { file: file.clone(), ours: true }));
            }
            if Item::new(Icon::Check, &format!("Use Modified File from {}", progress.theirs)).clicked(ui) {
                actions.push(op(GitOp::UseSide { file: file.clone(), ours: false }));
            }
        }
        if Item::new(Icon::Clean, "Mark as Resolved").clicked(ui) {
            actions.push(op(GitOp::MarkResolved(file.clone())));
        }
    } else {
        let unstaged: Vec<ChangedFile> = files.iter().filter(|f| f.area == Area::Unstaged).cloned().collect();
        let staged: Vec<ChangedFile> = files.iter().filter(|f| f.area == Area::Staged).cloned().collect();
        if !unstaged.is_empty() && Item::new(Icon::Plus, &plural(unstaged.len(), "Stage", "Stage")).clicked(ui) {
            actions.push(op(GitOp::Stage(unstaged)));
        }
        if !staged.is_empty() && Item::new(Icon::Minus, &plural(staged.len(), "Unstage", "Unstage")).clicked(ui) {
            actions.push(op(GitOp::Unstage(staged)));
        }
    }
    let path = repo.path.join(&file.path);
    if files.len() == 1 {
        divider(ui);
        if path.is_file() && Item::new(Icon::File, "Open File").clicked(ui) {
            actions.push(Action::OpenFile { repo: repo.id, path });
        }
        if Item::new(Icon::Copy, "Copy Path").clicked(ui) {
            ui.ctx().copy_text(file.path.clone());
        }
    }
    if file.area != Area::Conflicted {
        divider(ui);
        let label = if files.len() == 1 {
            "Discard Changes…".to_string()
        } else {
            format!("Discard {} Files…", files.len())
        };
        if Item::new(Icon::Trash, &label).danger().clicked(ui) {
            state.confirm_discard = Some(files);
        }
    }
}
