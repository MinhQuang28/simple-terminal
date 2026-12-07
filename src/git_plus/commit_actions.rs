//! The commit menu's actions, as GitHub Desktop and Git Plus offer them.

use std::path::Path;

use super::history::Commit;
use super::{git, working_tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

impl ResetMode {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Soft => "--soft",
            Self::Mixed => "--mixed",
            Self::Hard => "--hard",
        }
    }
}

pub fn reset(repo: &Path, hash: &str, mode: ResetMode) -> Result<(), String> {
    git(repo, &["reset", mode.flag(), hash]).map(drop)
}

pub fn checkout(repo: &Path, hash: &str) -> Result<(), String> {
    git(repo, &["switch", "--detach", hash]).map(drop)
}

pub fn create_branch(repo: &Path, name: &str, at: &str) -> Result<(), String> {
    git(repo, &["switch", "-c", name, at]).map(drop)
}

pub fn create_tag(repo: &Path, name: &str, at: &str) -> Result<(), String> {
    git(repo, &["tag", name, at]).map(drop)
}

/// A merge commit is reverted against its first parent.
pub fn revert(repo: &Path, commit: &Commit) -> Result<(), String> {
    let mut args = vec!["revert", "--no-edit"];
    if commit.parents.len() > 1 {
        args.extend(["-m", "1"]);
    }
    args.push(&commit.hash);
    git(repo, &args).map(drop)
}

/// Applies `hash` onto `branch` and comes back. Needs a clean tree; on a conflict the
/// cherry-pick is aborted and the original branch checked out again.
pub fn cherry_pick(repo: &Path, hash: &str, onto: &str) -> Result<(), String> {
    if !working_tree::read(repo)?.is_empty() {
        return Err("Commit, stash or discard your changes before cherry-picking.".into());
    }
    let original = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string();
    git(repo, &["switch", onto])?;
    if let Err(err) = git(repo, &["cherry-pick", hash]) {
        let _ = git(repo, &["cherry-pick", "--abort"]);
        let _ = git(repo, &["switch", &original]);
        return Err(err);
    }
    git(repo, &["switch", &original]).map(drop)
}

/// Local branches other than the current one, for "Cherry-pick onto".
pub fn other_branches(repo: &Path) -> Vec<String> {
    let current = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    git(repo, &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"])
        .unwrap_or_default()
        .lines()
        .filter(|b| *b != current.trim())
        .map(str::to_string)
        .collect()
}
