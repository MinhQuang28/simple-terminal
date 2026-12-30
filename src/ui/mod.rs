mod activity_bar;
pub mod add_project_dialog;
pub mod agent_status;
mod agents_list;
mod agents_popup;
pub mod agents_overview;
mod agents_overview_data;
mod agents_overview_row;
mod background_read;
mod branch_menu;
pub mod brief_dialog;
pub mod broadcast_dialog;
pub(crate) mod buttons;
mod chat_files_menu;
mod chevron;
pub mod chrome;
pub(crate) mod claude_icon;
pub mod code_sidebar;
mod code_view;
pub mod compare_dialog;
pub mod compare_sheet;
mod context_menu;
mod context_ring;
pub mod definition_peek;
pub mod design;
pub(crate) mod dialog_kit;
pub mod dialogs;
pub(crate) mod diff_comments;
mod diff_rows;
pub mod diff_view;
mod file_explorer;
mod file_icon;
mod git_view;
mod history_menu;
mod icons;
mod inbox_approvals;
pub mod inbox_panel;
mod inbox_rows;
pub mod layout_thumbnail;
mod library_panel;
mod model_menu;
mod new_tab_menu;
mod open_in_menu;
pub mod palette;
mod palette_items;
mod pane_chrome;
pub mod peek;
pub mod permissions_dialog;
mod program_icon;
pub mod question_card;
pub mod queue_dialog;
mod repo_drag;
mod repo_indicators;
mod search_panel;
pub mod settings;
pub mod sidebar;
mod sidebar_repo_menus;
mod sidebar_rows;
mod sidebar_worktree_rows;
pub(crate) mod spinner;
pub(crate) mod surface;
mod tab_bar;
mod tab_chip;
pub mod terminal_dock;
pub mod terminal_search_panel;
pub mod toast;
pub mod turn_changes_dialog;
mod usage_dial;
mod usage_panel;
pub(crate) mod widgets;
pub mod workspace;
pub mod workspace_overview;
pub mod worktree_dialogs;

use std::path::PathBuf;

use uuid::Uuid;

use crate::model::{PaneKind, SidePanel, SplitDir};
use crate::pane_layout::Nav;

