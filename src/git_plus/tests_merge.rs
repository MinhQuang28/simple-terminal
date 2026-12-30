//! Branch listing, conflict preview and merging, on throwaway repos.

use super::branches::{self, Strategy};
use super::conflict;
use super::merge_plan::{MergePlan, Unpulled};
use super::ops::{self, GitOp};
use super::tests::Repo;
use crate::git_view_merge::MergeDialog;

/// `feature` adds b.txt; `main` gains `main.txt` meanwhile.
fn branched() -> Repo {
    let repo = Repo::new();
    repo.sh(&["checkout", "-q", "-b", "feature"]);
    repo.write("b.txt", "b\n");
    repo.sh(&["add", "b.txt"]);
    repo.sh(&["commit", "-qm", "feature"]);
    repo.sh(&["checkout", "-q", "main"]);
    repo.write("main.txt", "m\n");
    repo.sh(&["add", "main.txt"]);
    repo.sh(&["commit", "-qm", "main"]);
    repo
}

fn merge(branch: &str, strategy: Strategy) -> GitOp {
    GitOp::Merge { branch: branch.into(), into: "main".into(), strategy, catch_up: None }
}

#[test]
fn lists_branches_and_previews_a_clean_merge() {
    let repo = branched();
    let list = branches::list(&repo.0).unwrap();
    assert_eq!(list.current.as_deref(), Some("main"));
    assert_eq!(list.local.len(), 2);
    assert_eq!(branches::incoming(&repo.0, "HEAD", "feature"), 1);
    if let Some(conflicts) = branches::conflicts(&repo.0, "HEAD", "feature") {
        assert!(conflicts.is_empty());
    }
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Merge));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert!(repo.read("b.txt").is_some());
    assert_eq!(branches::incoming(&repo.0, "HEAD", "feature"), 0);
}

#[test]
fn a_merge_is_recorded_even_when_the_branch_is_only_ahead() {
    let repo = Repo::new();
    repo.sh(&["checkout", "-q", "-b", "feature"]);
    repo.sh(&["commit", "-q", "--allow-empty", "-m", "feature"]);
    repo.sh(&["checkout", "-q", "main"]);
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Merge));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(repo.sh(&["rev-list", "--count", "--merges", "HEAD"]).trim(), "1");
}

#[test]
fn squash_stages_the_branch_without_committing() {
    let repo = branched();
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Squash));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(repo.tree().staged.len(), 1);
}

#[test]
fn rebase_replays_the_current_branch() {
    let repo = branched();
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Rebase));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert_eq!(repo.sh(&["rev-list", "--count", "HEAD"]).trim(), "3");
}

#[test]
fn a_conflicting_merge_stops_for_the_conflicts_section() {
    let repo = Repo::new();
    repo.sh(&["checkout", "-q", "-b", "feature"]);
    repo.write("a.txt", "theirs\n");
    repo.sh(&["commit", "-qam", "feature"]);
    repo.sh(&["checkout", "-q", "main"]);
    repo.write("a.txt", "ours\n");
    repo.sh(&["commit", "-qam", "main"]);
    if let Some(conflicts) = branches::conflicts(&repo.0, "HEAD", "feature") {
        assert_eq!(conflicts, ["a.txt"]);
    }
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Merge));
    assert!(outcome.error.is_none());
    assert!(conflict::in_progress(&repo.0).is_some());
}

#[test]
fn refuses_option_like_names() {
    let repo = branched();
    assert!(branches::merge(&repo.0, "--abort", Strategy::Merge).is_err());
    assert!(branches::track(&repo.0, "-x").is_err());
}

/// A repo on `main` whose remote got a commit on `develop`, fetched but not pulled. `develop` is
/// otherwise merged already.
fn behind_its_remote() -> (Repo, Repo) {
    let (remote, repo) = (Repo::new(), Repo::new());
    repo.sh(&["remote", "add", "origin", remote.0.to_str().unwrap()]);
    repo.sh(&["branch", "develop"]);
    repo.sh(&["push", "-q", "--force", "origin", "develop", "main:production"]);
    remote.sh(&["checkout", "-q", "develop"]);
    remote.write("new.txt", "new\n");
    remote.sh(&["add", "."]);
    remote.sh(&["commit", "-qm", "merged on the remote"]);
    repo.sh(&["fetch", "-q"]);
    (remote, repo)
}

