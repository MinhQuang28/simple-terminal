//! Menus of the repos and worktrees in the sidebar.

use eframe::egui::Ui;

use super::Action;
use super::context_menu::{Item, divider, submenu};
use super::icons::Icon;
use super::repo_indicators::RepoRow;
use crate::model::{PaneKind, Repo};
use crate::pr_status::CheckState;
use crate::worktree;

/// Starting something in the repo.
fn new_tab_items(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let repo = row.repo;
    if Item::new(Icon::Terminal, "New terminal").command("tab.new").clicked(ui) {
        actions.push(Action::NewTab { repo: repo.id, kind: PaneKind::Shell });
    }
    if Item::new(Icon::Agent, "New Claude session").command("tab.new_agent").clicked(ui) {
        actions.push(Action::NewTab { repo: repo.id, kind: PaneKind::Agent });
    }
    let presets: Vec<_> =
        row.presets.iter().enumerate().filter(|(_, p)| !p.command.trim().is_empty()).collect();
    if presets.is_empty() && row.layouts.is_empty() {
        return;
    }
    submenu(ui, Icon::Launch, "Launch", |ui| {
        for (preset, p) in &presets {
            let name = if p.name.trim().is_empty() { p.command.trim() } else { p.name.trim() };
            if Item::new(if p.agent { Icon::Agent } else { Icon::Terminal }, name).clicked(ui) {
                actions.push(Action::RunPreset { repo: repo.id, preset: *preset });
            }
        }
        if !presets.is_empty() && !row.layouts.is_empty() {
            divider(ui);
        }
        for (index, layout) in row.layouts.iter().enumerate() {
            if Item::new(Icon::Layout, &layout.name).clicked(ui) {
                actions.push(Action::OpenLayout { repo: repo.id, index });
            }
        }
    });
}

/// "When opened, start ▸": the saved layout a click on the repo starts with when nothing runs.
fn startup_menu(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let repo = row.repo;
    let default = match row.opens {
        PaneKind::Shell => "A terminal (from Settings)",
        PaneKind::Agent => "Claude Code (from Settings)",
    };
    submenu(ui, Icon::Play, "When opened, start", |ui| {
        let current = repo.startup_layout.as_deref();
        if Item::option(current.is_none(), default).clicked(ui) {
            actions.push(Action::SetStartupLayout { repo: repo.id, name: None });
        }
        for layout in row.layouts {
            if Item::option(current == Some(layout.name.as_str()), &layout.name).clicked(ui) {
                actions.push(Action::SetStartupLayout { repo: repo.id, name: Some(layout.name.clone()) });
            }
        }
    });
}

/// The menu of a repo, on its "⋯" and on a right click: starting something in it, its work under
/// review, the repo itself, then removing it.
pub fn repo_menu(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let repo = row.repo;
    new_tab_items(ui, row, actions);
    submenu(ui, Icon::Worktree, "Worktrees", |ui| worktree_items(ui, repo, actions));
    divider(ui);
    pull_request_items(ui, row, actions);
    if Item::new(Icon::Compare, "Compare two agents…").clicked(ui) {
        actions.push(Action::OpenNewComparison(repo.id));
    }
    comparison_item(ui, row, actions);
    divider(ui);
    if Item::new(Icon::Rename, "Rename…").clicked(ui) {
        actions.push(Action::OpenRenameRepo(repo.id));
    }
    if !row.layouts.is_empty() {
        startup_menu(ui, row, actions);
    }
    if Item::new(Icon::Shield, "Agent permissions").clicked(ui) {
        actions.push(Action::OpenPermissions(repo.id));
    }
    reveal_item(ui, repo, actions);
    divider(ui);
    if Item::new(Icon::Minus, "Remove from project").danger().clicked(ui) {
        actions.push(Action::RemoveRepo(repo.id));
    }
    if worktree::is_worktree(&repo.path) {
        remove_worktree_item(ui, repo, actions);
    }
}

/// The menu of a worktree's row under its repo, in the order of [`repo_menu`].
pub fn worktree_menu(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    new_tab_items(ui, row, actions);
    divider(ui);
    pull_request_items(ui, row, actions);
    comparison_item(ui, row, actions);
    divider(ui);
    reveal_item(ui, row.repo, actions);
    divider(ui);
    remove_worktree_item(ui, row.repo, actions);
}

fn worktree_items(ui: &mut Ui, repo: &Repo, actions: &mut Vec<Action>) {
    let session = Item::new(Icon::Agent, "New Claude session in worktree");
    if session.command("tab.new_agent_worktree").clicked(ui) {
        actions.push(Action::NewWorktreeAgent(repo.id));
    }
    if Item::new(Icon::BranchPlus, "New worktree…").clicked(ui) {
        actions.push(Action::OpenNewWorktree(repo.id));
    }
    if Item::new(Icon::FolderOpen, "Open worktree…").clicked(ui) {
        actions.push(Action::OpenWorktreeList(repo.id));
    }
    divider(ui);
    if Item::new(Icon::Wrench, "Setup command…").clicked(ui) {
        actions.push(Action::OpenRepoSetup(repo.id));
    }
}

fn pull_request_items(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let repo = row.repo;
    let Some(pr) = row.pr else {
        if Item::new(Icon::NewPullRequest, "Create pull request…").clicked(ui) {
            actions.push(Action::CreatePullRequest(repo.id));
        }
        return;
    };
    if Item::new(Icon::PullRequest, &format!("Open pull request #{}", pr.number)).clicked(ui) {
        actions.push(Action::OpenUrl(pr.url.clone()));
    }
    if pr.ci() == Some(CheckState::Failing)
        && Item::new(Icon::Fix, "Fix failing CI with Claude").clicked(ui)
    {
        actions.push(Action::AutoFixCi(repo.id));
    }
}

fn reveal_item(ui: &mut Ui, repo: &Repo, actions: &mut Vec<Action>) {
    if Item::new(Icon::FolderOpen, "Reveal in Finder").clicked(ui) {
        actions.push(Action::RevealRepo(repo.id));
    }
}

fn comparison_item(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    if let Some(id) = row.comparison
        && Item::new(Icon::Diff, "Comparison results").clicked(ui)
    {
        actions.push(Action::OpenComparison(id));
    }
}

fn remove_worktree_item(ui: &mut Ui, repo: &Repo, actions: &mut Vec<Action>) {
    if Item::new(Icon::Trash, "Delete worktree…").danger().clicked(ui) {
        actions.push(Action::OpenRemoveWorktree(repo.id));
    }
}
