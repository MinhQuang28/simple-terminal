//! Ported from Git Plus's `working-tree-and-commit-actions-tests` and `discard-undo-tests`.

use std::collections::HashSet;
use std::path::PathBuf;

use super::commit::{self, Draft};
use super::working_tree::{self, Area};
use super::{git, patch, stage};

/// A throwaway repository with one commit of `a.txt` = "one\n", removed when dropped.
pub(super) struct Repo(pub(super) PathBuf);

impl Repo {
    pub(super) fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("repodeck-gitplus-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Self(dir);
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "test@example.com"],
            &["config", "user.name", "Test"],
            &["config", "commit.gpgsign", "false"],
        ] {
            repo.sh(args);
        }
        repo.write("a.txt", "one\n");
        repo.sh(&["add", "a.txt"]);
        repo.sh(&["commit", "-qm", "first"]);
        repo
    }
    pub(super) fn sh(&self, args: &[&str]) -> String {
        git(&self.0, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
    }
    /// Runs git expecting it to fail (a merge stopping on conflicts); true when it did.
    pub(super) fn sh_err(&self, args: &[&str]) -> bool {
        git(&self.0, args).is_err()
    }
    pub(super) fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
    pub(super) fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(path)).ok()
    }
    pub(super) fn tree(&self) -> working_tree::WorkingTree {
        working_tree::read(&self.0).unwrap()
    }
    /// The diff line ids whose text (without its +/- sign) is one of `texts`.
    fn ids(raw: &str, texts: &[&str]) -> HashSet<usize> {
        let changed = |l: &str| {
            (l.starts_with('+') || l.starts_with('-')) && !l.starts_with("+++") && !l.starts_with("---")
        };
        raw.split('\n')
            .enumerate()
            .filter(|(_, l)| changed(l) && texts.contains(&&l[1..]))
            .map(|(i, _)| i)
            .collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn porcelain_parser_splits_areas() {
    let h = "N... 100644 100644 100644 h1 h2";
    let out = [
        format!("1 MM {h} a.txt"),
        "? new.txt".into(),
        format!("2 R. {h} R100 b.txt"),
        "old.txt".into(),
        format!("1 D. {h} gone.txt"),
        "u UU N... 100644 100644 100644 100644 h1 h2 h3 c.txt".into(),
        "# branch.head main".into(),
    ]
    .join("\0")
        + "\0";
    let tree = working_tree::parse(&out);
    let paths =
        |files: &[working_tree::ChangedFile]| files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths(&tree.staged), ["a.txt", "b.txt", "gone.txt"]);
    assert_eq!(paths(&tree.unstaged), ["a.txt", "new.txt"]);
    assert_eq!(paths(&tree.conflicted), ["c.txt"]);
    assert_eq!(tree.staged[1].old_path.as_deref(), Some("old.txt"));
    assert_eq!(tree.staged[1].pathspec(), ["old.txt", "b.txt"]);
    assert_eq!(tree.unstaged[1].status, '?');
}

#[test]
fn numstat_handles_renames_and_binary_files() {
    let counts = working_tree::numstat("3\t1\ta.txt\0-\t-\timg.png\x002\t0\t\0old.txt\0new.txt\0");
    assert_eq!(counts["a.txt"], (Some(3), Some(1)));
    assert_eq!(counts["img.png"], (None, None));
    assert_eq!(counts["new.txt"], (Some(2), Some(0)));
}

#[test]
fn stage_unstage_commit_amend_and_undo() {
    let repo = Repo::new();
    repo.write("a.txt", "one\ntwo\n");
    repo.write("new.txt", "hello\n");
    let tree = repo.tree();
    assert_eq!(tree.unstaged.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a.txt", "new.txt"]);
    assert_eq!((tree.unstaged[0].additions, tree.unstaged[0].deletions), (Some(1), Some(0)));
    assert!(working_tree::diff(&repo.0, &tree.unstaged[1], 3).unwrap().contains("+hello"));

    stage::stage(&repo.0, &tree.unstaged[..1]).unwrap();
    let tree = repo.tree();
    assert_eq!(tree.staged.len(), 1);
    assert!(working_tree::diff(&repo.0, &tree.staged[0], 3).unwrap().contains("+two"));

    let draft = |summary: &str, description: &str, amend| Draft {
        summary: summary.into(),
        description: description.into(),
        amend,
    };
    commit::commit(&repo.0, &draft("two", "", false)).unwrap();
    let tree = repo.tree();
    assert!(tree.staged.is_empty());
    assert_eq!(tree.unstaged[0].path, "new.txt", "only what was staged is committed");

    stage::stage_all(&repo.0).unwrap();
    commit::commit(&repo.0, &draft("two + new", "body", true)).unwrap();
    assert_eq!(repo.sh(&["log", "--format=%s"]), "two + new\nfirst\n");
    assert_eq!(commit::last_message(&repo.0), Some(("two + new".into(), "body".into())));

    commit::undo_last_commit(&repo.0).unwrap();
    assert_eq!(repo.tree().staged.len(), 2, "the undone commit's changes stay staged");
    stage::unstage_all(&repo.0).unwrap();
    assert!(repo.tree().staged.is_empty());

    // Nothing staged: the commit stages everything first.
    let summary = commit::commit(&repo.0, &draft("all", "", false)).unwrap();
    assert!(summary.contains("all"), "{summary}");
    assert!(repo.tree().is_empty());
    assert!(commit::commit(&repo.0, &draft("  ", "", false)).is_err());
}

#[test]
fn line_and_hunk_staging() {
    let repo = Repo::new();
    repo.write("a.txt", "one\ntwo\nthree\nfour\n");
    repo.sh(&["commit", "-qam", "base"]);
    repo.write("a.txt", "ONE\ntwo\nthree\nFOUR\n");
    let raw = working_tree::diff(&repo.0, &repo.tree().unstaged[0], 0).unwrap();

    // Stage only "one" → "ONE".
    let patch = patch::build(&raw, &Repo::ids(&raw, &["one", "ONE"]), false).unwrap();
    patch::apply(&repo.0, &patch, true, false).unwrap();
    assert_eq!(repo.sh(&["show", ":a.txt"]), "ONE\ntwo\nthree\nfour\n");

    // Unstage it again, as a whole hunk of the staged diff.
    let staged = working_tree::diff(&repo.0, &repo.tree().staged[0], 0).unwrap();
    let hunk = staged.split('\n').position(|l| l.starts_with("@@")).unwrap();
    let patch = patch::build(&staged, &patch::hunk_lines(&staged, hunk), true).unwrap();
    patch::apply(&repo.0, &patch, true, true).unwrap();
    let tree = repo.tree();
    assert!(tree.staged.is_empty());

    // Discard only "four" → "FOUR" in the worktree.
    let raw = working_tree::diff(&repo.0, &tree.unstaged[0], 0).unwrap();
    let patch = patch::build(&raw, &Repo::ids(&raw, &["four", "FOUR"]), true).unwrap();
    patch::apply(&repo.0, &patch, false, true).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "ONE\ntwo\nthree\nfour\n");
    assert_eq!(patch::build(&raw, &HashSet::new(), false), None);
}

