//! Turns what git printed into a sentence a person can act on, and the fixes that usually
//! work, as Git Plus's error banner offers them.

use std::path::{Path, PathBuf};

use crate::git_sync::Sync;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    Sync(Sync),
    /// Deletes a lock file left by a git process that crashed.
    RemoveLock(PathBuf),
}

impl Fix {
    pub fn label(&self) -> String {
        match self {
            Self::Sync(Sync::PullRebase) => "Pull with Rebase".into(),
            Self::Sync(Sync::PullMerge) => "Pull with Merge".into(),
            Self::Sync(Sync::Fetch) => "Fetch".into(),
            Self::Sync(sync) => {
                let verb = sync.verb();
                verb[..1].to_uppercase() + &verb[1..]
            }
            Self::RemoveLock(_) => "Remove Lock File".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explained {
    /// e.g. "Couldn't push".
    pub title: String,
    /// What happened and what to do, in plain words.
    pub hint: String,
    /// What git printed, for the details disclosure.
    pub detail: String,
    pub fixes: Vec<Fix>,
}

pub fn explain(title: &str, detail: &str) -> Explained {
    let has = |needles: &[&str]| needles.iter().any(|n| detail.contains(n));
    let (hint, fixes): (String, Vec<Fix>) = if has(&["stale info"]) {
        (
            "Someone pushed to the branch since your last fetch. Fetch and look at their commits first."
                .into(),
            vec![Fix::Sync(Sync::Fetch)],
        )
    } else if has(&["non-fast-forward", "fetch first", "divergent branches", "Not possible to fast-forward"])
    {
        (
            "The remote branch has commits you don't have. Pull them in, then push again.".into(),
            vec![Fix::Sync(Sync::PullRebase), Fix::Sync(Sync::PullMerge)],
        )
    } else if let Some(lock) = lock_file(detail) {
        (
            "Another git process may be running, or one crashed and left its lock file behind.".into(),
            vec![Fix::RemoveLock(lock)],
        )
    } else if has(&["Please tell me who you are", "empty ident", "user.email"]) {
        (
            "Git doesn't know who you are. Run git config --global user.name \"Your Name\" and \
          git config --global user.email you@example.com in a terminal."
                .into(),
            vec![],
        )
    } else if has(&[
        "Authentication failed",
        "Permission denied",
        "could not read Username",
        "terminal prompts disabled",
    ]) {
        (
            "Git couldn't sign in to the remote. Check your SSH key or credential helper in a terminal."
                .into(),
            vec![],
        )
    } else if has(&["CONFLICT", "unmerged", "fix conflicts", "Resolve all conflicts"]) {
        ("Some files have conflicts. Pick a version for each in Conflicts, then Continue.".into(), vec![])
    } else if has(&["would be overwritten"]) {
        ("Your uncommitted changes would be overwritten. Commit or discard them first.".into(), vec![])
    } else if has(&["Could not resolve host", "Network is unreachable", "Connection timed out"]) {
        ("The remote can't be reached. Check your network connection.".into(), vec![])
    } else if has(&["no upstream", "has no upstream branch"]) {
        ("The branch isn't on the remote yet. Publish it first.".into(), vec![])
    } else {
        (
            detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Git failed.").trim().to_string(),
            vec![],
        )
    };
    Explained { title: title.into(), hint, detail: detail.into(), fixes }
}

/// "Unable to create '/repo/.git/index.lock': File exists." → that path.
fn lock_file(detail: &str) -> Option<PathBuf> {
    let start = detail.find("Unable to create '")? + "Unable to create '".len();
    let len = detail[start..].find('\'')?;
    let path = Path::new(&detail[start..start + len]);
    (path.extension().is_some_and(|e| e == "lock") && path.is_absolute()).then(|| path.to_path_buf())
}

/// Deletes `lock` if it is a `.lock` file inside the repo's git directory.
pub fn remove_lock(repo: &Path, lock: &Path) -> Result<(), String> {
    let git_dir = super::git(repo, &["rev-parse", "--absolute-git-dir"])?;
    let common = super::git(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    let inside = [git_dir.trim(), common.trim()].iter().any(|dir| lock.starts_with(dir));
    if !inside
        || lock.extension().is_none_or(|e| e != "lock")
        || lock.components().any(|c| c.as_os_str() == "..")
    {
        return Err(format!("not a git lock file: {}", lock.display()));
    }
    std::fs::remove_file(lock).map_err(|e| e.to_string())
}