fn plan(repo: &Repo, branch: &str) -> MergePlan {
    MergePlan::read(&repo.0, &branches::list(&repo.0).unwrap(), branch)
}

fn on(remote: &str, commits: usize) -> Option<Unpulled> {
    Some(Unpulled { remote: remote.into(), commits })
}

#[test]
fn commits_never_pulled_are_merged_from_the_remote_branch() {
    let (_remote, repo) = behind_its_remote();
    assert_eq!(branches::incoming(&repo.0, "HEAD", "develop"), 0, "nothing new locally");
    let read = plan(&repo, "develop");
    assert_eq!((read.newer.clone(), read.left_out.clone(), read.incoming), (on("origin/develop", 1), None, 1));
    let outcome = ops::run(&repo.0, merge(read.source("develop"), Strategy::Merge));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert!(repo.read("new.txt").is_some());
    assert_eq!(plan(&repo, "develop").incoming, 0);
}

#[test]
fn a_local_branch_with_commits_of_its_own_is_merged_as_it_is() {
    let (_remote, repo) = behind_its_remote();
    repo.sh(&["checkout", "-q", "develop"]);
    repo.sh(&["commit", "-q", "--allow-empty", "-m", "mine"]);
    repo.sh(&["checkout", "-q", "main"]);
    let read = plan(&repo, "develop");
    assert_eq!((read.source("develop"), read.incoming), ("develop", 1));
    assert_eq!((read.newer.clone(), read.left_out), (None, on("origin/develop", 1)));
}

#[test]
fn a_branch_that_tracks_another_ones_remote_is_still_merged_itself() {
    let (_remote, repo) = behind_its_remote();
    repo.sh(&["branch", "feature"]);
    repo.sh(&["branch", "-q", "--set-upstream-to=origin/develop", "feature"]);
    let read = plan(&repo, "feature");
    assert_eq!((read.source("feature"), read.incoming), ("feature", 0));
}

#[test]
fn the_current_branch_is_brought_up_to_its_remote_first() {
    let (remote, repo) = behind_its_remote();
    repo.sh(&["checkout", "-q", "-b", "production"]);
    remote.sh(&["checkout", "-q", "production"]);
    remote.write("hotfix.txt", "fix\n");
    remote.sh(&["add", "."]);
    remote.sh(&["commit", "-qm", "hotfix"]);
    repo.sh(&["fetch", "-q"]);
    let read = plan(&repo, "develop");
    assert_eq!((read.catch_up.clone(), read.incoming), (on("origin/production", 1), 1));
    let op = GitOp::Merge {
        branch: read.source("develop").into(),
        into: "production".into(),
        strategy: Strategy::Merge,
        catch_up: read.catch_up.map(|there| there.remote),
    };
    let outcome = ops::run(&repo.0, op);
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert!(repo.read("hotfix.txt").is_some() && repo.read("new.txt").is_some());
    assert_eq!(branches::incoming(&repo.0, "HEAD", "origin/production"), 0, "a push isn't refused");
}

#[test]
fn opening_the_dialog_finds_commits_nobody_fetched() {
    let (remote, repo) = behind_its_remote();
    remote.sh(&["commit", "-q", "--allow-empty", "-m", "newer still"]);
    let (ctx, known) = (egui::Context::default(), branches::list(&repo.0).unwrap());
    let mut dialog = MergeDialog::open(&repo.0, known, Some("develop".into()), Strategy::Merge, &ctx);
    assert!(dialog.waiting() && dialog.plan().is_none(), "nothing is said before the remote answers");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(7);
    while dialog.plan().is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
        dialog.update(&repo.0, &ctx);
    }
    assert_eq!(dialog.plan().map(|p| (p.newer, p.incoming)), Some((on("origin/develop", 2), 2)));
    assert!(!dialog.unreachable());
}
