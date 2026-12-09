//! Saved tab layouts: keeping a tab's splits and commands under a name, opening them again as a
//! new tab, and starting a repo with one.

use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::layout_preset::{self, LayoutPreset};
use crate::ui::toast;

impl RepodeckApp {
    /// Opens saved layout `index` as a new tab in `repo` and shows it.
    pub(crate) fn open_layout(&mut self, repo: Uuid, index: usize) {
        let Some(preset) = self.state.settings.layouts.get(index) else { return };
        let tab = layout_preset::build(&preset.root, &preset.name);
        let (tab_id, focus) = (tab.id, tab.active_pane);
        for pane in &tab.panes {
            self.pool.mark_fresh(pane.id);
        }
        let Some(repo_state) = self.state.repo_mut(repo) else { return };
        repo_state.tabs.push(tab);
        repo_state.activate(tab_id);
        self.state.selected_repo = Some(repo);
        self.pending_focus = focus;
        self.after_structure_change();
    }

    /// Keeps `tab`'s splits and what its panes run as layout `name`, replacing one of that name.
    pub(crate) fn save_layout(&mut self, repo: Uuid, tab: Uuid, name: String) {
        let Some(found) = self.state.repo(repo).and_then(|r| r.tabs.iter().find(|t| t.id == tab)) else {
            return;
        };
        let preset = LayoutPreset { root: layout_preset::capture(found), name: name.clone() };
        let panes = preset.root.panes();
        let layouts = &mut self.state.settings.layouts;
        match layouts.iter_mut().find(|l| l.name == name) {
            Some(existing) => *existing = preset,
            None => layouts.push(preset),
        }
        self.dirty = true;
        let noun = if panes == 1 { "pane" } else { "panes" };
        toast::success(&self.ctx, format!("Saved layout “{name}” · {panes} {noun}"));
    }

    /// What a repo shown with nothing running starts: its own saved layout, or the kind of tab
    /// Settings names.
    pub(crate) fn start_repo(&mut self, repo: Uuid) {
        let named = self.state.repo(repo).and_then(|r| r.startup_layout.clone());
        let layout = named.and_then(|name| self.state.settings.layouts.iter().position(|l| l.name == name));
        match layout {
            Some(index) => self.open_layout(repo, index),
            None => {
                self.new_tab(repo, self.state.settings.repo_opens, None);
            }
        }
    }

    pub(crate) fn set_startup_layout(&mut self, repo: Uuid, name: Option<String>) {
        if let Some(repo) = self.state.repo_mut(repo) {
            repo.startup_layout = name;
            self.dirty = true;
        }
    }
}
