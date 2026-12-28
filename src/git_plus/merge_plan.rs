//! What merging a branch into the current one would do. Either may have commits on the remote that
//! were never pulled, so both are looked at beside the remote branch of the same name.

use std::path::Path;

use super::branches::{self, BranchList};
use super::git;

/// A remote branch and how many of its commits the local one of that name lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpulled {
    pub remote: String,
    pub commits: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergePlan {
    /// What to merge instead of the local branch, which has nothing of its own beside it.
    pub newer: Option<Unpulled>,
    /// What stays out, as the local branch has commits of its own too.
    pub left_out: Option<Unpulled>,
    /// What the current branch is brought up to first.
    pub catch_up: Option<Unpulled>,
    /// Commits the merge brings.
    pub incoming: usize,
    /// Files that would conflict; `None` when git is too old to tell.
    pub conflicts: Option<Vec<String>>,
}

impl MergePlan {
    pub fn read(repo: &Path, list: &BranchList, branch: &str) -> Self {
        let mut plan = Self::default();
        match unpulled(repo, list, branch) {
            Some((there, 0)) => plan.newer = Some(there),
            Some((there, _)) => plan.left_out = Some(there),
            None => {}
        }
        let current = list.current.as_deref().and_then(|current| unpulled(repo, list, current));
        plan.catch_up = current.filter(|(_, own)| *own == 0).map(|(there, _)| there);
        let onto = plan.catch_up.as_ref().map_or("HEAD", |there| &there.remote);
        let source = plan.source(branch);
        let incoming = branches::incoming(repo, onto, source);
        let conflicts = match incoming {
            0 => Some(Vec::new()),
            _ => branches::conflicts(repo, onto, source),
        };
        (plan.incoming, plan.conflicts) = (incoming, conflicts);
        plan
    }

    /// What is merged when `branch` was picked.
    pub fn source<'a>(&'a self, branch: &'a str) -> &'a str {
        self.newer.as_ref().map_or(branch, |there| &there.remote)
    }
}

/// What the remote branch named like the local `branch` has over it, with how many commits
/// `branch` has over that one; `None` when it lacks none. By name, not by what it tracks: a branch
/// started from `origin/develop` goes on tracking that.
fn unpulled(repo: &Path, list: &BranchList, branch: &str) -> Option<(Unpulled, usize)> {
    let remote = list.counterpart(branch)?;
    let range = format!("refs/heads/{branch}...refs/remotes/{remote}");
    let counts = git(repo, &["rev-list", "--left-right", "--count", &range]).ok()?;
    let (own, commits) = counts.trim().split_once('\t')?;
    let (own, commits) = (own.parse().ok()?, commits.parse().ok()?);
    (commits > 0).then(|| (Unpulled { remote: remote.clone(), commits }, own))
}
