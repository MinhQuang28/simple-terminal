//! The changed-file context menu: stage or unstage the selection, pick a side of a conflict,
//! open or copy the path, discard.

use eframe::egui::{RichText, Ui};

use crate::git_plus::ops::GitOp;
use crate::git_plus::working_tree::{Area, ChangedFile, WorkingTree};
use crate::git_view_store::{RepoGit, file_id};
use crate::model::Repo;
use crate::ui::Action;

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
            if ui.button(format!("Use Modified File from {}", progress.ours)).clicked() {
                actions.push(op(GitOp::UseSide { file: file.clone(), ours: true }));
            }
            if ui.button(format!("Use Modified File from {}", progress.theirs)).clicked() {
                actions.push(op(GitOp::UseSide { file: file.clone(), ours: false }));
            }
        }
        if ui.button("Mark as Resolved").clicked() {
            actions.push(op(GitOp::MarkResolved(file.clone())));
        }
    } else {
        let unstaged: Vec<ChangedFile> = files.iter().filter(|f| f.area == Area::Unstaged).cloned().collect();
        let staged: Vec<ChangedFile> = files.iter().filter(|f| f.area == Area::Staged).cloned().collect();
        if !unstaged.is_empty() && ui.button(plural(unstaged.len(), "Stage", "Stage")).clicked() {
            actions.push(op(GitOp::Stage(unstaged)));
        }
        if !staged.is_empty() && ui.button(plural(staged.len(), "Unstage", "Unstage")).clicked() {
            actions.push(op(GitOp::Unstage(staged)));
        }
    }
    let path = repo.path.join(&file.path);
    if files.len() == 1 {
        ui.separator();
        if path.is_file() && ui.button("Open File").clicked() {
            actions.push(Action::OpenFile { repo: repo.id, path });
        }
        if ui.button("Copy Path").clicked() {
            ui.ctx().copy_text(file.path.clone());
        }
    }
    if file.area != Area::Conflicted {
        ui.separator();
        let label = if files.len() == 1 {
            "Discard Changes…".to_string()
        } else {
            format!("Discard {} Files…", files.len())
        };
        if ui.button(RichText::new(label).color(super::colors::git_colors(ui).deleted)).clicked() {
            state.confirm_discard = Some(files);
        }
    }
}
