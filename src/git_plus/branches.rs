//! Branches for the Git view's branch button and its merge dialog, as Git Plus lists and merges
//! them: local and remote-only branches, conflict preview, merge / squash / rebase.

use std::path::Path;

use super::{git, run};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchList {
    /// Most recently committed to first.
    pub local: Vec<String>,
    /// `origin/x`, without `origin/HEAD`.
    pub remote: Vec<String>,
    pub current: Option<String>,
}

impl BranchList {
    /// Remote branches with no local branch of the same name.
    pub fn remote_only(&self) -> impl Iterator<Item = &String> {
        self.remote.iter().filter(|r| !self.local.iter().any(|l| *l == local_name(r)))
    }

    /// The remote branch of the same name as the local `branch`; origin's when several have one.
    pub fn counterpart(&self, branch: &str) -> Option<&String> {
        let local = self.local.iter().any(|l| l == branch);
        let named = || self.remote.iter().filter(|r| local && local_name(r) == branch);
        named().find(|r| r.starts_with("origin/")).or_else(|| named().next())
    }
}

/// `origin/feature/x` → `feature/x`.
pub fn local_name(remote: &str) -> &str {
    remote.split_once('/').map_or(remote, |(_, rest)| rest)
}

pub fn list(repo: &Path) -> Result<BranchList, String> {
    let format = "--format=%(refname)%09%(HEAD)";
    let out = git(repo, &["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"])?;
    Ok(parse(&out))
}

fn parse(out: &str) -> BranchList {
    let mut list = BranchList::default();
    for line in out.lines() {
        let (name, head) = line.split_once('\t').unwrap_or((line, ""));
        if let Some(local) = name.strip_prefix("refs/heads/") {
            if head == "*" {
                list.current = Some(local.to_string());
            }
            list.local.push(local.to_string());
        } else if let Some(remote) = name.strip_prefix("refs/remotes/").filter(|r| !r.ends_with("/HEAD")) {
            list.remote.push(remote.to_string());
        }
    }
    list
}

/// How the merge dialog brings a branch in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strategy {
    #[default]
    Merge,
    Squash,
    Rebase,
}

impl Strategy {
    pub const ALL: [Strategy; 3] = [Self::Merge, Self::Squash, Self::Rebase];

    pub fn label(self) -> &'static str {
        match self {
            Self::Merge => "Merge commit",
            Self::Squash => "Squash and merge",
            Self::Rebase => "Rebase",
        }
    }

    /// The dialog's button, e.g. "Merge feature into main".
    pub fn action(self, branch: &str, current: &str) -> String {
        match self {
            Self::Merge => format!("Merge {branch} into {current}"),
            Self::Squash => format!("Squash {branch} into {current}"),
            Self::Rebase => format!("Rebase {current} onto {branch}"),
        }
    }
}

fn checked(branch: &str) -> Result<(), String> {
    match branch.is_empty() || branch.starts_with('-') {
        true => Err(format!("Not a branch name: {branch}")),
        false => Ok(()),
    }
}

/// Brings `branch` into the current one; a conflict stops it with the conflicts to resolve.
pub fn merge(repo: &Path, branch: &str, strategy: Strategy) -> Result<(), String> {
    checked(branch)?;
    let args: &[&str] = match strategy {
        // A commit of its own even where git could just move the branch ahead, as the dialog says.
        Strategy::Merge => &["merge", "--no-ff", "--no-edit", branch],
        Strategy::Squash => &["merge", "--squash", branch],
        Strategy::Rebase => &["-c", "core.editor=true", "rebase", branch],
    };
    git(repo, args).map(drop)
}

/// Checks out `remote` (`origin/x`) as a local branch tracking it.
pub fn track(repo: &Path, remote: &str) -> Result<(), String> {
    checked(remote)?;
    git(repo, &["switch", "--track", remote]).map(drop)
}

/// Brings the current branch up to `remote`, which has all of its commits and more.
pub fn catch_up(repo: &Path, remote: &str) -> Result<(), String> {
    checked(remote)?;
    git(repo, &["merge", "--ff-only", remote]).map(drop)
}

/// Commits on `branch` that `onto` doesn't have.
pub fn incoming(repo: &Path, onto: &str, branch: &str) -> usize {
    let range = format!("{onto}..{branch}");
    git(repo, &["rev-list", "--count", &range]).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

/// Files that would conflict if `branch` were merged into `onto` (`git merge-tree`, git 2.38+);
/// `None` when git can't tell.
pub fn conflicts(repo: &Path, onto: &str, branch: &str) -> Option<Vec<String>> {
    checked(branch).ok()?;
    let args = ["merge-tree", "--write-tree", "--name-only", "--no-messages", onto, branch];
    let out = run(repo, &args, None, &[0, 1]).ok()?;
    // The first line is the merged tree; the rest the conflicted paths.
    Some(out.lines().skip(1).filter(|l| !l.is_empty()).map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branches_and_the_current_one() {
        let out = "refs/heads/main\t*\nrefs/heads/feat/x\t \nrefs/remotes/origin/HEAD\t \n\
                   refs/remotes/origin/main\t \nrefs/remotes/origin/fix\t \n";
        let list = parse(out);
        assert_eq!(list.local, ["main", "feat/x"]);
        assert_eq!(list.current.as_deref(), Some("main"));
        assert_eq!(list.remote, ["origin/main", "origin/fix"]);
        assert_eq!(list.remote_only().collect::<Vec<_>>(), ["origin/fix"]);
        assert_eq!(local_name("origin/feat/x"), "feat/x");
    }
}
