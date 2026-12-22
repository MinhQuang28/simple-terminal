//! Running the Git view's operations and branch switches off the UI thread, one at a time per repo.

use std::path::Path;

use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::git_plus::branches;
use crate::git_plus::ops::{self, GitOp};
use crate::ui::toast;

impl RepodeckApp {
    /// Switches to `branch`, or with `create` starts it here. The branch buttons show it as
    /// pending from the click until the new status is in.
    pub(crate) fn switch_branch(&mut self, repo: Uuid, branch: String, create: bool) {
        let Some(path) = self.state.repo(repo).map(|r| r.path.clone()) else { return };
        // A new branch starts at the same commit, so unsaved files still belong to it.
        if self.still_switching(repo)
            || self.busy_for_switch(repo, &branch)
            || (!create && self.unsaved_for_switch(&path, &branch))
        {
            return;
        }
        self.git_views.repo(repo).switching = Some(branch.clone());
        let checker = self.git.checker();
        self.spawn_job("git-switch", move || {
            let result = crate::git_branch::switch(&path, &branch, create);
            if result.is_ok() {
                checker.check(&path);
            }
            Box::new(move |app: &mut RepodeckApp| {
                app.git_views.finish_switch(repo, result.is_ok());
                match result {
                    Ok(()) => toast::success(&app.ctx, format!("Switched to {branch}")),
                    Err(err) => {
                        // The click must answer where it was made; the inbox keeps the details.
                        let why = crate::git_branch::failure_summary(&err);
                        toast::error(&app.ctx, format!("Couldn't switch to {branch}: {why}"));
                        app.report_error(&format!("Couldn't switch to {branch}"), err);
                    }
                }
            })
        });
    }

    /// Whether `repo` is mid-switch, telling the user so: git can't do anything else meanwhile.
    fn still_switching(&self, repo: Uuid) -> bool {
        let Some(branch) = self.git_views.switching(repo) else { return false };
        toast::info(&self.ctx, format!("Still switching to {branch}; try again in a moment"));
        true
    }

    /// Whether another operation runs in `repo`, telling the user why `branch` has to wait: a
    /// commit still to be pushed would push the new branch instead.
    fn busy_for_switch(&mut self, repo: Uuid, branch: &str) -> bool {
        let busy = self.git_views.repo(repo).busy.is_some();
        if busy {
            toast::info(&self.ctx, format!("Didn't switch to {branch}: git is still busy here"));
        }
        busy
    }

    /// Whether files under `path` have unsaved edits, telling the user so. Git sees those files
    /// clean, but saving them later would write this branch's text over the other one's.
    fn unsaved_for_switch(&mut self, path: &Path, branch: &str) -> bool {
        let unsaved = self.buffers.dirty_under(path);
        if unsaved == 0 {
            return false;
        }
        let files = if unsaved == 1 { "file" } else { "files" };
        let detail = format!("Save or revert {unsaved} unsaved {files} in this repo first.");
        toast::error(&self.ctx, format!("Didn't switch to {branch}: {detail}"));
        self.report_error(&format!("Didn't switch to {branch}"), detail);
        true
    }

    pub(crate) fn run_git_op(&mut self, repo: Uuid, op: GitOp) {
        let Some(path) = self.state.repo(repo).map(|r| r.path.clone()) else { return };
        if self.still_switching(repo) {
            return;
        }
        let target = match &op {
            GitOp::Track(remote) => Some(branches::local_name(remote).to_string()),
            GitOp::CreateBranch { name, .. } => Some(name.clone()),
            _ => None,
        };
        // The branch menu stays open to clicks meanwhile, so one there needs an answer.
        if let Some(target) = &target
            && (self.busy_for_switch(repo, target) || self.unsaved_for_switch(&path, target))
        {
            return;
        }
        let state = self.git_views.repo(repo);
        if state.busy.is_some() {
            return;
        }
        let switches = target.is_some();
        state.switching = target;
        state.busy = Some(match &op {
            GitOp::Commit { push: Some(_), .. } => "Committing and pushing…".into(),
            GitOp::Commit { .. } => "Committing…".into(),
            GitOp::Sync(sync) => sync.running().into(),
            _ => "Working…".into(),
        });
        let checker = self.git.checker();
        self.spawn_job("git-view-op", move || {
            let outcome = ops::run(&path, op);
            if switches && outcome.error.is_none() {
                checker.check(&path);
            }
            // A merge that stopped on conflicts reports in its message, but didn't finish.
            let stopped = crate::git_plus::conflict::in_progress(&path).is_some();
            Box::new(move |app: &mut RepodeckApp| {
                // With an Undo, the Git view's own toast carries the message.
                if let (Some(message), None) = (&outcome.message, &outcome.undo) {
                    // Done in part (committed, then the push failed) or stopped: not a success.
                    if outcome.error.is_some() || stopped {
                        toast::info(&app.ctx, message.clone());
                    } else {
                        toast::success(&app.ctx, message.clone());
                    }
                }
                if let Some(error) = &outcome.error {
                    log::warn!("{}: {}", error.title, error.detail);
                    // Its Git view explains it; started from the status bar, that isn't on screen.
                    if !app.state.repo(repo).is_some_and(|r| r.git_view) {
                        toast::error(&app.ctx, format!("{}. The Git view has the details.", error.title));
                    }
                }
                if switches {
                    app.git_views.finish_switch(repo, outcome.error.is_none());
                }
                app.git_views.finish(repo, outcome);
                app.git.wake();
            })
        });
    }
}
