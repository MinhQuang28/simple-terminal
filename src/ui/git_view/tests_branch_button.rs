//! Clicks through the branch button's list headlessly, over a real repository: a branch's
//! right-click menu opens over the list, and what is picked in it happens and closes both.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use eframe::egui::epaint::Shape;
use eframe::egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

use super::branch_button;
use crate::git_view_merge::MergeDialog;
use crate::model::Repo;
use crate::ui::Action;

struct Bar {
    ctx: Context,
    dir: PathBuf,
    repo: Repo,
    merge: Option<MergeDialog>,
    actions: Vec<Action>,
}

impl Bar {
    /// On `main`, with a `develop` beside it.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("repodeck-branches-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            assert!(Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap().status.success())
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.email", "t@x"]);
        git(&["config", "user.name", "T"]);
        git(&["config", "commit.gpgsign", "false"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        git(&["branch", "develop"]);
        let repo =
            serde_json::from_value(serde_json::json!({ "id": uuid::Uuid::nil(), "name": "r", "path": dir }))
                .unwrap();
        let mut bar = Self { ctx: Context::default(), dir, repo, merge: None, actions: Vec::new() };
        bar.frame(vec![]);
        bar
    }

    /// One frame with `events`: every text drawn, with its middle.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            branch_button::show(ui, &self.repo, "main", &mut self.merge, &mut self.actions);
        });
        output.textures_delta.clear();
        let texts = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((text.galley.text().to_string(), text.visual_bounding_rect().center())),
            _ => None,
        });
        texts.collect()
    }

    /// What is on screen once it has settled: git lists the branches in the background, and a
    /// popup measures itself in its first frame.
    fn texts(&mut self) -> Vec<(String, Pos2)> {
        for _ in 0..500 {
            let texts = self.frame(vec![]);
            let has = |label| texts.iter().any(|(text, _)| text == label);
            if !has(FILTER) || has(LIST) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.frame(vec![])
    }

    fn sees(&mut self, label: &str) -> bool {
        self.texts().iter().any(|(text, _)| text == label)
    }

    fn click(&mut self, button: PointerButton, label: &str) {
        let texts = self.texts();
        let found = texts.iter().find(|(text, _)| text == label);
        let pos = found.unwrap_or_else(|| panic!("no {label}: {texts:?}")).1;
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let modifiers = Default::default();
            self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers }]);
        }
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const FILTER: &str = "Filter or create branch";
const LIST: &str = "LOCAL BRANCHES";
const MERGE: &str = "Merge develop into main…";

#[test]
fn a_branchs_menu_opens_over_the_list_and_merges() {
    let mut bar = Bar::new();
    bar.click(PointerButton::Primary, "main");
    assert!(bar.sees(LIST) && !bar.sees(MERGE));
    bar.click(PointerButton::Secondary, "develop");
    assert!(bar.sees(LIST) && bar.sees(MERGE), "{:?}", bar.texts());
    bar.click(PointerButton::Primary, MERGE);
    assert!(bar.merge.is_some());
    assert!(!bar.sees(LIST) && !bar.sees(MERGE));
    assert!(bar.actions.is_empty());
}

#[test]
fn a_click_beside_the_menu_closes_it_and_switches_nothing() {
    let mut bar = Bar::new();
    bar.click(PointerButton::Primary, "main");
    bar.click(PointerButton::Secondary, "current");
    assert!(bar.sees("Copy Name") && !bar.sees(MERGE), "{:?}", bar.texts());
    bar.click(PointerButton::Primary, LIST);
    assert!(bar.sees(LIST) && !bar.sees("Copy Name"));
    bar.click(PointerButton::Secondary, "develop");
    // The row's own name, above its menu.
    bar.click(PointerButton::Primary, "develop");
    assert!(bar.sees(LIST) && !bar.sees(MERGE));
    assert!(bar.actions.is_empty(), "the click only closed the menu");
    bar.click(PointerButton::Primary, "develop");
    let [Action::SwitchBranch { branch, create: false, .. }] = &bar.actions[..] else {
        panic!("one switch, not {}", bar.actions.len())
    };
    assert_eq!(branch, "develop");
    assert!(!bar.sees(LIST));
}

#[test]
fn the_list_stays_closed_once_it_was_away() {
    let mut bar = Bar::new();
    bar.click(PointerButton::Primary, "main");
    assert!(bar.sees(LIST));
    // The Git view closed over it, and opened again.
    for _ in 0..2 {
        bar.ctx.run_ui(RawInput::default(), |_| {}).textures_delta.clear();
    }
    assert!(!bar.sees(LIST));
    bar.click(PointerButton::Primary, "main");
    assert!(bar.sees(LIST));
}
