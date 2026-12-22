//! Notices worktrees made outside Repodeck (`git worktree add`, an agent's own worktree tool), while
//! it runs or before it was started, so the sidebar shows every one there is.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A worktree of `repo` to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub repo: PathBuf,
    pub path: PathBuf,
    /// Made just now, rather than there when the repo was first listed.
    pub new: bool,
}

/// The checkouts each watched repo had when last listed.
#[derive(Default)]
pub struct Discovery {
    seen: HashMap<PathBuf, HashSet<PathBuf>>,
}

impl Discovery {
    /// Records the checkouts of `repo`, its main one first, and returns the worktrees that appeared
    /// since its last listing, or on the first one all there are. A worktree's own first listing
    /// returns none, as its main checkout speaks for them. An empty listing (git failed) is ignored.
    pub fn found(&mut self, repo: &Path, root: &Path, checkouts: Vec<PathBuf>) -> Vec<Found> {
        let Some(main) = checkouts.first().cloned() else { return Vec::new() };
        let before = self.seen.get(repo);
        let shows = |path: &&PathBuf| match before {
            Some(before) => !before.contains(*path),
            None => root == main && **path != main,
        };
        let found = |path: &PathBuf| Found { repo: repo.into(), path: path.clone(), new: before.is_some() };
        let found = checkouts.iter().filter(shows).map(found).collect();
        self.seen.insert(repo.to_path_buf(), checkouts.into_iter().collect());
        found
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

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn finds_every_worktree_at_first_and_then_the_ones_added() {
        let mut discovery = Discovery::default();
        let repo = Path::new("/r");
        let mut found = |list: &[&str]| -> Vec<(String, bool)> {
            let found = discovery.found(repo, repo, paths(list));
            found.into_iter().map(|f| (f.path.display().to_string(), f.new)).collect()
        };
        assert_eq!(found(&["/r", "/tmp/old"]), [("/tmp/old".into(), false)]);
        assert_eq!(found(&["/r", "/tmp/old", "/r-new"]), [("/r-new".into(), true)]);
        assert!(found(&["/r", "/tmp/old", "/r-new"]).is_empty());
        // A failed listing must not make every checkout look new afterwards.
        assert!(found(&[]).is_empty());
        assert!(found(&["/r", "/r-new"]).is_empty());
        // Removed and made again at the same path counts as new.
        assert_eq!(found(&["/r", "/tmp/old", "/r-new"]), [("/tmp/old".into(), true)]);

        let worktree = Path::new("/r-new");
        let listed = discovery.found(worktree, worktree, paths(&["/r", "/tmp/old", "/r-new"]));
        assert!(listed.is_empty(), "its main checkout lists them");
    }

    #[test]
    fn recognises_the_file_that_links_a_worktree() {
        assert!(is_link_file(Path::new("/r/.git/worktrees/feat/gitdir")));
        assert!(!is_link_file(Path::new("/r/.git/worktrees/feat/HEAD")));
        assert!(!is_link_file(Path::new("/r/worktrees/feat/gitdir")));
    }
}
