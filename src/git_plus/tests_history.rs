//! History: log parsing and paging, search, a commit's files and diff, the graph, and the
//! commit menu's actions.

use super::commit_actions::{self, ResetMode};
use super::graph::{Graph, Segment};
use super::history::{self, Commit, Query};
use super::ops::{self, GitOp};
use super::tests::Repo;

fn commit(hash: &str, parents: &[&str]) -> Commit {
    Commit {
        hash: hash.into(),
        short: hash.into(),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        author: String::new(),
        email: String::new(),
        time: 0,
        subject: String::new(),
        refs: Vec::new(),
    }
}

#[test]
fn parses_queries() {
    let q = Query::parse("fix author:Ann path:src/ login");
    assert_eq!(
        (q.text.as_str(), q.author.as_deref(), q.paths.as_slice()),
        ("fix login", Some("Ann"), &["src/".to_string()][..])
    );
    assert!(Query::parse("  ").is_empty());
}

#[test]
fn graph_keeps_the_main_line_left_and_joins_merges() {
    // m merges b into a; both come from root.
    let commits = [commit("m", &["a", "b"]), commit("b", &["r"]), commit("a", &["r"]), commit("r", &[])];
    let rows = Graph::default().append(&commits);
    assert_eq!(rows.iter().map(|r| r.node).collect::<Vec<_>>(), [0, 1, 0, 0]);
    assert!(rows[0].merge);
    assert_eq!(rows[0].bottom, [Segment { from: 0, to: 0 }, Segment { from: 0, to: 1 }]);
    assert!(rows[2].bottom.contains(&Segment { from: 1, to: 0 }), "b's lane joins a's under a");
    assert_eq!(rows.iter().map(|r| r.width).max(), Some(2));
}

#[test]
fn logs_pages_searches_and_reads_a_commit() {
    let repo = Repo::new();
    repo.write("a.txt", "one\ntwo\n");
    repo.sh(&["commit", "-qam", "feat: second"]);
    repo.write("src/b.txt", "b\n");
    repo.sh(&["add", "-A"]);
    repo.sh(&["-c", "user.name=Ann", "commit", "-qm", "fix: third"]);
    let all = history::log(&repo.0, false, 0, 200, &Query::default()).unwrap();
    assert_eq!(
        all.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(),
        ["fix: third", "feat: second", "first"]
    );
    assert_eq!(all[0].refs, ["main"]);
    assert_eq!(history::log(&repo.0, false, 1, 1, &Query::default()).unwrap()[0].subject, "feat: second");
    let by = |raw: &str| history::log(&repo.0, false, 0, 200, &Query::parse(raw)).unwrap().len();
    assert_eq!((by("second"), by("ann"), by("path:src/"), by(&all[1].short)), (1, 1, 1, 1));

    let files = history::files(&repo.0, &all[1]).unwrap();
    assert_eq!((files[0].path.as_str(), files[0].status, files[0].additions), ("a.txt", 'M', Some(1)));
    assert!(history::diff(&repo.0, &all[1], &files[0], false).unwrap().contains("+two"));
    let root = history::files(&repo.0, &all[2]).unwrap();
    assert_eq!(root[0].status, 'A', "a root commit diffs against the empty tree");
    assert_eq!(history::message(&repo.0, &all[0].hash), "fix: third");
}

#[test]
fn commit_menu_actions() {
    let repo = Repo::new();
    repo.write("a.txt", "two\n");
    repo.sh(&["commit", "-qam", "second"]);
    let log = |r: &Repo| history::log(&r.0, false, 0, 200, &Query::default()).unwrap();
    let second = log(&repo)[0].clone();
    assert!(ops::run(&repo.0, GitOp::Revert(second.clone())).error.is_none());
    assert_eq!(repo.read("a.txt").unwrap(), "one\n");
    commit_actions::reset(&repo.0, &second.hash, ResetMode::Hard).unwrap();
    assert_eq!(repo.read("a.txt").unwrap(), "two\n");

    let first = log(&repo)[1].hash.clone();
    let tag = ops::run(&repo.0, GitOp::CreateTag { name: "v1".into(), at: first.clone() });
    assert!(tag.error.is_none());
    assert!(log(&repo)[1].refs.contains(&"tag: v1".to_string()));
    assert!(
        ops::run(&repo.0, GitOp::CreateBranch { name: "side".into(), at: first.clone() }).error.is_none()
    );
    assert_eq!(repo.sh(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "side");
    // Cherry-pick main's commit onto a third branch and come back.
    repo.sh(&["switch", "-q", "main"]);
    repo.sh(&["branch", "other", &first]);
    let mut others = commit_actions::other_branches(&repo.0);
    others.sort();
    assert_eq!(others, ["other", "side"]);
    let onto = ops::run(&repo.0, GitOp::CherryPick { hash: second.hash.clone(), onto: "other".into() });
    assert!(onto.error.is_none(), "{:?}", onto.error);
    assert_eq!(repo.sh(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "main");
    assert_eq!(repo.sh(&["log", "-1", "--format=%s", "other"]).trim(), "second");
    assert!(ops::run(&repo.0, GitOp::CheckoutCommit(first)).error.is_none());
    assert_eq!(repo.sh(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "HEAD");
}
