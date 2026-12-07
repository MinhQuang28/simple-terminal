//! Git Plus's commit menu (GitHub Desktop's): copy, create a branch or tag here, check it out,
//! revert, cherry-pick onto another branch, reset; and the dialogs that ask for a name or for
//! confirmation first.

use eframe::egui::{Ui, containers::menu};

use crate::git_plus::commit_actions::ResetMode;
use crate::git_plus::history::Commit;
use crate::git_plus::ops::GitOp;
use crate::git_view_history::{History, Prompt};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::dialog_kit::{self, Tone};

pub fn show(
    ui: &mut Ui,
    repo: &Repo,
    commit: &Commit,
    head: bool,
    branches: &[String],
    prompt: &mut Option<Prompt>,
    actions: &mut Vec<Action>,
) {
    let op = |op| Action::Git { repo: repo.id, op };
    if ui.button("Copy SHA").clicked() {
        ui.ctx().copy_text(commit.hash.clone());
    }
    if ui.button("Copy Subject").clicked() {
        ui.ctx().copy_text(commit.subject.clone());
    }
    ui.separator();
    if ui.button("Create Branch from Commit…").clicked() {
        *prompt = Some(Prompt::Branch { at: commit.hash.clone(), name: String::new() });
    }
    if ui.button("Create Tag…").clicked() {
        *prompt = Some(Prompt::Tag { at: commit.hash.clone(), name: String::new() });
    }
    if !head && ui.button("Check Out Commit").clicked() {
        actions.push(op(GitOp::CheckoutCommit(commit.hash.clone())));
    }
    ui.separator();
    if ui.button("Revert Changes in Commit").clicked() {
        actions.push(op(GitOp::Revert(commit.clone())));
    }
    if !branches.is_empty() {
        menu::SubMenuButton::new("Cherry-pick onto").ui(ui, |ui| {
            for branch in branches {
                if ui.button(branch).clicked() {
                    actions.push(op(GitOp::CherryPick { hash: commit.hash.clone(), onto: branch.clone() }));
                }
            }
        });
    }
    if !head {
        menu::SubMenuButton::new("Reset to This Commit").ui(ui, |ui| {
            if ui.button("Soft — keep changes staged").clicked() {
                actions.push(op(GitOp::Reset { hash: commit.hash.clone(), mode: ResetMode::Soft }));
            }
            if ui.button("Mixed — keep changes unstaged").clicked() {
                actions.push(op(GitOp::Reset { hash: commit.hash.clone(), mode: ResetMode::Mixed }));
            }
            if ui.button("Hard — discard every change…").clicked() {
                *prompt = Some(Prompt::HardReset { hash: commit.hash.clone() });
            }
        });
    }
}

/// The dialog for a waiting prompt: a branch or tag name, or confirming a hard reset.
pub fn dialog(ui: &Ui, repo: &Repo, h: &mut History, actions: &mut Vec<Action>) {
    let Some(prompt) = h.prompt.as_mut() else { return };
    let branch = matches!(prompt, Prompt::Branch { .. });
    let response = dialog_kit::modal(ui.ctx(), |ui| match prompt {
        Prompt::Branch { name, .. } | Prompt::Tag { name, .. } => {
            dialog_kit::title(ui, if branch { "Create a Branch" } else { "Create a Tag" });
            let hint = if branch { "Branch name, e.g. feat/login" } else { "Tag name, e.g. v1.2.0" };
            let field = dialog_kit::field(ui, name, hint, true);
            dialog_kit::focus_initially(ui, &field);
            let label = if branch { "Create Branch" } else { "Create Tag" };
            dialog_kit::footer(ui, &[(label, Tone::Primary)], true)
        }
        Prompt::HardReset { hash } => {
            dialog_kit::title(ui, &format!("Reset hard to {}?", &hash[..hash.len().min(7)]));
            dialog_kit::description(
                ui,
                "Every uncommitted change and the commits after this one are thrown away.",
            );
            dialog_kit::footer(ui, &[("Reset Hard", Tone::Destructive)], false)
        }
    });
    let close = response.should_close();
    let footer = response.inner;
    if footer.cancel || close {
        h.prompt = None;
        return;
    }
    if footer.action != Some(0) {
        return;
    }
    let op = match h.prompt.take() {
        Some(Prompt::Branch { at, name }) if !name.trim().is_empty() => {
            GitOp::CreateBranch { name: name.trim().into(), at }
        }
        Some(Prompt::Tag { at, name }) if !name.trim().is_empty() => {
            GitOp::CreateTag { name: name.trim().into(), at }
        }
        Some(Prompt::HardReset { hash }) => GitOp::Reset { hash, mode: ResetMode::Hard },
        // An empty name: keep asking.
        other => {
            h.prompt = other;
            return;
        }
    };
    actions.push(Action::Git { repo: repo.id, op });
}
