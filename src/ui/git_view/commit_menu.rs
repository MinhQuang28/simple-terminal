//! Git Plus's commit menu (GitHub Desktop's): copy, create a branch or tag here, check it out,
//! revert, cherry-pick onto another branch, reset; and the dialogs that ask for a name or for
//! confirmation first.

use eframe::egui::Ui;

use crate::git_plus::commit_actions::ResetMode;
use crate::git_plus::history::Commit;
use crate::git_plus::ops::GitOp;
use crate::git_view_history::{History, Prompt};
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::context_menu::{Item, divider, submenu};
use crate::ui::dialog_kit::{self, Tone};
use crate::ui::icons::Icon;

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
    if Item::new(Icon::Copy, "Copy SHA").clicked(ui) {
        ui.ctx().copy_text(commit.hash.clone());
    }
    if Item::new(Icon::Copy, "Copy Subject").clicked(ui) {
        ui.ctx().copy_text(commit.subject.clone());
    }
    divider(ui);
    if Item::new(Icon::BranchPlus, "Create Branch from Commit…").clicked(ui) {
        *prompt = Some(Prompt::Branch { at: commit.hash.clone(), name: String::new() });
    }
    if Item::new(Icon::Tag, "Create Tag…").clicked(ui) {
        *prompt = Some(Prompt::Tag { at: commit.hash.clone(), name: String::new() });
    }
    if !head && Item::new(Icon::Pull, "Check Out Commit").clicked(ui) {
        actions.push(op(GitOp::CheckoutCommit(commit.hash.clone())));
    }
    divider(ui);
    if Item::new(Icon::Undo, "Revert Changes in Commit").clicked(ui) {
        actions.push(op(GitOp::Revert(commit.clone())));
    }
    if !branches.is_empty() {
        submenu(ui, Icon::CherryPick, "Cherry-pick onto", |ui| {
            for branch in branches {
                if Item::new(Icon::Branch, branch).clicked(ui) {
                    actions.push(op(GitOp::CherryPick { hash: commit.hash.clone(), onto: branch.clone() }));
                }
            }
        });
    }
    if !head {
        submenu(ui, Icon::Restart, "Reset to This Commit", |ui| {
            if Item::new(Icon::Plus, "Soft — keep changes staged").clicked(ui) {
                actions.push(op(GitOp::Reset { hash: commit.hash.clone(), mode: ResetMode::Soft }));
            }
            if Item::new(Icon::Minus, "Mixed — keep changes unstaged").clicked(ui) {
                actions.push(op(GitOp::Reset { hash: commit.hash.clone(), mode: ResetMode::Mixed }));
            }
            divider(ui);
            if Item::new(Icon::Trash, "Hard — discard every change…").danger().clicked(ui) {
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
