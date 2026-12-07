//! Branch listing, conflict preview and merging, on throwaway repos.

use super::branches::{self, Strategy};
use super::conflict;
use super::ops::{self, GitOp};
use super::tests::Repo;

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
    GitOp::Merge { branch: branch.into(), into: "main".into(), strategy }
}

#[test]
fn lists_branches_and_previews_a_clean_merge() {
    let repo = branched();
    let list = branches::list(&repo.0).unwrap();
    assert_eq!(list.current.as_deref(), Some("main"));
    assert_eq!(list.local.len(), 2);
    assert_eq!(branches::incoming(&repo.0, "feature"), 1);
    if let Some(conflicts) = branches::conflicts(&repo.0, "feature") {
        assert!(conflicts.is_empty());
    }
    let outcome = ops::run(&repo.0, merge("feature", Strategy::Merge));
    assert!(outcome.error.is_none(), "{:?}", outcome.error);
    assert!(repo.read("b.txt").is_some());
    assert_eq!(branches::incoming(&repo.0, "feature"), 0);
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
    if let Some(conflicts) = branches::conflicts(&repo.0, "feature") {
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
