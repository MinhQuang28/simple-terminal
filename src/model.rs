use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::agent_commands::AgentCommands;
use crate::font_install;
use crate::library::Prompt;
use crate::pane_layout::PaneLayout;
use crate::theme::Theme;

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default()
}

/// How Claude Code draws its interface in an agent pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRenderer {
    /// Claude takes over the screen and scrolls its own transcript, one line per wheel step.
    Fullscreen,
    /// Claude writes into the pane's scrollback, which Repodeck scrolls by the pixel.
    #[default]
    Classic,
}

impl AgentRenderer {
    /// Environment that makes Claude Code use this renderer.
    pub fn env(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Fullscreen => None,
            Self::Classic => Some(("CLAUDE_CODE_NO_FLICKER", "0")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorShape {
    #[default]
    Block,
    Beam,
    Underline,
}

/// How the sidebar lays a repo out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepoLayout {
    /// One row: the name with its branch small under it.
    #[default]
    Compact,
    /// The name on a row of its own, the branch and its activity on a row below.
    Stacked,
}

/// A command offered in the new-tab menu: a dev server, another agent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchPreset {
    pub name: String,
    pub command: String,
    /// Run as an agent (status, hooks, inbox) rather than in a terminal's shell.
    pub agent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// Terminal and editor font; empty means the bundled monospace font.
    pub font_family: String,
    pub font_size: f32,
    /// Interface font; empty keeps egui's bundled one.
    pub ui_font_family: String,
    /// Interface text size in points; labels drawn at fixed sizes scale with it.
    pub ui_font_size: f32,
    /// Row height as a multiple of the font size.
    pub line_height: f32,
    /// Extra horizontal space between cells, in points.
    pub letter_spacing: f32,
    /// Space between the pane edge and the text grid, in points.
    pub padding: f32,
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub scrollback_lines: u32,
    /// Send Option+key as Escape-prefixed keys (Meta), as Emacs-style editing expects.
    pub option_as_meta: bool,
    pub copy_on_select: bool,
    /// Fade a split tab's other panes, so the one being typed in stands out.
    pub dim_inactive_panes: bool,
    /// Empty means the user's `$SHELL`.
    pub shell: String,
    pub agent_command: String,
    /// Run instead of `agent_command` when an agent pane is restored after restart.
    pub agent_resume_command: String,
    /// The other agents' commands by program, where the user changed them (`agent_commands`).
    pub agent_commands: BTreeMap<String, AgentCommands>,
    /// Agents left out of the new-tab menu, by program.
    pub hidden_agents: Vec<String>,
    pub agent_renderer: AgentRenderer,
    /// Hide `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` from Claude so it signs in with the
    /// user's subscription instead of billing an API key per token. They stay where
    /// `ANTHROPIC_BASE_URL` points Claude at a gateway or another provider (`claude_endpoint`).
    pub agent_hide_api_keys: bool,
    /// Draw an agent pane's content against its bottom edge, so Claude's prompt box stays put
    /// instead of moving down as the conversation above it grows.
    pub agent_prompt_at_bottom: bool,
    /// Post system notifications for panes the user isn't watching.
    pub notifications: bool,
    /// Bring up what agents out of sight ask in the sidebar, with short replies.
    pub quick_replies: bool,
    /// Commands offered in each repo's new-tab menu besides a terminal and a Claude session.
    pub presets: Vec<LaunchPreset>,
    /// Saved tab layouts, offered in each repo's + menu (`layout_preset`).
    pub layouts: Vec<crate::layout_preset::LayoutPreset>,
    /// Play the system alert sound with each notification.
    pub notification_sound: bool,
    /// Command for ⌘-clicked file paths, with `{path}`, `{line}` and `{col}` placeholders; empty
    /// uses VS Code when installed, otherwise the built-in editor (`external_editor`).
    pub external_editor: String,
    /// What a new commit message starts as in the Git view (Git Plus's Settings → Commit).
    pub commit_summary: String,
    pub commit_description: String,
    /// Wrap long lines in the built-in editor instead of scrolling sideways.
    pub editor_word_wrap: bool,
    pub repo_layout: RepoLayout,
    /// Reusable prompts shown in the Library panel.
    pub prompts: Vec<Prompt>,
    /// What the "+" button and the new-tab key open: a terminal or an agent; see `NewTab::chosen`.
    pub new_tab: PaneKind,
    /// Which agent that is, by its program; `None` for the default one.
    pub new_tab_agent: Option<String>,
    /// What starts in a repo shown with nothing running in it, e.g. the first click on it.
    pub repo_opens: PaneKind,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            font_family: String::new(),
            font_size: 13.0,
            ui_font_family: String::new(),
            ui_font_size: font_install::UI_BASE_FONT_SIZE,
            line_height: 1.25,
            letter_spacing: 0.0,
            padding: 8.0,
            cursor_shape: CursorShape::Block,
            cursor_blink: true,
            scrollback_lines: 10_000,
            option_as_meta: false,
            copy_on_select: false,
            dim_inactive_panes: true,
            shell: String::new(),
            agent_command: "claude".into(),
            agent_resume_command: "claude --continue || claude".into(),
            agent_commands: BTreeMap::new(),
            hidden_agents: Vec::new(),
            agent_renderer: AgentRenderer::default(),
            agent_hide_api_keys: true,
            agent_prompt_at_bottom: true,
            notifications: true,
            quick_replies: true,
            presets: Vec::new(),
            layouts: Vec::new(),
            notification_sound: true,
            external_editor: String::new(),
            commit_summary: String::new(),
            commit_description: String::new(),
            editor_word_wrap: false,
            repo_layout: RepoLayout::default(),
            prompts: Vec::new(),
            new_tab: PaneKind::Shell,
            new_tab_agent: None,
            repo_opens: PaneKind::Shell,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SidePanel {
    /// The folder tree. Old state may name the Source Control panel, which is the Git view now.
    #[default]
    #[serde(alias = "Changes")]
    Files,
    /// Search across the repo's files.
    Search,
    /// Skills, prompts and MCP servers.
    Library,
}

/// How the sidebar's Agents strip orders its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentsSort {
    /// Sections by status: waiting on the user, working, idle.
    #[default]
    Priority,
    /// A section per repo.
    ByRepo,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub projects: Vec<Project>,
    pub selected_repo: Option<Uuid>,
    pub settings: Settings,
    /// What the right-hand panel shows.
    pub code_panel: SidePanel,
    /// Shows the right-hand panel (files, search, library); ⌘B toggles it.
    pub show_code_panel: bool,
    /// List gitignored files in the Files panel too, muted.
    pub show_ignored_files: bool,
    pub agents_sort: AgentsSort,
    /// Tabs closed most recently last, with the repo each came from, for "Reopen closed tab".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed_tabs: Vec<(Uuid, Tab)>,
    /// Tasks given to two agents whose results haven't been chosen between yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comparisons: Vec<crate::comparison::Comparison>,
    /// Worktrees the user took out of the sidebar; every other one on disk is shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_worktrees: Vec<PathBuf>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            selected_repo: None,
            settings: Settings::default(),
            code_panel: SidePanel::default(),
            show_code_panel: true,
            show_ignored_files: false,
            agents_sort: AgentsSort::default(),
            closed_tabs: Vec::new(),
            comparisons: Vec::new(),
            hidden_worktrees: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub repos: Vec<Repo>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Repo {
    pub id: Uuid,
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub tabs: Vec<Tab>,
    #[serde(default)]
    pub active_tab: Option<Uuid>,
    /// Hides the repo's worktree rows in the sidebar.
    #[serde(default)]
    pub tabs_collapsed: bool,
    /// Shell command run in the first terminal of each new worktree, e.g. `npm install`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub setup_command: String,
    /// Shows the Git view (status, staging, commit) over the tabs; see `repo_view`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub git_view: bool,
    /// The terminal tab the panel under an editor shows (⌘J).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parked_tab: Option<Uuid>,
    /// Height of the terminal panel under a file tab's editor, as a share of the card, while
    /// it is open (⌘J); it shows the terminals' active tab (`parked_tab`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<f32>,
    /// File tab shown again in a second editor beside the active one (⌘\\).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_tab: Option<Uuid>,
    /// Temporary branch of a worktree made in one step, renamed after Claude's first prompt there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_branch: Option<String>,
    /// Name of the saved layout opened when the repo is shown with nothing running in it, in
    /// place of the "Opening a repository starts" setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup_layout: Option<String>,
    /// The repo this is a linked worktree of; its tabs then show inside that repo in the sidebar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_of: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitDir {
    #[default]
    Right,
    Down,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tab {
    pub id: Uuid,
    pub title: String,
    pub panes: Vec<Pane>,
    #[serde(default)]
    pub split: SplitDir,
    #[serde(default)]
    pub active_pane: Option<Uuid>,
    #[serde(default)]
    pub last_active: u64,
    /// Set for file editor tabs, which have no terminal panes.
    #[serde(default)]
    pub file: Option<PathBuf>,
    /// Split tree of `panes`; absent for tabs saved before nested splits existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<PaneLayout>,
    /// Pane shown alone while the split is zoomed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoomed: Option<Uuid>,
    /// Set for diff viewer tabs, which have no terminal panes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<PathBuf>,
    /// Title chosen by the user, which agents and shells can't overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Kept at the top of the Agents list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Put away: left out of the sidebar while it keeps running, until its agent needs the user
    /// or the tab is opened again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaneKind {
    Shell,
    /// State saved while Repodeck had chat panes names them "Chat"; they come back as Claude Code,
    /// which resumes the same conversation.
    #[serde(alias = "Chat")]
    Agent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pane {
    pub id: Uuid,
    pub kind: PaneKind,
    /// Starting directory when it differs from the repo root, e.g. a subfolder opened from Finder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<PathBuf>,
    /// Claude Code session an agent pane resumes instead of starting a new conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// What the pane runs, from a launch preset: for an agent, the
    /// command used instead of the one in Settings; for a terminal, a command its shell runs at
    /// start, again whenever the pane is restored or restarted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The pane whose agent started this one (through the `repodeck` CLI), which it reports to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Uuid>,
    /// Prompts waiting for the agent: the first is sent each time it finishes (`prompt_queue`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<String>,
    /// What the agent's task is for and how to tell it is done (`task_brief`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<crate::task_brief::Brief>,
    /// What the agent's latest finished turn changed (`turn_changes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_turn: Option<crate::turn_changes::TurnSummary>,
}

impl Project {
    pub fn new(name: String) -> Self {
        Self { id: Uuid::new_v4(), name, collapsed: false, repos: Vec::new() }
    }
}

impl Repo {
    pub fn from_path(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        Self {
            id: Uuid::new_v4(),
            name,
            path,
            tabs: Vec::new(),
            active_tab: None,
            tabs_collapsed: false,
            setup_command: String::new(),
            git_view: false,
            parked_tab: None,
            split_tab: None,
            temp_branch: None,
            dock: None,
            startup_layout: None,
            worktree_of: None,
        }
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_tab?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn last_active(&self) -> u64 {
        self.tabs.iter().map(|t| t.last_active).max().unwrap_or_default()
    }
}

impl Tab {
    pub fn new(kind: PaneKind) -> Self {
        let pane = Pane {
            id: Uuid::new_v4(),
            kind,
            cwd: None,
            session: None,
            command: None,
            parent: None,
            queue: Vec::new(),
            brief: None,
            last_turn: None,
        };
        let title = match kind {
            PaneKind::Shell => "Terminal",
            PaneKind::Agent => "Claude",
        };
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            active_pane: Some(pane.id),
            panes: vec![pane],
            split: SplitDir::Right,
            last_active: now_secs(),
            file: None,
            diff: None,
            layout: None,
            zoomed: None,
            name: None,
            pinned: false,
            settled: false,
        }
    }

    pub fn for_file(path: PathBuf) -> Self {
        let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Self {
            id: Uuid::new_v4(),
            title,
            panes: Vec::new(),
            split: SplitDir::Right,
            active_pane: None,
            last_active: now_secs(),
            file: Some(path),
            diff: None,
            layout: None,
            zoomed: None,
            name: None,
            pinned: false,
            settled: false,
        }
    }

    pub fn for_diff(path: PathBuf) -> Self {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut tab = Self::for_file(path.clone());
        tab.title = format!("Δ {name}");
        tab.file = None;
        tab.diff = Some(path);
        tab
    }

    /// Whether the tab shows a document rather than terminal panes.
    pub fn is_document(&self) -> bool {
        self.file.is_some() || self.diff.is_some()
    }

    pub fn layout(&self) -> PaneLayout {
        self.layout.clone().unwrap_or_else(|| {
            let ids: Vec<_> = self.panes.iter().map(|p| p.id).collect();
            PaneLayout::from_flat(&ids, self.split)
        })
    }

    pub fn kind(&self) -> PaneKind {
        self.panes.first().map(|p| p.kind).unwrap_or(PaneKind::Shell)
    }
}

impl AppState {
    /// Points each linked worktree at its main checkout when that is a repo of the same project,
    /// for worktrees added before Repodeck tracked this or opened from Finder.
    pub fn link_worktrees(&mut self) {
        for project in &mut self.projects {
            let mains: Vec<(Uuid, PathBuf)> = project.repos.iter().map(|r| (r.id, r.path.clone())).collect();
            for repo in project.repos.iter_mut().filter(|r| r.worktree_of.is_none()) {
                let Some(main) = crate::worktree::main_path(&repo.path) else { continue };
                repo.worktree_of = mains.iter().find(|(_, path)| *path == main).map(|(id, _)| *id);
            }
        }
    }

    pub fn repo(&self, id: Uuid) -> Option<&Repo> {
        self.projects.iter().flat_map(|p| &p.repos).find(|r| r.id == id)
    }

    pub fn repo_mut(&mut self, id: Uuid) -> Option<&mut Repo> {
        self.projects.iter_mut().flat_map(|p| &mut p.repos).find(|r| r.id == id)
    }

    pub fn comparison(&self, id: Uuid) -> Option<&crate::comparison::Comparison> {
        self.comparisons.iter().find(|c| c.id == id)
    }

    /// The latest comparison `repo` is a side of or was started from.
    pub fn comparison_of(&self, repo: Uuid) -> Option<&crate::comparison::Comparison> {
        let owner = |side: Uuid| self.repo(side).and_then(|r| r.worktree_of);
        self.comparisons
            .iter()
            .rev()
            .find(|c| c.sides.iter().any(|s| s.repo == repo || owner(s.repo) == Some(repo)))
    }

    /// Drops comparisons with a side whose worktree is gone: there is nothing left to choose.
    pub fn prune_comparisons(&mut self) {
        let live: Vec<Uuid> = self.projects.iter().flat_map(|p| &p.repos).map(|r| r.id).collect();
        self.comparisons.retain(|c| c.sides.iter().all(|s| live.contains(&s.repo)));
    }

    /// The repo, tab and pane `pane` lives in.
    pub fn find_pane(&self, pane: Uuid) -> Option<(&Repo, &Tab, &Pane)> {
        self.projects.iter().flat_map(|p| &p.repos).find_map(|r| {
            r.tabs.iter().find_map(|t| t.panes.iter().find(|p| p.id == pane).map(|p| (r, t, p)))
        })
    }

    pub fn pane_mut(&mut self, pane: Uuid) -> Option<&mut Pane> {
        let panes = self.projects.iter_mut().flat_map(|p| &mut p.repos).flat_map(|r| &mut r.tabs);
        panes.flat_map(|t| &mut t.panes).find(|p| p.id == pane)
    }

    pub fn all_pane_ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.projects.iter().flat_map(|p| &p.repos).flat_map(|r| &r.tabs).flat_map(|t| &t.panes).map(|p| p.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_panes_of_saved_state_come_back_as_claude_code() {
        let kinds: Vec<PaneKind> = serde_json::from_str(r#"["Shell","Agent","Chat"]"#).unwrap();
        assert_eq!(kinds, [PaneKind::Shell, PaneKind::Agent, PaneKind::Agent]);
        let settings: Settings = serde_json::from_str(r#"{"new_tab":"Chat","repo_opens":"Chat"}"#).unwrap();
        assert_eq!((settings.new_tab, settings.repo_opens), (PaneKind::Agent, PaneKind::Agent));
        let state: AppState = serde_json::from_str(r#"{"chat_sessions":["abc"]}"#).unwrap();
        assert!(state.projects.is_empty());
    }
}
