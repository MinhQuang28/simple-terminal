//! Notices worktrees made outside Repodeck (`git worktree add`, an agent's own worktree tool), so
//! the sidebar can show them like the ones it makes itself.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The checkouts each watched repo had when last listed.
#[derive(Default)]
pub struct Discovery {
    seen: HashMap<PathBuf, HashSet<PathBuf>>,
}

impl Discovery {
    /// Records the checkouts of `repo` and returns those that appeared since its last listing.
    /// The first listing is only a baseline, so worktrees the user closed earlier stay closed; an
    /// empty one (git failed) is ignored.
    pub fn appeared(&mut self, repo: &Path, checkouts: Vec<PathBuf>) -> Vec<PathBuf> {
        if checkouts.is_empty() {
            return Vec::new();
        }
        let before = self.seen.get(repo);
        let new = match before {
            Some(before) => checkouts.iter().filter(|c| !before.contains(*c)).cloned().collect(),
            None => Vec::new(),
        };
        self.seen.insert(repo.to_path_buf(), checkouts.into_iter().collect());
        new
    }

    pub fn retain(&mut self, repos: &[PathBuf]) {
        self.seen.retain(|repo, _| repos.contains(repo));
    }
}

/// Whether `path` is the file git writes when it links a worktree: `.git/worktrees/<name>/gitdir`.
pub fn is_link_file(path: &Path) -> bool {
    let mut parts = path.components().rev().map(|c| c.as_os_str());
    parts.next().is_some_and(|p| p == "gitdir")
        && parts.nth(1).is_some_and(|p| p == "worktrees")
        && parts.next().is_some_and(|p| p == ".git")
}

/// Whether `path` is in a temporary folder. A worktree there is a throwaway (an agent checking a
/// commit on a clean checkout), so it gets no sidebar row of its own accord.
pub fn is_temporary(path: &Path) -> bool {
    const ROOTS: [&str; 6] =
        ["/tmp", "/private/tmp", "/var/tmp", "/private/var/tmp", "/var/folders", "/private/var/folders"];
    ROOTS.iter().any(|root| path.starts_with(root)) || path.starts_with(std::env::temp_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn reports_only_checkouts_added_after_the_baseline() {
        let mut discovery = Discovery::default();
        let repo = Path::new("/r");
        assert!(discovery.appeared(repo, paths(&["/r", "/r-old"])).is_empty());
        assert_eq!(discovery.appeared(repo, paths(&["/r", "/r-old", "/r-new"])), paths(&["/r-new"]));
        assert!(discovery.appeared(repo, paths(&["/r", "/r-old", "/r-new"])).is_empty());
        // A failed listing must not make every checkout look new afterwards.
        assert!(discovery.appeared(repo, Vec::new()).is_empty());
        assert!(discovery.appeared(repo, paths(&["/r", "/r-new"])).is_empty());
        // Removed and made again at the same path counts as new.
        assert_eq!(discovery.appeared(repo, paths(&["/r", "/r-old", "/r-new"])), paths(&["/r-old"]));
    }

    #[test]
    fn recognises_the_file_that_links_a_worktree() {
        assert!(is_link_file(Path::new("/r/.git/worktrees/feat/gitdir")));
        assert!(!is_link_file(Path::new("/r/.git/worktrees/feat/HEAD")));
        assert!(!is_link_file(Path::new("/r/worktrees/feat/gitdir")));
    }

    #[test]
    fn tells_throwaway_worktrees_from_kept_ones() {
        assert!(is_temporary(Path::new("/private/tmp/claude-501/s/1/scratchpad/head-check")));
        assert!(is_temporary(Path::new("/private/var/folders/xj/abc/T/review")));
        assert!(is_temporary(&std::env::temp_dir().join("review")));
        assert!(!is_temporary(Path::new("/Users/me/code/app-feat")));
        assert!(!is_temporary(Path::new("/Users/me/code/app/.claude/worktrees/agent-1")));
        assert!(!is_temporary(Path::new("/tmpfiles/app-feat")));
    }
}
