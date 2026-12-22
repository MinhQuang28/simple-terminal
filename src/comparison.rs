//! One task given to two agents, each in a worktree of its own from the same commit, so the
//! better result can be kept. The functions here run git: call them off the UI thread.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::now_secs;
use crate::turn_changes::{self, Base, FileChange};
use crate::worktree::{self, BranchFate};
use crate::worktree_branch_name;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Comparison {
    pub id: Uuid,
    pub prompt: String,
    pub sides: [Side; 2],
}

/// One agent's attempt.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Side {
    /// The worktree's row in the sidebar, and the agent's pane in it.
    pub repo: Uuid,
    pub pane: Uuid,
    pub agent: String,
    /// The branch made for it, which goes with the worktree when the other side is kept.
    pub branch: String,
    /// The commit it started from.
    pub base: String,
}

/// A worktree made for one side.
pub struct Checkout {
    pub path: PathBuf,
    pub branch: String,
    pub base: String,
    /// What couldn't be copied into it.
    pub warnings: Vec<String>,
}

/// Two worktrees beside the main checkout of `source`, on new branches named after `prompt`.
/// Neither is left behind when one can't be made.
pub fn check_out(source: &Path, prompt: &str) -> Result<[Checkout; 2], String> {
    let branches =
        worktree_branch_name::pair(source, prompt).ok_or("no free branch names for this task")?;
    let [first, second] = branches;
    let (main, _) = worktree::place(source, &first);
    let first = check_out_one(source, first)?;
    match check_out_one(source, second) {
        Ok(second) => Ok([first, second]),
        Err(err) => {
            // Made a moment ago, with nothing in it yet.
            if let Err(kept) = worktree::remove(&main, &first.path, BranchFate::Delete, true) {
                return Err(format!("{err}; the first worktree was left behind: {kept}"));
            }
            Err(err)
        }
    }
}

fn check_out_one(source: &Path, branch: String) -> Result<Checkout, String> {
    let (main, path) = worktree::place(source, &branch);
    let warnings = worktree::add(&main, &path, &branch).inspect_err(|_| {
        // Git leaves the new branch behind when it can't make the folder; its name was free.
        let _ = crate::git_commit::git(&main, &["branch", "-D", &branch]);
    })?;
    let base = crate::git_commit::git(&path, &["rev-parse", "HEAD"])?;
    Ok(Checkout { path, branch, base, warnings })
}

/// Everything changed at `path` since `base`: committed, uncommitted and new files.
pub fn changes(path: &Path, base: &str) -> Vec<FileChange> {
    turn_changes::finish(&Base::at(path, base), None, now_secs()).files
}

#[cfg(test)]
#[path = "comparison_tests.rs"]
mod tests;