/// User intents emitted by the UI and applied by the app after the frame's layout.
#[derive(Clone, Debug)]
pub enum Action {
    OpenNewProject,
    OpenRenameProject(Uuid),
    OpenRenameRepo(Uuid),
    SetAgentsSort(crate::model::AgentsSort),
    OpenSettings,
    RemoveProject(Uuid),
    ToggleProject(Uuid),
    /// Checks out another local branch of the repo, or a new one at the current commit.
    SwitchBranch {
        repo: Uuid,
        branch: String,
        create: bool,
    },
    /// Swaps the active pane with the one beside it.
    SwapNeighbor(Nav),
    /// Shows a pane live over the current tab without switching to it.
    Peek(Uuid),
    ClosePeek,
    /// Switches to whatever repo and tab hold the pane.
    GoToPane(Uuid),
    TogglePinTab {
        repo: Uuid,
        tab: Uuid,
    },
    ToggleSettleTab {
        repo: Uuid,
        tab: Uuid,
    },
    ToggleRepoTabs(Uuid),
    AddRepos(Uuid),
    RemoveRepo(Uuid),
    RevealRepo(Uuid),
    /// Shows a file or folder in the Finder.
    RevealPath(PathBuf),
    /// Moves a file or folder of the repo to the Trash, closing tabs open on it.
    TrashPath {
        repo: Uuid,
        path: PathBuf,
    },
    SelectRepo(Uuid),
    SelectTab {
        repo: Uuid,
        tab: Uuid,
    },
    NewTab {
        repo: Uuid,
        kind: PaneKind,
    },
    /// Opens a tab on what the user picked from the "+" menu, or set the "+" to open.
    OpenNewTab {
        repo: Uuid,
        what: crate::new_tab::NewTab,
    },
    /// Opens a tab running `Settings::presets[preset]`.
    RunPreset {
        repo: Uuid,
        preset: usize,
    },
    CloseTab {
        repo: Uuid,
        tab: Uuid,
    },
    /// Splits the active pane, starting the new one in the active pane's directory.
    Split {
        dir: SplitDir,
        kind: PaneKind,
    },
    /// Closes the active tab, whatever it holds.
    CloseActiveTab,
    /// Shows the next pane whose agent is waiting on the user.
    FocusNextAttention,
    FocusPane {
        tab: Uuid,
        pane: Uuid,
    },
    CloseActivePane,
    ClosePane {
        tab: Uuid,
        pane: Uuid,
    },
    RestartPane(Uuid),
    OpenFile {
        repo: Uuid,
        path: PathBuf,
    },
    /// Opens a file at a position, in the external editor when one is configured.
    OpenFileAt {
        repo: Uuid,
        path: PathBuf,
        line: Option<u32>,
        col: Option<u32>,
    },
    /// Opens a file in the external editor at a one-based line and column, whatever the setting.
    OpenExternally {
        path: PathBuf,
        line: u32,
        col: u32,
    },
    SaveActiveFile,
    /// Closes a tab even if its file has unsaved changes.
    DiscardAndCloseTab {
        repo: Uuid,
        tab: Uuid,
    },
    /// Opens a Claude tab that resumes a past conversation.
    ResumeSession {
        repo: Uuid,
        session: String,
        title: String,
    },
    /// Folders dropped from Finder onto the sidebar; `None` picks the current or a fallback project.
    AddDroppedRepos {
        project: Option<Uuid>,
        paths: Vec<PathBuf>,
    },
    /// A repo dragged in the sidebar to `index` among `project`'s other repos, which may be its own.
    MoveRepo {
        repo: Uuid,
        project: Uuid,
        index: usize,
    },
    /// Opens a shell tab at a folder dropped from Finder.
    OpenFolderTab(PathBuf),
    ToggleSidePanel,
    /// Closes the selected repo's Git view, back to its tabs.
    ShowTerminals,
    /// Shows the selected repo's Git view.
    ShowGit,
    /// Runs a Git view operation (stage, commit, sync…) in the background.
    Git {
        repo: Uuid,
        op: crate::git_plus::ops::GitOp,
    },
    /// Shows the right-hand panel's Search, its query box focused.
    OpenSearch,
    /// Looks for where `word` is defined in the repo: one place opens, several (or `peek`) list.
    GoToDefinition {
        repo: Uuid,
        word: String,
        peek: bool,
    },
    ClosePeekDefinition,
    /// Runs the file's formatter (rustfmt, prettier, gofmt, ruff…) over the active file.
    FormatActiveFile,
    /// Shows the active file a second time beside itself, or closes that second editor.
    ToggleSplitEditor,
    /// Opens the find bar in the active terminal pane.
    OpenFind,
    /// Clears the active terminal pane's screen and history (⌘K).
    ClearTerminal,
    /// Selects the active terminal pane's whole output (⌘A).
    SelectAllInTerminal,
    /// Opens the queued prompts of this agent pane, or the active pane's.
    OpenQueue(Option<Uuid>),
    /// Opens the dialog that sends one prompt to several panes.
    OpenBroadcast,
    /// Opens the search across every terminal's output.
    SearchTerminals,
    /// Opens saved layout `index` as a new tab in `repo`.
    OpenLayout {
        repo: Uuid,
        index: usize,
    },
    /// Asks for a name to save `tab`'s layout under.
    OpenSaveLayout {
        repo: Uuid,
        tab: Uuid,
    },
    /// The saved layout `repo` starts with when shown with nothing running; `None` for Settings'.
    SetStartupLayout {
        repo: Uuid,
        name: Option<String>,
    },
    /// Starts what a repo shown with nothing running starts: its layout or Settings' tab kind.
    StartRepo(Uuid),
    /// Opens the sheet of every agent with its status, task and health.
    OpenAgentsOverview,
    /// Asks for a task to give two agents, each in a worktree of the repo.
    OpenNewComparison(Uuid),
    /// Shows both results of a comparison side by side.
    OpenComparison(Uuid),
    /// Shows what the last turn of the agent in this pane changed.
    OpenTurnChanges(Uuid),
    /// Edits the task brief of the agent in this pane.
    OpenBrief(Uuid),
    /// Shows the permission rules Claude Code applies in this repo.
    OpenPermissions(Uuid),
    /// Shows or hides the terminal panel under a file tab's editor (⌘J).
    ToggleDock,
    /// The panel's new height, as a share of the card.
    ResizeDock {
        repo: Uuid,
        share: f32,
    },
    /// Shows terminal tab `tab` in `repo`'s panel.
    DockTab {
        repo: Uuid,
        tab: Uuid,
    },
    /// Opens a terminal in `repo`'s panel without leaving the file.
    DockNewTerminal(Uuid),
    /// Scrolls the active terminal pane to the previous (`-1`) or next (`1`) prompt.
    ScrollToPrompt(i32),
    /// Opens the palette listing the selected repo's files.
    OpenQuickOpen,
    /// Opens the go-to-line bar in the active file editor.
    OpenGoToLine,
    SetSidePanel(SidePanel),
    /// Shows or hides gitignored files in the Files panel.
    ToggleIgnoredFiles,
    /// Shows the active pane alone, or restores the split.
    ToggleZoom,
    FocusNeighbor(Nav),
    /// Moves a divider by a fraction of its split's extent.
    ResizeSplit {
        tab: Uuid,
        path: Vec<usize>,
        index: usize,
        delta: f32,
    },
    ReopenClosedTab,
    OpenRenameTab {
        repo: Uuid,
        tab: Uuid,
    },
    MoveTab {
        repo: Uuid,
        tab: Uuid,
        to: usize,
    },
    /// Moves a tab to the end of another repo's tabs and shows it there.
    MoveTabToRepo {
        from: Uuid,
        tab: Uuid,
        to: Uuid,
    },
    /// Selects the tab `offset` places from the active one, wrapping around.
    SelectAdjacentTab(i32),
    OpenNewWorktree(Uuid),
    /// Makes a worktree on a temporary branch and opens Claude there; the branch is named later.
    NewWorktreeAgent(Uuid),
    /// Asks before deleting a linked worktree and dropping it from its project.
    OpenRemoveWorktree(Uuid),
    /// Lists the repo's checkouts to open one.
    OpenWorktreeList(Uuid),
    /// Edits the command new worktrees of the repo run first.
    OpenRepoSetup(Uuid),
    /// Shows the pane a notice came from and marks it read.
    OpenNotice(u64),
    MarkNoticesRead,
    ClearNotices,
    OpenUrl(String),
    /// Opens a folder in another app, by the name `open -a` takes.
    OpenIn {
        app: String,
        path: PathBuf,
    },
    /// Asks Claude for the subscription's usage limits again.
    RefreshUsage,
    /// Switches the active Claude Code pane to this model, by the value `/model` takes.
    SetAgentModel(String),
    /// Sets how hard the active Claude Code pane thinks, by the level `/effort` takes.
    SetAgentEffort(String),
    /// Opens `gh pr create` in the browser for the repo's branch.
    CreatePullRequest(Uuid),
    /// Sends the failing CI logs of the repo's pull request to its Claude pane.
    AutoFixCi(Uuid),
    /// Pastes a library prompt into the active pane.
    InsertPrompt(String),
    /// Edits the prompt at the index, or a new one.
    OpenEditPrompt(Option<usize>),
    DeletePrompt(usize),
    SetSkillEnabled {
        file: PathBuf,
        enabled: bool,
    },
    /// Sends `text` as the answer to what the pane's agent asked at `asked_at`.
    ReplyToAgent {
        pane: Uuid,
        asked_at: u64,
        text: String,
    },
    /// Asks which files to attach to the chat in use.
    PickAttachments,
    /// Attaches the file or folder to the chat in use.
    Attach(PathBuf),
    /// Says yes to the question in the sidebar.
    ReplyYes,
    /// Puts away the question of the pane's agent unanswered.
    DismissQuestion(Uuid),
    /// Answers an agent's permission prompt from the approvals list.
    AnswerApproval {
        pane: Uuid,
        allow: bool,
    },
    /// Shows the file's diff against HEAD in a tab.
    OpenDiff {
        repo: Uuid,
        path: PathBuf,
    },
    /// Pastes text into the repo's Claude pane, opening one if none exists.
    SendToAgent {
        repo: Uuid,
        text: String,
    },
}