#[test]
fn line_staging_with_default_context() {
    let repo = Repo::new();
    let text = |f: &dyn Fn(u32) -> String| (1..=12).map(f).collect::<Vec<_>>().join("\n") + "\n";
    repo.write("a.txt", &text(&|n| format!("line{n}")));
    repo.sh(&["commit", "-qam", "base"]);
    repo.write(
        "a.txt",
        &text(&|n| match n {
            2 => "TWO".into(),
            11 => "ELEVEN".into(),
            n => format!("line{n}"),
        }),
    );
    let raw = working_tree::diff(&repo.0, &repo.tree().unstaged[0], 3).unwrap();
    let patch = patch::build(&raw, &Repo::ids(&raw, &["line11", "ELEVEN"]), false).unwrap();
    patch::apply(&repo.0, &patch, true, false).unwrap();
    let index = repo.sh(&["show", ":a.txt"]);
    assert!(index.contains("ELEVEN") && index.contains("line2\n"), "{index}");
}

#[test]
fn undo_restores_staged_and_unstaged_parts_and_untracked_files() {
    let repo = Repo::new();
    repo.write("a.txt", "one\nstaged\n");
    repo.sh(&["add", "a.txt"]);
    repo.write("a.txt", "one\nstaged\nunstaged\n");
    repo.write("dir/new.txt", "untracked\n");
    let tree = repo.tree();
    let files: Vec<_> = tree.staged.iter().chain(&tree.unstaged).cloned().collect();
    let backup = stage::discard_with_backup(&repo.0, &files).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "one\n");
    assert_eq!(repo.read("dir/new.txt"), None);

    stage::restore(&repo.0, &backup).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "one\nstaged\nunstaged\n");
    assert_eq!(repo.read("dir/new.txt").unwrap(), "untracked\n");
    assert_eq!(repo.sh(&["show", ":a.txt"]), "one\nstaged\n");
    assert!(repo.tree().unstaged.iter().any(|f| f.path == "dir/new.txt" && f.status == '?'));
}

#[test]
fn undo_of_unstaged_only_discard_keeps_staged_part_and_new_files_come_back_staged() {
    let repo = Repo::new();
    repo.write("a.txt", "one\nstaged\n");
    repo.sh(&["add", "a.txt"]);
    repo.write("a.txt", "one\nstaged\nunstaged\n");
    let backup = stage::discard_with_backup(&repo.0, &repo.tree().unstaged).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "one\nstaged\n");
    stage::restore(&repo.0, &backup).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "one\nstaged\nunstaged\n");

    repo.write("b.txt", "added\n");
    repo.sh(&["add", "b.txt"]);
    let added: Vec<_> = repo.tree().staged.into_iter().filter(|f| f.path == "b.txt").collect();
    let backup = stage::discard_with_backup(&repo.0, &added).unwrap();
    assert_eq!(repo.read("b.txt"), None);
    stage::restore(&repo.0, &backup).unwrap();
    assert_eq!(repo.read("b.txt").unwrap(), "added\n");
    assert!(
        repo.tree().staged.iter().any(|f| f.path == "b.txt" && f.status == 'A' && f.area == Area::Staged)
    );
}

#[test]
fn refuses_paths_outside_the_repository() {
    let repo = Repo::new();
    let file = |path: &str| working_tree::ChangedFile {
        status: '?',
        path: path.into(),
        old_path: None,
        area: Area::Unstaged,
        additions: None,
        deletions: None,
    };
    assert!(stage::discard(&repo.0, &[file("../escape.txt")]).is_err());
    assert!(stage::snapshot(&repo.0, &[file("/etc/hosts")]).is_err());
}

#[test]
fn unborn_branch_unstages_and_undoes_the_first_commit() {
    let repo = Repo::new();
    repo.sh(&["update-ref", "-d", "HEAD"]);
    assert!(!super::has_head(&repo.0));
    stage::unstage_all(&repo.0).unwrap();
    assert_eq!(repo.tree().unstaged[0].status, '?');
    commit::commit(&repo.0, &Draft { summary: "root".into(), ..Draft::default() }).unwrap();
    commit::undo_last_commit(&repo.0).unwrap();
    assert!(!super::has_head(&repo.0));
    assert_eq!(repo.tree().staged[0].status, 'A', "the first commit's files stay staged");
    assert!(commit::undo_last_commit(&repo.0).is_err());
}
