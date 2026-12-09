//! Running the Git view's operations off the UI thread, one at a time per repo.

use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::git_plus::ops::{self, GitOp};

impl RepodeckApp {
    pub(crate) fn run_git_op(&mut self, repo: Uuid, op: GitOp) {
        let Some(path) = self.state.repo(repo).map(|r| r.path.clone()) else { return };
        let state = self.git_views.repo(repo);
        if state.busy.is_some() {
            return;
        }
        state.busy = Some(match &op {
            GitOp::Commit { push: Some(_), .. } => "Committing and pushing…".into(),
            GitOp::Commit { .. } => "Committing…".into(),
            GitOp::Sync(sync) => sync.running().into(),
            _ => "Working…".into(),
        });
        self.spawn_job("git-view-op", move || {
            let outcome = ops::run(&path, op);
            // A merge that stopped on conflicts reports in its message, but didn't finish.
            let stopped = crate::git_plus::conflict::in_progress(&path).is_some();
            Box::new(move |app: &mut RepodeckApp| {
                // With an Undo, the Git view's own toast carries the message.
                if let (Some(message), None) = (&outcome.message, &outcome.undo) {
                    // Done in part (committed, then the push failed) or stopped: not a success.
                    if outcome.error.is_some() || stopped {
                        crate::ui::toast::info(&app.ctx, message.clone());
                    } else {
                        crate::ui::toast::success(&app.ctx, message.clone());
                    }
                }
                if let Some(error) = &outcome.error {
                    log::warn!("{}: {}", error.title, error.detail);
                }
                app.git_views.finish(repo, outcome);
                app.git.wake();
            })
        });
    }
}
