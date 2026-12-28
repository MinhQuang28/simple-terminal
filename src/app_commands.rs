//! What each named app command does (the names in `keymap::DEFAULTS`), shared by the keyboard
//! shortcuts and `repodeck do <command>`. Commands act on the selected repo and its active tab,
//! as a key press would.

use crate::app::RepodeckApp;
use crate::model::{PaneKind, SplitDir};
use crate::new_tab::NewTab;
use crate::pane_layout::Nav;
use crate::ui::Action;
use crate::ui::palette::Palette;

const NAVS: [(&str, Nav); 4] =
    [("left", Nav::Left), ("right", Nav::Right), ("up", Nav::Up), ("down", Nav::Down)];

impl RepodeckApp {
    /// The actions `command` stands for; `None` when it isn't an app command (the editor's own
    /// commands go to the editor instead). Commands that only change the palette or font size
    /// apply here and return no actions.
    pub(crate) fn command_actions(&mut self, command: &str) -> Option<Vec<Action>> {
        let repo = self.state.selected_repo;
        let actions = match command {
            "palette.toggle" => {
                self.palette = if self.palette.is_none() { Some(Palette::default()) } else { None };
                vec![]
            }
            "palette.prompts" => {
                self.palette = Some(Palette::with_query("Prompt: "));
                vec![]
            }
            "palette.files" => {
                if repo.is_some() {
                    self.palette = Some(Palette::files());
                }
                vec![]
            }
            "tab.move_left" => self.active_tab_move(-1).into_iter().collect(),
            "tab.move_right" => self.active_tab_move(1).into_iter().collect(),
            "tab.reopen" => vec![Action::ReopenClosedTab],
            "tab.previous" => vec![Action::SelectAdjacentTab(-1)],
            "tab.next" => vec![Action::SelectAdjacentTab(1)],
            "tab.new_agent_worktree" => repo.map(Action::NewWorktreeAgent).into_iter().collect(),
            "tab.new_agent" => {
                repo.map(|repo| Action::NewTab { repo, kind: PaneKind::Agent }).into_iter().collect()
            }
            "tab.new" => {
                let what = NewTab::chosen(&self.state.settings);
                repo.map(|repo| Action::OpenNewTab { repo, what }).into_iter().collect()
            }
            "tab.close" => vec![Action::CloseActiveTab],
            "pane.zoom" => vec![Action::ToggleZoom],
            "pane.split_down" => vec![Action::Split { dir: SplitDir::Down, kind: PaneKind::Shell }],
            "pane.split_right" => vec![Action::Split { dir: SplitDir::Right, kind: PaneKind::Shell }],
            "pane.close" => vec![self.close_action()],
            "attention.next" => vec![Action::FocusNextAttention],
            "file.save" => vec![Action::SaveActiveFile],
            "panel.toggle" => vec![Action::ToggleSidePanel],
            "search.files" => vec![Action::OpenSearch],
            "panel.library" => vec![Action::SetSidePanel(crate::model::SidePanel::Library)],
            "view.toggle" => vec![if self.git_view() { Action::ShowTerminals } else { Action::ShowGit }],
            "view.dock" => vec![Action::ToggleDock],
            "view.terminals" => vec![Action::ShowTerminals],
            "view.git" => vec![Action::ShowGit],
            "settings.open" => vec![Action::OpenSettings],
            "find.open" => vec![Action::OpenFind],
            "agent.reply_yes" => vec![Action::ReplyYes],
            "agent.attach" => vec![Action::PickAttachments],
            "agent.queue_prompt" => vec![Action::OpenQueue(None)],
            "agent.broadcast" => vec![Action::OpenBroadcast],
            "agent.overview" => vec![Action::OpenAgentsOverview],
            "inbox.open" => {
                crate::ui::inbox_panel::request_open(&self.ctx);
                Vec::new()
            }
            "agent.compare" => repo.map(Action::OpenNewComparison).into_iter().collect(),
            "agent.permissions" => {
                self.state.selected_repo.map(Action::OpenPermissions).into_iter().collect()
            }
            "agent.brief" => {
                let agent = |p: &uuid::Uuid| {
                    self.state.find_pane(*p).is_some_and(|(_, _, p)| p.kind == PaneKind::Agent)
                };
                self.active_pane_id().filter(agent).map(Action::OpenBrief).into_iter().collect()
            }
            "agent.last_turn" => self.active_pane_id().map(Action::OpenTurnChanges).into_iter().collect(),
            "search.terminals" => vec![Action::SearchTerminals],
            "terminal.clear" => vec![Action::ClearTerminal],
            "terminal.select_all" => vec![Action::SelectAllInTerminal],
            "terminal.prompt_up" => vec![Action::ScrollToPrompt(-1)],
            "terminal.prompt_down" => vec![Action::ScrollToPrompt(1)],
            "font.bigger" | "font.smaller" => {
                let delta = if command == "font.bigger" { 1.0 } else { -1.0 };
                let size = &mut self.state.settings.font_size;
                *size = (*size + delta).clamp(8.0, 32.0);
                self.dirty = true;
                vec![]
            }
            other if other.starts_with("tab.select_") => {
                let index: usize = other.strip_prefix("tab.select_")?.parse().ok()?;
                self.nth_tab(index.checked_sub(1)?).into_iter().collect()
            }
            other => {
                let (verb, side) = other.rsplit_once('_')?;
                let nav = NAVS.iter().find(|(name, _)| *name == side)?.1;
                match verb {
                    "pane.swap" => vec![Action::SwapNeighbor(nav)],
                    "pane.focus" => vec![Action::FocusNeighbor(nav)],
                    _ => return None,
                }
            }
        };
        Some(actions)
    }

    /// ⌘W: closes the active file tab, or else the active pane.
    fn close_action(&self) -> Action {
        let repo = self.state.selected_repo;
        let active_file_tab = repo
            .and_then(|id| self.state.repo(id))
            .and_then(|r| r.tabs.iter().find(|t| Some(t.id) == r.active_tab && t.is_document()));
        match (repo, active_file_tab) {
            (Some(repo), Some(tab)) => Action::CloseTab { repo, tab: tab.id },
            _ => Action::CloseActivePane,
        }
    }

    /// Selects the `index`th tab, counted from 0.
    fn nth_tab(&self, index: usize) -> Option<Action> {
        let repo = self.state.repo(self.state.selected_repo?)?;
        let tab = repo.tabs.get(index)?;
        Some(Action::SelectTab { repo: repo.id, tab: tab.id })
    }

    fn active_tab_move(&self, offset: i32) -> Option<Action> {
        let repo = self.state.repo(self.state.selected_repo?)?;
        let tab = repo.active_tab?;
        let tabs = repo.tabs.len() as i32;
        let index = repo.tabs.iter().position(|t| t.id == tab)? as i32;
        let to = (index + offset).clamp(0, tabs - 1) as usize;
        Some(Action::MoveTab { repo: repo.id, tab, to })
    }
}

/// App commands `repodeck do` accepts: every bindable command except the editor's, and the one
/// that answers an agent in the user's name.
pub fn names() -> impl Iterator<Item = &'static str> {
    let names = crate::keymap::DEFAULTS.iter().map(|(name, _)| *name);
    names.filter(|name| !name.starts_with("editor.") && *name != "agent.reply_yes")
}
