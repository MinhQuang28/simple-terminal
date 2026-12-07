//! The merge dialog's state: the branches to pick from, the choice, and the preview of the chosen
//! branch (commits it brings, files that would conflict), read on a background thread.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::git_plus::branches::{self, BranchList, Strategy};

/// What merging the selected branch would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub branch: String,
    pub incoming: usize,
    /// Files that would conflict; `None` when git is too old to tell.
    pub conflicts: Option<Vec<String>>,
}

pub struct MergeDialog {
    pub branches: BranchList,
    pub filter: String,
    pub selected: Option<String>,
    pub strategy: Strategy,
    preview: Arc<Mutex<Option<Preview>>>,
}

impl MergeDialog {
    /// Opens on `preselect` when given, e.g. from a branch's "Merge into" menu.
    pub fn open(repo: &Path, preselect: Option<String>, ctx: &egui::Context) -> Self {
        let mut dialog = Self {
            branches: branches::list(repo).unwrap_or_default(),
            filter: String::new(),
            selected: None,
            strategy: Strategy::default(),
            preview: Arc::default(),
        };
        if let Some(branch) = preselect {
            dialog.select(repo, branch, ctx);
        }
        dialog
    }

    pub fn current(&self) -> &str {
        self.branches.current.as_deref().unwrap_or("HEAD")
    }

    /// Local branches but the current one, then remote-only ones, matching the filter.
    pub fn candidates(&self) -> Vec<&String> {
        let query = self.filter.trim().to_lowercase();
        let current = self.branches.current.as_ref();
        let local = self.branches.local.iter().filter(|b| Some(*b) != current);
        local
            .chain(self.branches.remote_only())
            .filter(|b| query.is_empty() || b.to_lowercase().contains(&query))
            .collect()
    }

    pub fn is_local(&self, branch: &str) -> bool {
        self.branches.local.iter().any(|b| b == branch)
    }

    pub fn select(&mut self, repo: &Path, branch: String, ctx: &egui::Context) {
        if self.selected.as_ref() == Some(&branch) {
            return;
        }
        self.selected = Some(branch.clone());
        let slot = self.preview.clone();
        let (repo, ctx): (PathBuf, _) = (repo.to_path_buf(), ctx.clone());
        let spawned = std::thread::Builder::new().name("git-merge-preview".into()).spawn(move || {
            let incoming = branches::incoming(&repo, &branch);
            let conflicts = if incoming > 0 { branches::conflicts(&repo, &branch) } else { Some(Vec::new()) };
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(Preview { branch, incoming, conflicts });
            }
            ctx.request_repaint();
        });
        if let Err(err) = spawned {
            log::warn!("merge preview: {err}");
        }
    }

    /// The selected branch's preview, once it is read.
    pub fn preview(&self) -> Option<Preview> {
        let preview = self.preview.lock().ok()?.clone()?;
        (self.selected.as_ref() == Some(&preview.branch)).then_some(preview)
    }
}
