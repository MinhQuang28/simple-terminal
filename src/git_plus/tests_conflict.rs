//! Conflicts, error explanations, co-authors and the ops runner.

use std::path::Path;

use super::commit::{self, Draft};
use super::conflict::{self, Operation};
use super::explain::{self, Fix};
use super::ops::{self, GitOp};
use super::tests::Repo;
use crate::git_sync::Sync;

/// `main` and `feature` both change a.txt's only line.
fn diverged() -> Repo {
    let repo = Repo::new();
    repo.sh(&["checkout", "-q", "-b", "feature"]);
    repo.write("a.txt", "theirs\n");
    repo.sh(&["commit", "-qam", "feature"]);
    repo.sh(&["checkout", "-q", "main"]);
    repo.write("a.txt", "ours\n");
    repo.sh(&["commit", "-qam", "main"]);
    repo
}

#[test]
fn merge_conflict_names_both_branches_and_takes_a_side() {
    let repo = diverged();
    assert!(repo.sh_err(&["merge", "feature"]));
    let progress = conflict::in_progress(&repo.0).unwrap();
    assert_eq!(
        (progress.operation, progress.ours.as_str(), progress.theirs.as_str()),
        (Operation::Merge, "main", "feature")
    );
    let file = repo.tree().conflicted[0].clone();
    conflict::use_side(&repo.0, &file, false).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "theirs\n");
    conflict::continue_op(&repo.0, Operation::Merge).unwrap();
    assert_eq!(conflict::in_progress(&repo.0), None);
    assert!(repo.sh(&["log", "-1", "--format=%s"]).contains("Merge branch 'feature'"));
}

#[test]
fn rebase_swaps_ours_and_theirs_and_aborts() {
    let repo = diverged();
    repo.sh(&["checkout", "-q", "feature"]);
    assert!(repo.sh_err(&["rebase", "main"]));
    let progress = conflict::in_progress(&repo.0).unwrap();
    assert_eq!(
        (progress.operation, progress.ours.as_str(), progress.theirs.as_str()),
        (Operation::Rebase, "main", "feature")
    );
    let file = repo.tree().conflicted[0].clone();
    conflict::use_side(&repo.0, &file, true).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "ours\n", "ours is main while rebasing onto it");
    conflict::abort(&repo.0, Operation::Rebase).unwrap();
    assert_eq!(conflict::in_progress(&repo.0), None);
    assert_eq!(repo.read("a.txt").unwrap(), "theirs\n");
}

#[test]
fn delete_modify_conflict_removes_the_file_for_the_deleting_side() {
    let repo = Repo::new();
    repo.sh(&["checkout", "-q", "-b", "feature"]);
    repo.sh(&["rm", "-q", "a.txt"]);
    repo.sh(&["commit", "-qm", "delete"]);
    repo.sh(&["checkout", "-q", "main"]);
    repo.write("a.txt", "changed\n");
    repo.sh(&["commit", "-qam", "change"]);
    assert!(repo.sh_err(&["merge", "feature"]));
    let file = repo.tree().conflicted[0].clone();
    conflict::use_side(&repo.0, &file, false).unwrap();
    assert_eq!(repo.read("a.txt"), None);
    assert!(repo.tree().conflicted.is_empty());
}

#[test]
fn explains_common_failures() {
    let push =
        explain::explain("Couldn't push", " ! [rejected]  main -> main (fetch first)\nerror: failed to push");
    assert_eq!(push.fixes, [Fix::Sync(Sync::PullRebase), Fix::Sync(Sync::PullMerge)]);
    let lease = explain::explain("Couldn't force push", " ! [rejected] main -> main (stale info)");
    assert_eq!(lease.fixes, [Fix::Sync(Sync::Fetch)]);
    let lock =
        explain::explain("Couldn't stage", "fatal: Unable to create '/r/.git/index.lock': File exists.");
    assert_eq!(lock.fixes, [Fix::RemoveLock("/r/.git/index.lock".into())]);
    let other = explain::explain("Couldn't commit", "hook says\nno way\n");
    assert_eq!((other.hint.as_str(), other.fixes.len()), ("no way", 0));
    assert_eq!(Fix::Sync(Sync::PullMerge).label(), "Pull with Merge");
}

#[test]
fn removes_only_lock_files_inside_the_git_directory() {
    let repo = Repo::new();
    let lock = repo.0.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    assert!(explain::remove_lock(&repo.0, &repo.0.join("a.txt")).is_err());
    assert!(explain::remove_lock(&repo.0, Path::new("/tmp/x.lock")).is_err());
    let lock = std::fs::canonicalize(lock).unwrap();
    explain::remove_lock(&repo.0, &lock).unwrap();
    assert!(!lock.exists());
}

#[test]
fn co_author_trailers_and_merge_messages() {
    assert_eq!(commit::with_co_author("", "A <a@x>"), "Co-authored-by: A <a@x>");
    assert_eq!(commit::with_co_author("body", "A <a@x>"), "body\n\nCo-authored-by: A <a@x>");
    let two = commit::with_co_author("body\n\nCo-authored-by: A <a@x>", "B <b@x>");
    assert_eq!(two, "body\n\nCo-authored-by: A <a@x>\nCo-authored-by: B <b@x>");
    assert_eq!(commit::with_co_author(&two, "B <b@x>"), two);
    assert_eq!(
        conflict::merged_name("Merge remote-tracking branch 'origin/x' into main"),
        Some("origin/x".into())
    );
    let repo = Repo::new();
    repo.sh(&["-c", "user.name=Other", "-c", "user.email=o@x", "commit", "-q", "--allow-empty", "-m", "o"]);
    assert_eq!(commit::recent_authors(&repo.0), ["Other <o@x>"]);
}

#[test]
fn ops_offer_undo_for_commits_and_discards() {
    let repo = Repo::new();
    repo.write("a.txt", "two\n");
    let draft = Draft { summary: "two".into(), ..Draft::default() };
    let outcome = ops::run(&repo.0, GitOp::Commit { draft, push: None });
    assert!(outcome.committed && outcome.error.is_none());
    let Some((_, undo)) = outcome.undo else { panic!("no undo") };
    assert!(ops::run(&repo.0, undo).error.is_none());
    assert_eq!(repo.tree().staged.len(), 1);

    let outcome = ops::run(&repo.0, GitOp::Discard(repo.tree().staged));
    assert_eq!(repo.read("a.txt").unwrap(), "one\n");
    let Some((_, undo)) = outcome.undo else { panic!("no undo") };
    ops::run(&repo.0, undo);
    assert_eq!(repo.read("a.txt").unwrap(), "two\n");

    let failed = ops::run(&repo.0, GitOp::Sync(Sync::Push));
    assert!(failed.error.is_some_and(|e| e.title == "Couldn't push"));
}
