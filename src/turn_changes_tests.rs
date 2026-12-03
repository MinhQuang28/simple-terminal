use std::fs;
use std::process::Command;

use super::*;

fn run(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

/// A fresh folder, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("repodeck-turn-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A repo with one committed file and one edit already pending before the turn.
fn repo() -> Scratch {
    let dir = Scratch::new();
    let path = dir.path();
    run(path, &["init", "-q"]);
    run(path, &["config", "user.email", "test@example.com"]);
    run(path, &["config", "user.name", "Test"]);
    fs::write(path.join("a.txt"), "one\ntwo\n").unwrap();
    fs::write(path.join("b.txt"), "keep\n").unwrap();
    run(path, &["add", "."]);
    run(path, &["commit", "-qm", "init"]);
    fs::write(path.join("b.txt"), "keep\nedited before\n").unwrap();
    dir
}

#[test]
fn counts_only_what_the_turn_changed() {
    let dir = repo();
    let base = start(dir.path()).expect("a git repo");
    fs::write(dir.path().join("a.txt"), "one\n2\nthree\n").unwrap();
    fs::write(dir.path().join("new.txt"), "x\ny\n").unwrap();
    let summary = finish(&base, Some("task".into()), 1);
    let files: Vec<_> = summary.files.iter().map(|f| (f.path.as_str(), f.added, f.removed)).collect();
    // b.txt was already edited before the turn, so it isn't the turn's.
    assert_eq!(files, [("a.txt", Some(2), Some(1)), ("new.txt", Some(2), Some(0))]);
    assert_eq!(summary.short(), "2 files · +4 −1");
}

#[test]
fn a_turn_that_changed_nothing_says_so() {
    let dir = repo();
    let base = start(dir.path()).unwrap();
    assert_eq!(finish(&base, None, 1).short(), "No changes");
}

#[test]
fn outside_a_repo_there_is_no_base() {
    let dir = Scratch::new();
    assert!(start(dir.path()).is_none());
}

#[test]
fn binary_files_have_no_line_counts() {
    let files = parse_numstat("-\t-\timg.png\n3\t0\tsrc/a b.rs\n");
    assert_eq!(files[0], FileChange { path: "img.png".into(), added: None, removed: None });
    assert_eq!(files[1].path, "src/a b.rs");
}
