//! The terminal panel under the Code view's editor: opening and sizing it, choosing its tab, and
//! where keys meant for a terminal go while it has focus.

use eframe::egui;
use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::model::PaneKind;
use crate::ui::terminal_dock::{DEFAULT_SHARE, SHARE_RANGE};
use crate::ui::workspace::pane_widget_id;

impl RepodeckApp {
    /// ⌘J: in the Code view shows or hides the panel; from the terminals, goes to the Code view
    /// with the panel open on the tab that was showing.
    pub(crate) fn toggle_dock(&mut self) {
        let Some(repo) = self.selected_repo_mut() else { return };
        let open = !repo.code_view || repo.git_view || repo.dock.is_none();
        repo.show_code(true);
        repo.dock = open.then_some(repo.dock.unwrap_or(DEFAULT_SHARE));
        if open && repo.parked_tab.is_none() {
            repo.parked_tab = repo.tabs.iter().rev().find(|t| !t.is_document()).map(|t| t.id);
        }
        let shown = repo.parked_tab.and_then(|id| repo.tabs.iter().find(|t| t.id == id));
        let pane = shown.and_then(|t| t.active_pane.or_else(|| t.panes.first().map(|p| p.id)));
        self.dirty = true;
        match pane.filter(|_| open) {
            Some(pane) => self.pending_focus = Some(pane),
            None => self.focus_active_pane(),
        }
    }

    pub(crate) fn resize_dock(&mut self, repo: Uuid, share: f32) {
        if let Some(repo) = self.state.repo_mut(repo).filter(|r| r.dock.is_some()) {
            repo.dock = Some(share.clamp(*SHARE_RANGE.start(), *SHARE_RANGE.end()));
            self.dirty = true;
        }
    }

    pub(crate) fn dock_tab(&mut self, repo: Uuid, tab: Uuid) {
        let Some(repo) = self.state.repo_mut(repo) else { return };
        let Some(found) = repo.tabs.iter().find(|t| t.id == tab && !t.is_document()) else { return };
        self.pending_focus = found.active_pane.or_else(|| found.panes.first().map(|p| p.id));
        repo.parked_tab = Some(tab);
        self.dirty = true;
    }

    pub(crate) fn dock_new_terminal(&mut self, repo: Uuid) {
        let Some(pane) = self.add_tab(repo, PaneKind::Shell, None) else { return };
        let tab = self.state.repo(repo).and_then(|r| r.tabs.last()).map(|t| t.id);
        if let Some(tab) = tab {
            self.dock_tab(repo, tab);
        }
        self.pending_focus = Some(pane);
    }

    /// The panes of the selected repo's open panel; none when it is closed or the Code view hides.
    pub(crate) fn dock_panes(&self) -> Vec<Uuid> {
        let Some(repo) = self.state.selected_repo.and_then(|id| self.state.repo(id)) else {
            return Vec::new();
        };
        if !repo.code_view || repo.dock.is_none() {
            return Vec::new();
        }
        let tab = repo.parked_tab.and_then(|id| repo.tabs.iter().find(|t| t.id == id));
        tab.map(|t| t.panes.iter().map(|p| p.id).collect()).unwrap_or_default()
    }

    /// The panel's pane that has keyboard focus, if one does.
    pub(crate) fn dock_focus(&self, ctx: &egui::Context) -> Option<Uuid> {
        self.dock_panes().into_iter().find(|pane| ctx.memory(|m| m.has_focus(pane_widget_id(*pane))))
    }

    /// The terminal pane keys like ⌘K act on: the active pane in the terminals, or the panel's
    /// focused pane in the Code view.
    pub(crate) fn terminal_pane(&self, ctx: &egui::Context) -> Option<Uuid> {
        let repo = self.state.selected_repo.and_then(|id| self.state.repo(id))?;
        if repo.code_view {
            return self.dock_focus(ctx);
        }
        let tab =
            repo.active_tab.and_then(|id| repo.tabs.iter().find(|t| t.id == id)).filter(|t| !t.is_document());
        tab.and_then(|t| t.active_pane.or_else(|| t.panes.first().map(|p| p.id)))
    }
}
