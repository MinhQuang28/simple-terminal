//! What the Git view shows for each repo, loaded on background threads: the working tree
//! (reloaded when the watcher's status changes or after the view's own git runs), the selected
//! file's diff, the operation in progress; and what the user is doing there: selection, commit
//! draft, the running operation, the last Undo and the last error.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui;
use uuid::Uuid;

use crate::git_plus::commit::{self, Draft};
use crate::git_plus::conflict::{self, InProgress};
use crate::git_plus::explain::Explained;
use crate::git_plus::ops::{GitOp, Outcome};
use crate::git_plus::working_tree::{self, Area, ChangedFile, WorkingTree};

/// Status generation from the watcher and the view's own revision; either changing means the
/// tree may have changed.
type Key = (u64, u64);
/// A file in one area: the same path can be both staged and unstaged.
pub type FileId = (Area, String);

pub fn file_id(file: &ChangedFile) -> FileId {
    (file.area, file.path.clone())
}

#[derive(Default)]
pub struct DiffSlot {
    pub file: Option<FileId>,
    pub ignore_whitespace: bool,
    key: Key,
    loading: bool,
    pub text: Option<Arc<str>>,
}

#[derive(Default)]
pub struct RepoGit {
    pub tree: Option<Arc<WorkingTree>>,
    pub progress: Option<InProgress>,
    pub authors: Vec<String>,
    tree_key: Option<Key>,
    tree_loading: bool,
    revision: u64,
    pub diff: DiffSlot,
    /// Selected files; the last one clicked is the one whose diff shows.
    pub selected: Vec<FileId>,
    /// Diff line ids picked for line staging.
    pub lines: HashSet<usize>,
    pub draft: Draft,
    /// Whether the draft got the default message since the last commit.
    pub seeded: bool,
    pub filter: String,
    /// Files waiting for the user to confirm discarding them.
    pub confirm_discard: Option<Vec<ChangedFile>>,
    /// The running operation's label; buttons wait while it is set.
    pub busy: Option<String>,
    /// The branch being switched to, shown as the current one until git is done.
    pub switching: Option<String>,
    pub undo: Option<UndoToast>,
    pub tab: GitTab,
    pub history: crate::git_view_history::History,
    pub error: Option<Explained>,
    /// The merge dialog, while open.
    pub merge: Option<crate::git_view_merge::MergeDialog>,
}

/// The view's tabs, as Git Plus's toolbar picks them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GitTab {
    #[default]
    Changes,
    History,
}

/// What the toast offers after a commit or discard: its message and the op that takes it back.
#[derive(Clone)]
pub struct UndoToast {
    pub message: String,
    pub label: String,
    pub op: GitOp,
}

enum Msg {
    Tree {
        repo: Uuid,
        key: Key,
        tree: Option<WorkingTree>,
        progress: Option<InProgress>,
        authors: Vec<String>,
    },
    Diff {
        repo: Uuid,
        file: FileId,
        ignore_whitespace: bool,
        key: Key,
        text: String,
    },
}

pub struct GitViewStore {
    repos: HashMap<Uuid, RepoGit>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
    history: crate::git_view_history::HistoryLoader,
}

