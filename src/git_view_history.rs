//! The Git view's History tab state, loaded on background threads: pages of commits (with their
//! graph lanes) for the current search and branch scope, and the selected commit's message,
//! files and the selected file's diff.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use uuid::Uuid;

use crate::git_plus::commit_actions;
use crate::git_plus::graph::{Graph, GraphRow};
use crate::git_plus::history::{self, Commit, Query};
use crate::git_plus::working_tree::ChangedFile;

pub const PAGE: usize = 200;

/// What the list was loaded for: status generation, the view's revision, search, all branches.
type Key = (u64, u64, String, bool);

#[derive(Default)]
pub struct History {
    pub commits: Vec<Commit>,
    pub graph: Vec<GraphRow>,
    layout: Graph,
    pub has_more: bool,
    pub loading: bool,
    key: Option<Key>,
    pub query: String,
    pub all: bool,
    pub show_graph: bool,
    pub head: Option<String>,
    /// Local branches other than the current one, for cherry-pick.
    pub branches: Vec<String>,
    /// Set by the list when it scrolls near its end.
    pub want_more: bool,
    pub selected: Option<String>,
    pub detail: Detail,
    /// A commit-menu action waiting for a name or a confirmation.
    pub prompt: Option<Prompt>,
}

#[derive(Clone, Debug)]
pub enum Prompt {
    Branch { at: String, name: String },
    Tag { at: String, name: String },
    HardReset { hash: String },
}

#[derive(Default)]
pub struct Detail {
    pub hash: Option<String>,
    pub body: String,
    pub files: Option<Vec<ChangedFile>>,
    pub file: Option<String>,
    pub ignore_whitespace: bool,
    diff_for: Option<(String, String, bool)>,
    pub diff: Option<Arc<str>>,
}

impl History {
    pub fn selected_commit(&self) -> Option<&Commit> {
        let hash = self.selected.as_ref()?;
        self.commits.iter().find(|c| &c.hash == hash)
    }

    pub fn selected_file(&self) -> Option<&ChangedFile> {
        let path = self.detail.file.as_ref()?;
        self.detail.files.as_ref()?.iter().find(|f| &f.path == path)
    }
}

enum Msg {
    Page {
        repo: Uuid,
        key: Key,
        skip: usize,
        commits: Vec<Commit>,
        head: Option<String>,
        branches: Vec<String>,
    },
    Detail {
        repo: Uuid,
        hash: String,
        body: String,
        files: Vec<ChangedFile>,
    },
    Diff {
        repo: Uuid,
        hash: String,
        path: String,
        ignore_whitespace: bool,
        text: String,
    },
}

pub struct HistoryLoader {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

impl HistoryLoader {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, ctx }
    }

    /// Loads that finished since the last frame, each for its repo's history.
    pub fn drain(&self) -> Vec<Loaded> {
        self.rx.try_iter().map(Loaded).collect()
    }

    /// Starts what `h` needs: the first page for a new key, the next page, the detail, the diff.
    pub fn load(&self, id: Uuid, path: &Path, generation: u64, revision: u64, h: &mut History) {
        let key: Key = (generation, revision, h.query.clone(), h.all);
        if !h.loading && (h.key.as_ref() != Some(&key) || (h.want_more && h.has_more)) {
            let skip = if h.key.as_ref() == Some(&key) { h.commits.len() } else { 0 };
            h.loading = true;
            h.want_more = false;
            let (path, tx, ctx) = (path.to_path_buf(), self.tx.clone(), self.ctx.clone());
            spawn("git-view-log", move || {
                let query = Query::parse(&key.2);
                let commits = history::log(&path, key.3, skip, PAGE, &query).unwrap_or_default();
                let (head, branches) = (history::head(&path), commit_actions::other_branches(&path));
                let _ = tx.send(Msg::Page { repo: id, key, skip, commits, head, branches });
                ctx.request_repaint();
            });
        }
        let Some(commit) = h.selected_commit().cloned() else { return };
        if h.detail.hash.as_ref() != Some(&commit.hash) {
            h.detail = Detail {
                hash: Some(commit.hash.clone()),
                ignore_whitespace: h.detail.ignore_whitespace,
                ..Detail::default()
            };
            let (path, tx, ctx) = (path.to_path_buf(), self.tx.clone(), self.ctx.clone());
            spawn("git-view-commit", move || {
                let body = history::message(&path, &commit.hash);
                let files = history::files(&path, &commit).unwrap_or_default();
                let _ = tx.send(Msg::Detail { repo: id, hash: commit.hash, body, files });
                ctx.request_repaint();
            });
            return;
        }
        let Some(file) = h.selected_file().cloned() else { return };
        let wanted = (commit.hash.clone(), file.path.clone(), h.detail.ignore_whitespace);
        if h.detail.diff_for.as_ref() != Some(&wanted) {
            h.detail.diff_for = Some(wanted.clone());
            h.detail.diff = None;
            let (path, tx, ctx) = (path.to_path_buf(), self.tx.clone(), self.ctx.clone());
            spawn("git-view-commit-diff", move || {
                let text = history::diff(&path, &commit, &file, wanted.2)
                    .unwrap_or_else(|e| format!("Couldn't read the diff: {e}"));
                let _ = tx.send(Msg::Diff {
                    repo: id,
                    hash: wanted.0,
                    path: wanted.1,
                    ignore_whitespace: wanted.2,
                    text,
                });
                ctx.request_repaint();
            });
        }
    }
}

/// A finished load, to apply to its repo's [`History`].
pub struct Loaded(Msg);

impl Loaded {
    pub fn repo(&self) -> Uuid {
        match &self.0 {
            Msg::Page { repo, .. } | Msg::Detail { repo, .. } | Msg::Diff { repo, .. } => *repo,
        }
    }

    pub fn apply(self, h: &mut History) {
        apply(h, self.0);
    }
}

fn apply(h: &mut History, msg: Msg) {
    match msg {
        Msg::Page { key, skip, commits, head, branches, .. } => {
            h.loading = false;
            if skip == 0 {
                h.layout = Graph::default();
                h.commits.clear();
                h.graph.clear();
            } else if h.key.as_ref() != Some(&key) {
                return;
            }
            h.has_more = commits.len() == PAGE;
            h.graph.extend(h.layout.append(&commits));
            h.commits.extend(commits);
            (h.key, h.head, h.branches) = (Some(key), head, branches);
            if h.selected.as_ref().is_some_and(|s| !h.commits.iter().any(|c| &c.hash == s))
                || h.selected.is_none()
            {
                h.selected = h.commits.first().map(|c| c.hash.clone());
            }
        }
        Msg::Detail { hash, body, files, .. } if h.detail.hash.as_ref() == Some(&hash) => {
            h.detail.file = files.first().map(|f| f.path.clone());
            (h.detail.body, h.detail.files) = (body, Some(files));
        }
        Msg::Diff { hash, path, ignore_whitespace, text, .. } => {
            if h.detail.diff_for.as_ref() == Some(&(hash, path, ignore_whitespace)) {
                h.detail.diff = Some(text.into());
            }
        }
        Msg::Detail { .. } => {}
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(err) = std::thread::Builder::new().name(name.into()).spawn(work) {
        log::error!("Failed to start {name}: {err}");
    }
}
