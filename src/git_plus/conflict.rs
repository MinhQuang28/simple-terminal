//! A merge, rebase, cherry-pick or revert that stopped on conflicts: which one, the real names
//! of both sides, taking one side for a file, and continuing or aborting.

use std::path::{Path, PathBuf};

use super::git;
use super::working_tree::ChangedFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Operation {
    pub fn noun(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }
}

/// The operation in progress and what to call git's "ours" (index stage 2) and "theirs"
/// (stage 3). During a rebase they are swapped: "ours" is the branch being rebased onto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InProgress {
    pub operation: Operation,
    pub ours: String,
    pub theirs: String,
}

/// `.git/<name>`, also right inside linked worktrees.
fn git_path(repo: &Path, name: &str) -> Option<PathBuf> {
    let path = git(repo, &["rev-parse", "--git-path", name]).ok()?;
    let path = PathBuf::from(path.trim());
    Some(if path.is_absolute() { path } else { repo.join(path) })
}

fn read(repo: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(git_path(repo, name)?).ok().map(|s| s.trim().to_string())
}

fn short(repo: &Path, rev: &str) -> String {
    git(repo, &["rev-parse", "--short", rev]).map(|s| s.trim().to_string()).unwrap_or_else(|_| rev.into())
}

fn current_branch(repo: &Path) -> String {
    git(repo, &["symbolic-ref", "--short", "-q", "HEAD"])
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "HEAD".into())
}

/// A branch name for commit `sha` when one points at it, else the short hash.
fn name_of(repo: &Path, sha: &str) -> String {
    match git(repo, &["name-rev", "--name-only", "--no-undefined", "--refs=refs/heads/*", sha]) {
        Ok(name) if !name.trim().is_empty() => name.trim().to_string(),
        _ => short(repo, sha),
    }
}

/// "Merge branch 'feature'" or "Merge remote-tracking branch 'origin/x'" → the quoted name.
pub fn merged_name(merge_msg: &str) -> Option<String> {
    let first = merge_msg.lines().next()?;
    let start = first.find('\'')? + 1;
    let len = first[start..].find('\'')?;
    Some(first[start..start + len].to_string())
}

pub fn in_progress(repo: &Path) -> Option<InProgress> {
    let exists = |name: &str| git_path(repo, name).is_some_and(|p| p.exists());
    let (operation, ours, theirs) = if exists("rebase-merge") || exists("rebase-apply") {
        let dir = if exists("rebase-merge") { "rebase-merge" } else { "rebase-apply" };
        let onto = read(repo, &format!("{dir}/onto")).map(|sha| name_of(repo, &sha));
        let head =
            read(repo, &format!("{dir}/head-name")).map(|h| h.trim_start_matches("refs/heads/").to_string());
        (
            Operation::Rebase,
            onto.unwrap_or_else(|| "upstream".into()),
            head.unwrap_or_else(|| "your commits".into()),
        )
    } else if exists("MERGE_HEAD") {
        let theirs = read(repo, "MERGE_MSG")
            .and_then(|m| merged_name(&m))
            .unwrap_or_else(|| short(repo, "MERGE_HEAD"));
        (Operation::Merge, current_branch(repo), theirs)
    } else if exists("CHERRY_PICK_HEAD") {
        (Operation::CherryPick, current_branch(repo), format!("commit {}", short(repo, "CHERRY_PICK_HEAD")))
    } else if exists("REVERT_HEAD") {
        (Operation::Revert, current_branch(repo), format!("revert of {}", short(repo, "REVERT_HEAD")))
    } else {
        return None;
    };
    Some(InProgress { operation, ours, theirs })
}

/// Resolves `file` with one side's version and stages it; when that side deleted the file (its
/// index stage is missing), the file is removed.
pub fn use_side(repo: &Path, file: &ChangedFile, ours: bool) -> Result<(), String> {
    let stage = if ours { " 2\t" } else { " 3\t" };
    let stages = git(repo, &["ls-files", "-u", "--", &file.path])?;
    if stages.lines().any(|l| l.contains(stage)) {
        git(repo, &["checkout", if ours { "--ours" } else { "--theirs" }, "--", &file.path])?;
        git(repo, &["add", "--", &file.path]).map(drop)
    } else {
        git(repo, &["rm", "-q", "--ignore-unmatch", "--", &file.path]).map(drop)
    }
}

/// Stages the file as it is now (after editing out the markers); a deleted file is recorded.
pub fn mark_resolved(repo: &Path, file: &ChangedFile) -> Result<(), String> {
    git(repo, &["add", "-A", "--", &file.path]).map(drop)
}

/// Goes on with the operation, keeping git's prepared message instead of opening an editor.
pub fn continue_op(repo: &Path, operation: Operation) -> Result<(), String> {
    let args: &[&str] = match operation {
        Operation::Merge => &["commit", "--no-edit"],
        Operation::Rebase => &["-c", "core.editor=true", "rebase", "--continue"],
        Operation::CherryPick => &["-c", "core.editor=true", "cherry-pick", "--continue"],
        Operation::Revert => &["-c", "core.editor=true", "revert", "--continue"],
    };
    git(repo, args).map(drop)
}

pub fn abort(repo: &Path, operation: Operation) -> Result<(), String> {
    git(repo, &[operation.noun(), "--abort"]).map(drop)
}
