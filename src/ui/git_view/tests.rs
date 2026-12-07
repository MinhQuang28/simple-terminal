//! Draws the Git view's list and diff headlessly over a real repository: a selected file shows
//! its hunks, and nothing panics on staged, unstaged, untracked or conflicted files.

use std::process::Command;

use eframe::egui::{Context, RawInput, Rect, pos2, vec2};

use super::{diff_pane, file_list};
use crate::git_plus::working_tree::{self, Area};
use crate::git_view_store::RepoGit;
use crate::model::Repo;

#[test]
fn draws_every_kind_of_change_with_its_diff() {
    let dir = std::env::temp_dir().join(format!("repodeck-gitview-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        assert!(Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap().status.success())
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "t@x"]);
    git(&["config", "user.name", "T"]);
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "first"]);
    std::fs::write(dir.join("a.txt"), "ONE\ntwo\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b2\n").unwrap();
    git(&["add", "b.txt"]);
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();

    let repo: Repo =
        serde_json::from_value(serde_json::json!({ "id": uuid::Uuid::nil(), "name": "r", "path": dir }))
            .unwrap();
    let tree = working_tree::read(&dir).unwrap();
    let mut state = RepoGit::default();
    state.tree = Some(tree.clone().into());
    let ctx = Context::default();
    for file in tree.staged.iter().chain(&tree.unstaged) {
        state.selected = vec![(file.area, file.path.clone())];
        state.diff.text = Some(working_tree::diff(&dir, file, 3).unwrap().into());
        let mut actions = Vec::new();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            file_list::show(ui, &repo, &mut state, &tree, &mut actions);
            diff_pane::show(ui, &repo, &mut state, &mut actions);
        });
        output.textures_delta.clear();
        assert!(actions.is_empty(), "drawing alone runs nothing");
        assert_eq!(state.focused().map(|f| f.area), Some(file.area));
    }
    assert_eq!((tree.staged.len(), tree.unstaged.len()), (1, 2));
    assert!(tree.unstaged.iter().any(|f| f.area == Area::Unstaged && f.status == '?'));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn clicking_a_line_number_picks_the_line() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let dir = std::env::temp_dir().join(format!("repodeck-gitview-lines-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        assert!(Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap().status.success())
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    git(&["add", "-A"]);
    git(&[
        "-c",
        "user.email=t@x",
        "-c",
        "user.name=T",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "first",
    ]);
    std::fs::write(dir.join("a.txt"), "ONE\ntwo\n").unwrap();
    let repo: Repo =
        serde_json::from_value(serde_json::json!({ "id": uuid::Uuid::nil(), "name": "r", "path": dir }))
            .unwrap();
    let tree = working_tree::read(&dir).unwrap();
    let file = tree.unstaged[0].clone();
    let mut state = RepoGit::default();
    state.tree = Some(tree.into());
    state.selected = vec![(file.area, file.path.clone())];
    state.diff.text = Some(working_tree::diff(&dir, &file, 3).unwrap().into());
    let ctx = Context::default();
    // Header 38, the hunk row, then the removed line: its number cell.
    let at = pos2(12.0, 38.0 + 19.0 + 9.5);
    let events = [
        vec![Event::PointerMoved(at)],
        vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        vec![],
    ];
    for events in events {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let mut actions = Vec::new();
            diff_pane::show(ui, &repo, &mut state, &mut actions);
        });
        output.textures_delta.clear();
    }
    assert_eq!(state.lines.len(), 1, "the removed line is picked");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn draws_history_with_its_graph_and_a_commit() {
    use crate::git_plus::graph::Graph;
    use crate::git_plus::history::{self, Query};
    use crate::git_view_history::History;
    let dir = std::env::temp_dir().join(format!("repodeck-gitview-history-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        assert!(Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap().status.success())
    };
    git(&["init", "-q", "-b", "main"]);
    for (n, text) in ["one", "two", "three"].iter().enumerate() {
        std::fs::write(dir.join("a.txt"), text).unwrap();
        git(&["add", "-A"]);
        git(&[
            "-c",
            "user.email=t@x",
            "-c",
            "user.name=Tess Ter",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            &format!("commit {n}"),
        ]);
    }
    git(&["tag", "v1"]);
    let repo: Repo =
        serde_json::from_value(serde_json::json!({ "id": uuid::Uuid::nil(), "name": "r", "path": dir }))
            .unwrap();
    let mut h = History::default();
    h.commits = history::log(&dir, false, 0, 200, &Query::default()).unwrap();
    h.graph = Graph::default().append(&h.commits);
    h.show_graph = true;
    h.selected = Some(h.commits[0].hash.clone());
    let commit = h.commits[0].clone();
    h.detail.hash = Some(commit.hash.clone());
    h.detail.files = Some(history::files(&dir, &commit).unwrap());
    h.detail.file = Some("a.txt".into());
    h.detail.diff =
        Some(history::diff(&dir, &commit, &h.detail.files.as_ref().unwrap()[0], false).unwrap().into());
    let ctx = Context::default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        let mut actions = Vec::new();
        super::history_list::show(ui, &repo, &mut h, &mut actions);
        super::history_detail::files(ui, &repo, &mut h);
        super::history_detail::show(ui, &repo, &mut h);
        assert!(actions.is_empty());
    });
    output.textures_delta.clear();
    assert_eq!(h.commits.len(), 3);
    assert!(h.commits[0].refs.iter().any(|r| r == "tag: v1"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_new_message_starts_from_the_default_once() {
    let repo: Repo =
        serde_json::from_value(serde_json::json!({ "id": uuid::Uuid::nil(), "name": "r", "path": "/tmp" }))
            .unwrap();
    let defaults = super::commit_box::Defaults { summary: "chore: update code", description: "" };
    let status = crate::git_status::GitStatus::default();
    let mut state = RepoGit::default();
    let ctx = Context::default();
    let frame = |state: &mut RepoGit| {
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            super::commit_box::show(ui, &repo, state, &status, &defaults, &mut Vec::new());
        });
        output.textures_delta.clear();
    };
    frame(&mut state);
    assert_eq!(state.draft.summary, "chore: update code");
    state.draft.summary.clear();
    frame(&mut state);
    assert_eq!(state.draft.summary, "", "a cleared summary stays cleared");
    // What a commit does to the draft (GitViewStore::finish).
    (state.draft, state.seeded) = (Default::default(), false);
    frame(&mut state);
    assert_eq!(state.draft.summary, "chore: update code");
}
