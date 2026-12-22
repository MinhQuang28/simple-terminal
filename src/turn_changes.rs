//! What an agent's turn changed in its repo: the working tree is kept as a dangling commit
//! (`git stash create`, which touches nothing) when the turn starts, and compared with the tree
//! when it ends. Changes anyone else made meanwhile in the same checkout count too.
//! Runs git, so call it off the UI thread.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The tree a turn started from.
#[derive(Clone, Debug)]
pub struct Base {
    pub root: PathBuf,
    /// A commit holding the tracked files as they were: a stash commit, or HEAD when clean.
    commit: String,
    /// Untracked files then, so the ones the turn added can be told apart.
    untracked: HashSet<String>,
}

impl Base {
    /// The checkout at `root` as `commit` has it, with every untracked file counting as new.
    pub fn at(root: &Path, commit: &str) -> Self {
        Self { root: root.to_path_buf(), commit: commit.to_string(), untracked: HashSet::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileChange {
    /// Relative to the repo root.
    pub path: String,
    /// `None` for a binary file.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// A finished turn: what it was asked and what it changed. Kept with the pane, so it outlives
/// a restart and the CLI can report it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TurnSummary {
    pub prompt: Option<String>,
    pub root: PathBuf,
    pub files: Vec<FileChange>,
    /// Unix seconds.
    pub finished_at: u64,
}

impl TurnSummary {
    /// "3 files · +40 −12", or "No changes".
    pub fn short(&self) -> String {
        totals_text(&self.files)
    }
}

/// "3 files · +40 −12", or "No changes".
pub fn totals_text(files: &[FileChange]) -> String {
    if files.is_empty() {
        return "No changes".into();
    }
    let (added, removed) =
        files.iter().fold((0, 0), |(a, r), f| (a + f.added.unwrap_or(0), r + f.removed.unwrap_or(0)));
    let noun = if files.len() == 1 { "file" } else { "files" };
    format!("{} {noun} · +{added} −{removed}", files.len())
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn untracked(root: &Path) -> HashSet<String> {
    let listed = git(root, &["ls-files", "--others", "--exclude-standard"]).unwrap_or_default();
    listed.lines().map(str::to_string).collect()
}

/// The tree in `dir`'s checkout now; `None` outside a git repo or before its first commit.
pub fn start(dir: &Path) -> Option<Base> {
    let root = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?.trim());
    let stash = git(&root, &["stash", "create"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let commit = match stash {
        Some(commit) => commit,
        None => git(&root, &["rev-parse", "HEAD"])?.trim().to_string(),
    };
    Some(Base { untracked: untracked(&root), root, commit })
}

/// What changed in the checkout since `base`.
pub fn finish(base: &Base, prompt: Option<String>, finished_at: u64) -> TurnSummary {
    let numstat = git(&base.root, &["diff", "--numstat", "--no-renames", &base.commit]).unwrap_or_default();
    let mut files = parse_numstat(&numstat);
    let mut added: Vec<String> = untracked(&base.root).difference(&base.untracked).cloned().collect();
    added.sort();
    for path in added {
        let lines = std::fs::read_to_string(base.root.join(&path)).ok().map(|t| t.lines().count() as u32);
        files.push(FileChange { path, added: lines, removed: lines.map(|_| 0) });
    }
    TurnSummary { prompt, root: base.root.clone(), files, finished_at }
}

/// `git diff --numstat` lines: "12\t3\tpath", with "-" counts for binary files.
pub fn parse_numstat(text: &str) -> Vec<FileChange> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (added, removed, path) = (parts.next()?, parts.next()?, parts.next()?);
            Some(FileChange {
                path: path.to_string(),
                added: added.parse().ok(),
                removed: removed.parse().ok(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "turn_changes_tests.rs"]
mod tests;
