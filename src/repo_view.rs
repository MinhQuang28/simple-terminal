//! A repo's tabs: terminals, agents, files and diffs side by side in one strip. The Git view has
//! no tabs: it covers the tabs, which come back when it closes or a tab is picked.
//! Invariant: `active_tab`, when set, is one of the repo's tabs; `parked_tab` a terminal tab, the
//! one the panel under an editor shows.

use uuid::Uuid;

use crate::model::{Repo, Tab};

impl Repo {
    /// Closes the Git view, keeping a tab active when there is one.
    pub fn show_terminals(&mut self) {
        self.git_view = false;
        // The remembered tab may have closed or moved to another repo meanwhile.
        if !self.active_tab.is_some_and(|id| self.tabs.iter().any(|t| t.id == id)) {
            self.active_tab = self.tabs.last().map(|t| t.id);
        }
    }

    /// Shows `tab`, closing the Git view.
    pub fn activate(&mut self, tab: Uuid) {
        if self.tabs.iter().any(|t| t.id == tab) {
            self.git_view = false;
            self.active_tab = Some(tab);
        }
    }

    /// Whether a file or diff tab shows, so the editor's keys and the panel under it apply.
    pub fn showing_document(&self) -> bool {
        !self.git_view && self.active().is_some_and(Tab::is_document)
    }

    /// The panes its active tab draws, a zoomed one alone; none under the Git view.
    pub fn panes_on_screen(&self) -> Vec<Uuid> {
        let Some(tab) = self.active().filter(|_| !self.git_view) else { return Vec::new() };
        let zoomed = tab.zoomed.filter(|z| tab.panes.iter().any(|p| p.id == *z));
        zoomed.map_or_else(|| tab.panes.iter().map(|p| p.id).collect(), |zoomed| vec![zoomed])
    }

    pub fn active(&self) -> Option<&Tab> {
        self.active_tab.and_then(|id| self.tabs.iter().find(|t| t.id == id))
    }

    /// Removes the tab, activating its neighbour; returns it so it can be reopened.
    pub fn remove_tab(&mut self, tab: Uuid) -> Option<Tab> {
        let index = self.tabs.iter().position(|t| t.id == tab)?;
        let next = self.tabs.get(index + 1).or_else(|| self.tabs.get(index.checked_sub(1)?)).map(|t| t.id);
        if self.active_tab == Some(tab) {
            self.active_tab = next;
        }
        if self.parked_tab == Some(tab) {
            self.parked_tab = None;
        }
        if self.split_tab == Some(tab) {
            self.split_tab = None;
        }
        Some(self.tabs.remove(index))
    }

    /// The tab `offset` places from the active one, wrapping around.
    pub fn adjacent_tab(&self, offset: i32) -> Option<Uuid> {
        let index = self.tabs.iter().position(|t| Some(t.id) == self.active_tab)?;
        Some(self.tabs[(index as i32 + offset).rem_euclid(self.tabs.len() as i32) as usize].id)
    }

    /// Moves `tab` to position `to` in the strip.
    pub fn move_in_view(&mut self, tab: Uuid, to: usize) {
        let Some(from) = self.tabs.iter().position(|t| t.id == tab) else { return };
        let moved = self.tabs.remove(from);
        self.tabs.insert(to.min(self.tabs.len()), moved);
    }

    /// Forgets remembered tabs that no longer exist, or that the panel can't show.
    pub fn normalize_view(&mut self) {
        if !self.active_tab.is_some_and(|id| self.tabs.iter().any(|t| t.id == id)) {
            self.active_tab = None;
        }
        let terminal = |id: Uuid| self.tabs.iter().any(|t| t.id == id && !t.is_document());
        if !self.parked_tab.is_some_and(terminal) {
            self.parked_tab = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::PaneKind;

    fn repo() -> (Repo, [Uuid; 4]) {
        let mut repo = Repo::from_path(PathBuf::from("/tmp/r"));
        let tabs = [
            Tab::new(PaneKind::Shell),
            Tab::for_file(PathBuf::from("/tmp/r/a.rs")),
            Tab::new(PaneKind::Agent),
            Tab::for_file(PathBuf::from("/tmp/r/b.rs")),
        ];
        let ids = [tabs[0].id, tabs[1].id, tabs[2].id, tabs[3].id];
        repo.tabs = tabs.into();
        repo.active_tab = Some(ids[0]);
        (repo, ids)
    }

    #[test]
    fn files_and_terminals_share_one_strip() {
        let (mut repo, [shell, a, _, b]) = repo();
        assert!(!repo.showing_document());
        repo.activate(a);
        assert!(repo.showing_document());
        assert_eq!(repo.adjacent_tab(-1), Some(shell));
        repo.activate(b);
        assert_eq!(repo.adjacent_tab(1), Some(shell), "wraps around");
    }

    #[test]
    fn git_view_covers_the_tabs_until_a_tab_shows() {
        let (mut repo, [shell, _, _, b]) = repo();
        repo.git_view = true;
        assert!(!repo.showing_document());
        repo.show_terminals();
        assert!(!repo.git_view);
        assert_eq!(repo.active_tab, Some(shell));
        repo.git_view = true;
        repo.activate(b);
        assert!(!repo.git_view && repo.showing_document());
    }

    #[test]
    fn only_panes_that_are_drawn_count_as_on_screen() {
        let (mut repo, [shell, a, _, _]) = repo();
        let first = repo.tabs[0].panes[0].id;
        let second = crate::model::Pane { id: Uuid::new_v4(), ..repo.tabs[0].panes[0].clone() };
        repo.tabs[0].panes.push(second.clone());
        assert_eq!(repo.panes_on_screen(), [first, second.id]);
        repo.tabs[0].zoomed = Some(second.id);
        assert_eq!(repo.panes_on_screen(), [second.id]);
        repo.git_view = true;
        assert!(repo.panes_on_screen().is_empty(), "the Git view covers them");
        repo.activate(a);
        assert!(repo.panes_on_screen().is_empty(), "a file tab has none");
        repo.activate(shell);
        assert_eq!(repo.panes_on_screen(), [second.id]);
    }

    #[test]
    fn closing_a_tab_activates_its_neighbour() {
        let (mut repo, [shell, a, agent, b]) = repo();
        repo.activate(a);
        repo.parked_tab = Some(shell);
        repo.remove_tab(a);
        assert_eq!(repo.active_tab, Some(agent));
        repo.remove_tab(shell);
        assert_eq!(repo.parked_tab, None);
        repo.activate(b);
        repo.remove_tab(b);
        assert_eq!(repo.active_tab, Some(agent));
    }

    #[test]
    fn moves_within_the_strip() {
        let (mut repo, [shell, a, agent, b]) = repo();
        repo.move_in_view(agent, 0);
        assert_eq!(repo.tabs.iter().map(|t| t.id).collect::<Vec<_>>(), [agent, shell, a, b]);
        repo.move_in_view(a, 3);
        assert_eq!(repo.tabs.iter().map(|t| t.id).collect::<Vec<_>>(), [agent, shell, b, a]);
    }

    #[test]
    fn normalizes_remembered_tabs() {
        let (mut repo, [_, a, ..]) = repo();
        repo.active_tab = Some(Uuid::new_v4());
        repo.parked_tab = Some(a);
        repo.normalize_view();
        assert_eq!((repo.active_tab, repo.parked_tab), (None, None));
    }
}
