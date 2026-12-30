//! The merge dialog's state: the branches to pick from, the choice, and what merging it would do.
//! Opening it fetches, as commits only the remote has are otherwise missing without a word. Git
//! runs on background threads.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::git_plus::branches::{self, BranchList, Strategy};
use crate::git_plus::merge_plan::MergePlan;
use crate::git_sync::Sync;

/// How long the dialog waits for the remote before going by what was last fetched.
const PATIENCE: Duration = Duration::from_secs(8);

enum Remote {
    Fetching { since: Instant, done: Receiver<Result<BranchList, String>> },
    Fetched,
    Unreachable,
}

pub struct MergeDialog {
    pub branches: BranchList,
    pub filter: String,
    pub selected: Option<String>,
    pub strategy: Strategy,
    remote: Remote,
    /// Numbers the plans asked for, so one that took long doesn't pass for a later one.
    asked: u64,
    plan: Arc<Mutex<Option<(u64, MergePlan)>>>,
}

impl MergeDialog {
    /// Opens on `preselect` when given, e.g. from a branch's "Merge into" menu. `branches` are
    /// those known until the fetch is in.
    pub fn open(
        repo: &Path,
        branches: BranchList,
        preselect: Option<String>,
        strategy: Strategy,
        ctx: &egui::Context,
    ) -> Self {
        let mut dialog = Self {
            branches,
            filter: String::new(),
            selected: None,
            strategy,
            remote: fetch(repo, ctx),
            asked: 0,
            plan: Arc::default(),
        };
        if let Some(branch) = preselect {
            dialog.select(repo, branch, ctx);
        }
        dialog
    }

    pub fn current(&self) -> &str {
        self.branches.current.as_deref().unwrap_or("HEAD")
    }

    /// Local branches but the current one, then remote-only ones, matching the filter.
    pub fn candidates(&self) -> Vec<&String> {
        let query = self.filter.trim().to_lowercase();
        let current = self.branches.current.as_ref();
        let local = self.branches.local.iter().filter(|b| Some(*b) != current);
        local
            .chain(self.branches.remote_only())
            .filter(|b| query.is_empty() || b.to_lowercase().contains(&query))
            .collect()
    }

    pub fn is_local(&self, branch: &str) -> bool {
        self.branches.local.iter().any(|b| b == branch)
    }

    pub fn select(&mut self, repo: &Path, branch: String, ctx: &egui::Context) {
        if self.selected.as_ref() != Some(&branch) {
            self.selected = Some(branch);
            self.read_plan(repo, ctx);
        }
    }

    /// Takes in what a finished fetch brought.
    pub fn update(&mut self, repo: &Path, ctx: &egui::Context) {
        let Remote::Fetching { since, done } = &self.remote else { return };
        match done.try_recv() {
            Err(TryRecvError::Empty) => {
                return ctx.request_repaint_after(PATIENCE.saturating_sub(since.elapsed()));
            }
            Ok(Ok(branches)) => (self.branches, self.remote) = (branches, Remote::Fetched),
            Ok(Err(err)) => {
                log::warn!("Fetching for a merge: {err}");
                self.remote = Remote::Unreachable;
            }
            Err(TryRecvError::Disconnected) => self.remote = Remote::Unreachable,
        }
        // The remote may have dropped the one picked.
        let picked = self.selected.take();
        self.selected = picked.filter(|b| self.is_local(b) || self.branches.remote.contains(b));
        self.read_plan(repo, ctx);
    }

    /// Whether the remote is still being asked for commits, and it is worth waiting for them.
    pub fn waiting(&self) -> bool {
        matches!(&self.remote, Remote::Fetching { since, .. } if since.elapsed() < PATIENCE)
    }

    /// Whether the remote didn't answer, so what it has may be out of date.
    pub fn unreachable(&self) -> bool {
        !self.waiting() && !matches!(self.remote, Remote::Fetched)
    }

    /// What merging the selected branch would do, once it is known.
    pub fn plan(&self) -> Option<MergePlan> {
        let (asked, plan) = self.plan.lock().ok()?.clone()?;
        (asked == self.asked && self.selected.is_some() && !self.waiting()).then_some(plan)
    }

    fn read_plan(&mut self, repo: &Path, ctx: &egui::Context) {
        self.asked += 1;
        let Some(branch) = self.selected.clone() else { return };
        let (asked, slot, branches) = (self.asked, self.plan.clone(), self.branches.clone());
        background("git-merge-plan", repo, ctx, move |repo| {
            let plan = MergePlan::read(repo, &branches, &branch);
            if let Ok(mut slot) = slot.lock()
                && slot.as_ref().is_none_or(|(known, _)| *known < asked)
            {
                *slot = Some((asked, plan));
            }
        });
    }
}

/// Starts fetching, then listing the branches there are by then.
fn fetch(repo: &Path, ctx: &egui::Context) -> Remote {
    let (tx, done) = mpsc::channel();
    background("git-merge-fetch", repo, ctx, move |repo| {
        let remotes = crate::git_plus::git(repo, &["remote"]).unwrap_or_default();
        let fetched = if remotes.trim().is_empty() { Ok(()) } else { Sync::Fetch.run(repo) };
        let _ = tx.send(fetched.and_then(|()| branches::list(repo)));
    });
    Remote::Fetching { since: Instant::now(), done }
}

fn background(name: &str, repo: &Path, ctx: &egui::Context, work: impl FnOnce(&Path) + Send + 'static) {
    let (repo, ctx): (PathBuf, _) = (repo.to_path_buf(), ctx.clone());
    let spawned = std::thread::Builder::new().name(name.into()).spawn(move || {
        work(&repo);
        ctx.request_repaint();
    });
    if let Err(err) = spawned {
        log::warn!("{name}: {err}");
    }
}