impl GitViewStore {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let history = crate::git_view_history::HistoryLoader::new(ctx.clone());
        Self { repos: HashMap::new(), tx, rx, ctx, history }
    }

    pub fn repo(&mut self, id: Uuid) -> &mut RepoGit {
        self.repos.entry(id).or_default()
    }

    /// What git is doing in the repo right now, e.g. "Pulling…".
    pub fn busy(&self, id: Uuid) -> Option<&str> {
        self.repos.get(&id)?.busy.as_deref()
    }

    pub fn switching(&self, id: Uuid) -> Option<&str> {
        self.repos.get(&id)?.switching.as_deref()
    }

    /// Takes in finished loads, then starts the ones `repo` needs at `generation`.
    pub fn update(&mut self, id: Uuid, path: &Path, generation: u64) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Tree { repo, key, tree, progress, authors } => {
                    let state = self.repo(repo);
                    state.tree_loading = false;
                    state.tree_key = Some(key);
                    state.tree = tree.map(Arc::new);
                    state.progress = progress;
                    state.authors = authors;
                    state.prune_selection();
                }
                Msg::Diff { repo, file, ignore_whitespace, key, text } => {
                    let diff = &mut self.repo(repo).diff;
                    diff.loading = false;
                    if diff.file.as_ref() == Some(&file) && diff.ignore_whitespace == ignore_whitespace {
                        (diff.key, diff.text) = (key, Some(text.into()));
                    }
                }
            }
        }
        for loaded in self.history.drain() {
            let repo = loaded.repo();
            loaded.apply(&mut self.repo(repo).history);
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let history = &self.history;
        let state = self.repos.entry(id).or_default();
        if state.tab == GitTab::History {
            history.load(id, path, generation, state.revision, &mut state.history);
        }
        let key = (generation, state.revision);
        if state.tree_key != Some(key) && !state.tree_loading {
            state.tree_loading = true;
            let (path, tx, ctx) = (path.to_path_buf(), tx.clone(), ctx.clone());
            spawn("git-view-tree", move || {
                let tree = working_tree::read(&path).ok();
                let progress = conflict::in_progress(&path);
                let authors = commit::recent_authors(&path);
                let _ = tx.send(Msg::Tree { repo: id, key, tree, progress, authors });
                ctx.request_repaint();
            });
        }
        state.load_diff(id, path, key, tx, ctx);
    }

    /// After a switch: an Undo from the branch left behind would act on the new one.
    pub fn finish_switch(&mut self, id: Uuid, switched: bool) {
        let state = self.repo(id);
        state.switching = None;
        if switched {
            state.revision += 1;
            state.undo = None;
        }
    }

    /// After the view ran git: reload even if the watcher hasn't noticed yet.
    /// Every finished op replaces the Undo: an older one could take back the wrong thing.
    pub fn finish(&mut self, id: Uuid, outcome: Outcome) {
        let state = self.repo(id);
        state.revision += 1;
        state.busy = None;
        state.lines.clear();
        state.error = outcome.error;
        state.undo = outcome.undo.map(|(label, op)| UndoToast {
            message: outcome.message.unwrap_or_default(),
            label,
            op,
        });
        if outcome.committed {
            state.draft = Draft::default();
            state.seeded = false;
        }
    }
}

impl RepoGit {
    /// The file whose diff shows: the last one selected, if it still has changes.
    pub fn focused(&self) -> Option<ChangedFile> {
        let (area, path) = self.selected.last()?;
        let tree = self.tree.as_ref()?;
        [&tree.conflicted, &tree.staged, &tree.unstaged]
            .into_iter()
            .flatten()
            .find(|f| f.area == *area && &f.path == path)
            .cloned()
    }

    fn prune_selection(&mut self) {
        let Some(tree) = self.tree.clone() else { return };
        let all: Vec<FileId> =
            [&tree.conflicted, &tree.staged, &tree.unstaged].into_iter().flatten().map(file_id).collect();
        self.selected.retain(|id| all.contains(id));
    }

    fn load_diff(&mut self, id: Uuid, path: &Path, key: Key, tx: Sender<Msg>, ctx: egui::Context) {
        let focused = self.focused();
        let wanted = focused.as_ref().map(file_id);
        let diff = &mut self.diff;
        if diff.file != wanted {
            *diff =
                DiffSlot { file: wanted, ignore_whitespace: diff.ignore_whitespace, ..DiffSlot::default() };
            self.lines.clear();
        }
        let (Some(file), false) = (focused, self.diff.loading) else { return };
        if self.diff.text.is_some() && self.diff.key == key {
            return;
        }
        self.diff.loading = true;
        let ignore_whitespace = self.diff.ignore_whitespace;
        let path: PathBuf = path.to_path_buf();
        spawn("git-view-diff", move || {
            let text = working_tree::view_diff(&path, &file, ignore_whitespace);
            let _ = tx.send(Msg::Diff { repo: id, file: file_id(&file), ignore_whitespace, key, text });
            ctx.request_repaint();
        });
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(err) = thread::Builder::new().name(name.into()).spawn(work) {
        log::error!("Failed to start {name}: {err}");
    }
}
