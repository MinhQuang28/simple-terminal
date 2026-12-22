use std::fs;

use super::*;
use crate::git_commit::git;

/// A folder with a repo in `main`, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("repodeck-compare-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join("main")).unwrap();
        let root = root.canonicalize().unwrap();
        let repo = root.join("main");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "test@example.com"],
            &["config", "user.name", "Test"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(&repo, args).unwrap();
        }
        fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&repo, &["add", "."]).unwrap();
        git(&repo, &["commit", "-qm", "first"]).unwrap();
        Self(root)
    }

    fn repo(&self) -> PathBuf {
        self.0.join("main")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn both_sides_start_alike_and_show_all_they_changed() {
    let dir = Scratch::new();
    let [a, b] = check_out(&dir.repo(), "Add dark mode").unwrap();
    assert_eq!((a.branch.as_str(), b.branch.as_str()), ("a-add-dark-mode", "b-add-dark-mode"));
    assert_eq!(a.path, dir.0.join("main-a-add-dark-mode"));
    assert_eq!(a.base, b.base);

    // One commits its work, the other leaves it; both show it whole.
    fs::write(a.path.join("a.txt"), "one\ntwo\n").unwrap();
    git(&a.path, &["commit", "-qam", "done"]).unwrap();
    fs::write(a.path.join("late.txt"), "x\n").unwrap();
    let files = |side: &Checkout| {
        changes(&side.path, &side.base).into_iter().map(|f| (f.path, f.added)).collect::<Vec<_>>()
    };
    assert_eq!(files(&a), [("a.txt".to_string(), Some(1)), ("late.txt".to_string(), Some(1))]);
    assert_eq!(files(&b), []);

    // The same task again gets names of its own.
    let [again, _] = check_out(&dir.repo(), "Add dark mode").unwrap();
    assert_eq!(again.branch, "a-add-dark-mode-2");
}

#[test]
fn nothing_is_left_when_the_second_worktree_cannot_be_made() {
    let dir = Scratch::new();
    let taken = dir.0.join("main-b-add-dark-mode");
    fs::create_dir_all(&taken).unwrap();
    fs::write(taken.join("mine.txt"), "x").unwrap();
    assert!(check_out(&dir.repo(), "Add dark mode").is_err());
    assert!(!dir.0.join("main-a-add-dark-mode").exists());
    assert!(taken.join("mine.txt").exists());
    let branches = git(&dir.repo(), &["branch", "--format=%(refname:short)"]).unwrap();
    assert_eq!(branches, "main");
}
