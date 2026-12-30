//! Fetching, pulling and pushing the current branch from the Git view.

use std::path::Path;

use crate::git_commit::git;
use crate::git_status::GitStatus;

/// What would bring the branch and its remote counterpart back in step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sync {
    Push,
    Pull,
    /// First push of a branch with no upstream, to the named remote.
    Publish(String),
    Fetch,
    /// Pull replaying local commits on top of the remote's, for a diverged branch.
    PullRebase,
    /// Pull with a merge commit, for a diverged branch.
    PullMerge,
    /// Push over the remote's commits, unless some of them were never part of the local branch:
    /// someone else pushed them. Going by the last fetch alone wouldn't tell, as Repodeck fetches
    /// in the background.
    ForcePush,
}

impl Sync {
    /// The next step for `status`, if any. Pulling comes first: a push is refused while behind.
    pub fn of(status: &GitStatus) -> Option<Self> {
        if status.behind > 0 {
            Some(Self::Pull)
        } else if status.ahead > 0 {
            Some(Self::Push)
        } else {
            status.publish_to.clone().map(Self::Publish)
        }
    }

    /// Shown on the button while git runs.
    pub fn running(&self) -> &'static str {
        match self {
            Self::Push => "Pushing…",
            Self::Pull => "Pulling…",
            Self::Publish(_) => "Publishing…",
            Self::Fetch => "Fetching…",
            Self::PullRebase => "Rebasing…",
            Self::PullMerge => "Merging…",
            Self::ForcePush => "Force pushing…",
        }
    }

    /// For "Couldn't push: …".
    pub fn verb(&self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Pull => "pull",
            Self::Publish(_) => "publish",
            Self::Fetch => "fetch",
            Self::PullRebase => "rebase",
            Self::PullMerge => "merge",
            Self::ForcePush => "force push",
        }
    }

    /// Past tense for the toast, e.g. "Pushed".
    pub fn done(&self) -> &'static str {
        match self {
            Self::Push => "Pushed",
            Self::Pull => "Pulled",
            Self::Publish(_) => "Published",
            Self::Fetch => "Fetched",
            Self::PullRebase => "Rebased",
            Self::PullMerge => "Merged",
            Self::ForcePush => "Force pushed",
        }
    }

    /// Runs it in `repo`; the error is what git printed. A pull merges or rebases as the user's
    /// git config says, without opening an editor for the merge message.
    pub fn run(&self, repo: &Path) -> Result<(), String> {
        match self {
            Self::Push => git(repo, &["push"]),
            Self::Pull => git(repo, &["pull", "--no-edit"]),
            Self::Publish(remote) => git(repo, &["push", "--set-upstream", remote, "HEAD"]),
            Self::Fetch => git(repo, &["fetch", "--prune"]),
            Self::PullRebase => git(repo, &["pull", "--rebase", "--no-edit"]),
            Self::PullMerge => git(repo, &["pull", "--no-rebase", "--no-edit"]),
            Self::ForcePush => git(repo, &["push", "--force-with-lease", "--force-if-includes"]),
        }
        .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn picks_the_next_step() {
        let status = |ahead, behind, publish_to: Option<&str>| GitStatus {
            ahead,
            behind,
            publish_to: publish_to.map(str::to_owned),
            ..GitStatus::default()
        };
        assert_eq!(Sync::of(&status(0, 0, None)), None);
        assert_eq!(Sync::of(&status(2, 0, None)), Some(Sync::Push));
        assert_eq!(Sync::of(&status(2, 1, None)), Some(Sync::Pull));
        assert_eq!(Sync::of(&status(0, 0, Some("origin"))), Some(Sync::Publish("origin".into())));
    }

    #[test]
    fn publishes_pushes_and_pulls() {
        let root = std::env::temp_dir().join(format!("repodeck-sync-{}", uuid::Uuid::new_v4()));
        let (remote, work, other) = (root.join("remote.git"), root.join("work"), root.join("other"));
        std::fs::create_dir_all(&work).unwrap();
        let run = |dir: &Path, args: &[&str]| {
            let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
            assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        let identify = |dir: &Path| {
            run(dir, &["config", "user.email", "test@example.com"]);
            run(dir, &["config", "user.name", "Test"]);
            run(dir, &["config", "commit.gpgsign", "false"]);
        };
        run(&root, &["init", "-q", "--bare", "remote.git"]);
        run(&work, &["init", "-q", "-b", "main"]);
        identify(&work);
        run(&work, &["remote", "add", "origin", remote.to_str().unwrap()]);
        run(&work, &["commit", "-q", "--allow-empty", "-m", "first"]);

        let status = crate::git_status::read_status(&work).unwrap();
        assert_eq!(Sync::of(&status), Some(Sync::Publish("origin".into())));
        Sync::of(&status).unwrap().run(&work).unwrap();
        assert_eq!(Sync::of(&crate::git_status::read_status(&work).unwrap()), None);

        run(&work, &["commit", "-q", "--allow-empty", "-m", "second"]);
        let status = crate::git_status::read_status(&work).unwrap();
        assert_eq!(Sync::of(&status), Some(Sync::Push));
        Sync::Push.run(&work).unwrap();

        run(&root, &["clone", "-q", "-b", "main", remote.to_str().unwrap(), "other"]);
        identify(&other);
        run(&other, &["commit", "-q", "--allow-empty", "-m", "third"]);
        Sync::Push.run(&other).unwrap();
        run(&work, &["fetch", "-q"]);
        assert_eq!(Sync::of(&crate::git_status::read_status(&work).unwrap()), Some(Sync::Pull));
        Sync::Pull.run(&work).unwrap();
        assert_eq!(Sync::of(&crate::git_status::read_status(&work).unwrap()), None);

        // Diverged: rebase onto the remote, then rewrite and force push with lease.
        run(&other, &["commit", "-q", "--allow-empty", "-m", "fourth"]);
        Sync::Push.run(&other).unwrap();
        run(&work, &["commit", "-q", "--allow-empty", "-m", "local"]);
        Sync::Fetch.run(&work).unwrap();
        let status = crate::git_status::read_status(&work).unwrap();
        assert_eq!((status.ahead, status.behind), (1, 1));
        Sync::PullRebase.run(&work).unwrap();
        Sync::Push.run(&work).unwrap();
        run(&work, &["commit", "-q", "--amend", "--allow-empty", "-m", "local, amended"]);
        assert!(Sync::Push.run(&work).is_err(), "an amended pushed commit needs a force push");
        Sync::ForcePush.run(&work).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }
}
