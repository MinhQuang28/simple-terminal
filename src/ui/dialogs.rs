use eframe::egui::{self, Ui};
use uuid::Uuid;

use super::Action;
use super::add_project_dialog::{AddProject, ProjectSource};
use super::broadcast_dialog::BroadcastDialog;
use super::dialog_kit::{self as kit, Tone};
use super::queue_dialog::QueueDialog;
use super::worktree_dialogs::{OpenWorktree, RemoveWorktree};

pub enum Dialog {
    AddProject(AddProject),
    RenameProject {
        id: Uuid,
        name: String,
    },
    RenameRepo {
        id: Uuid,
        name: String,
    },
    UnsavedChanges {
        repo: Uuid,
        tab: Uuid,
        file_name: String,
    },
    RenameTab {
        repo: Uuid,
        tab: Uuid,
        name: String,
    },
    NewWorktree {
        repo: Uuid,
        branch: String,
    },
    RemoveWorktree(RemoveWorktree),
    OpenWorktree(OpenWorktree),
    RepoSetup {
        repo: Uuid,
        command: String,
    },
    /// Asks before `action`, which runs unchecked once confirmed.
    Confirm {
        title: String,
        body: String,
        ok: &'static str,
        action: Action,
    },
    /// Quitting with unsaved files.
    QuitUnsaved {
        count: usize,
    },
    EditPrompt {
        index: Option<usize>,
        name: String,
        text: String,
    },
    /// Names a tab's layout to keep it in Settings.
    SaveLayout {
        repo: Uuid,
        tab: Uuid,
        name: String,
    },
    /// An agent's queued prompts; drawn by `app_prompts`, which has the pane.
    Queue(QueueDialog),
    /// One prompt to several panes; drawn by `app_prompts`.
    Broadcast(BroadcastDialog),
    /// Search across every terminal's output; drawn by `app_prompts`.
    TerminalSearch(super::terminal_search_panel::TerminalSearch),
    /// Every agent on one sheet; drawn by `app_prompts`, which has the sessions.
    AgentsOverview,
    /// What the last turn of the agent in this pane changed.
    TurnChanges(Uuid),
    /// Agent permission rules for a repo; drawn by `app_prompts`.
    Permissions(super::permissions_dialog::PermissionsDialog),
    /// An agent's task brief; drawn by `app_agent_sheets`.
    Brief(super::brief_dialog::BriefDialog),
    /// One task for two agents; drawn by `app_agent_sheets`, as is its result.
    NewComparison(super::compare_dialog::CompareDialog),
    Comparison(Box<super::compare_sheet::CompareSheet>),
}

pub enum DialogResult {
    AddProject {
        name: String,
        source: ProjectSource,
    },
    RenameProject(Uuid, String),
    RenameRepo(Uuid, String),
    SaveAndClose {
        repo: Uuid,
        tab: Uuid,
    },
    DiscardAndClose {
        repo: Uuid,
        tab: Uuid,
    },
    RenameTab {
        repo: Uuid,
        tab: Uuid,
        name: String,
    },
    CreateWorktree {
        repo: Uuid,
        branch: String,
    },
    RemoveWorktree {
        repo: Uuid,
        delete_branch: bool,
        force: bool,
    },
    /// Shows the checkout at `path`, adding it beside `repo` if it isn't in the sidebar yet.
    OpenWorktree {
        repo: Uuid,
        path: std::path::PathBuf,
    },
    SetRepoSetup {
        repo: Uuid,
        command: String,
    },
    SaveLayout {
        repo: Uuid,
        tab: Uuid,
        name: String,
    },
    Run(Action),
    SaveAllAndQuit,
    QuitWithoutSaving,
    SavePrompt {
        index: Option<usize>,
        name: String,
        text: String,
    },
}

/// Shows the open dialog. Returns `(close, result)`.
pub fn show(ctx: &egui::Context, dialog: &mut Dialog) -> (bool, Option<DialogResult>) {
    let mut close = false;
    let mut result = None;
    let modal = kit::modal(ctx, |ui| match dialog {
        Dialog::Confirm { title, body, ok, action } => {
            kit::title(ui, title);
            kit::description(ui, body);
            let footer = kit::footer(ui, &[(ok, Tone::Destructive)], true);
            result = footer.action.map(|_| DialogResult::Run(action.clone()));
            close = result.is_some() || footer.cancel;
        }
        Dialog::QuitUnsaved { count } => {
            kit::title(ui, "Unsaved changes");
            let files = if *count == 1 { "1 file has".to_string() } else { format!("{count} files have") };
            kit::description(ui, &format!("{files} unsaved changes. Save before quitting?"));
            let footer = kit::footer(
                ui,
                &[("Save all and quit", Tone::Primary), ("Quit without saving", Tone::Secondary)],
                true,
            );
            result = match footer.action {
                Some(0) => Some(DialogResult::SaveAllAndQuit),
                Some(_) => Some(DialogResult::QuitWithoutSaving),
                None => None,
            };
            close = result.is_some() || footer.cancel;
        }
        Dialog::UnsavedChanges { repo, tab, file_name } => {
            kit::title(ui, "Unsaved changes");
            kit::description(ui, &format!("Save changes to {file_name} before closing?"));
            let footer = kit::footer(ui, &[("Save", Tone::Primary), ("Don't save", Tone::Secondary)], true);
            result = match footer.action {
                Some(0) => Some(DialogResult::SaveAndClose { repo: *repo, tab: *tab }),
                Some(_) => Some(DialogResult::DiscardAndClose { repo: *repo, tab: *tab }),
                None => None,
            };
            close = result.is_some() || footer.cancel;
        }
        Dialog::EditPrompt { index, name, text } => {
            kit::title(ui, if index.is_some() { "Edit prompt" } else { "New prompt" });
            let name_edit = kit::field(ui, name, "Name", false);
            if index.is_none() && name.is_empty() {
                kit::focus_initially(ui, &name_edit);
            }
            kit::text_area(ui, text, "Prompt text; pasted into the pane as is.", 6);
            let footer = kit::footer(ui, &[("Save", Tone::Primary)], false);
            let valid = !name.trim().is_empty() && !text.trim().is_empty();
            result = (footer.action.is_some() && valid).then(|| DialogResult::SavePrompt {
                index: *index,
                name: name.trim().to_string(),
                text: text.trim_end().to_string(),
            });
            close = result.is_some() || footer.cancel;
        }
        Dialog::AddProject(dialog) => (close, result) = dialog.show(ui),
        Dialog::RenameProject { id, name } => {
            let (submitted, cancel) = name_form(ui, "Rename project", None, "", "Rename", name);
            result = submitted.map(|n| DialogResult::RenameProject(*id, n));
            close = result.is_some() || cancel;
        }
        Dialog::RenameRepo { id, name } => {
            let (submitted, cancel) = name_form(ui, "Rename repository", None, "", "Rename", name);
            result = submitted.map(|n| DialogResult::RenameRepo(*id, n));
            close = result.is_some() || cancel;
        }
        Dialog::SaveLayout { repo, tab, name } => {
            let about =
                Some("Keeps this tab's splits and what each pane runs. Open it from any repo's + menu.");
            let (submitted, cancel) =
                name_form(ui, "Save layout", about, "e.g. Dev server + Claude", "Save", name);
            result = submitted.map(|name| DialogResult::SaveLayout { repo: *repo, tab: *tab, name });
            close = result.is_some() || cancel;
        }
        Dialog::RenameTab { repo, tab, name } => {
            let (submitted, cancel) = name_form(ui, "Rename tab", None, "", "Rename", name);
            result = submitted.map(|name| DialogResult::RenameTab { repo: *repo, tab: *tab, name });
            close = result.is_some() || cancel;
        }
        Dialog::NewWorktree { repo, branch } => {
            let about = Some("Creates a branch, checks it out in a sibling folder and opens Claude there.");
            let (submitted, cancel) =
                name_form(ui, "New worktree", about, "e.g. feature/login", "Create", branch);
            result = submitted.map(|branch| DialogResult::CreateWorktree { repo: *repo, branch });
            close = result.is_some() || cancel;
        }
        Dialog::RemoveWorktree(dialog) => (close, result) = dialog.show(ui),
        Dialog::OpenWorktree(dialog) => (close, result) = dialog.show(ui),
        Dialog::RepoSetup { repo, command } => {
            kit::title(ui, "Worktree setup");
            kit::description(ui, "Runs in the first terminal of each new worktree, before the shell prompt.");
            let field = kit::field(ui, command, "e.g. npm install", true);
            kit::focus_initially(ui, &field);
            let footer = kit::footer(ui, &[("Save", Tone::Primary)], true);
            result = footer
                .action
                .map(|_| DialogResult::SetRepoSetup { repo: *repo, command: command.trim().to_string() });
            close = result.is_some() || footer.cancel;
        }
        // `app_prompts` draws these itself, with the panes they act on.
        Dialog::Queue(_)
        | Dialog::Broadcast(_)
        | Dialog::TerminalSearch(_)
        | Dialog::AgentsOverview
        | Dialog::TurnChanges(_)
        | Dialog::Permissions(_)
        | Dialog::Brief(_)
        | Dialog::NewComparison(_)
        | Dialog::Comparison(_) => close = true,
    });
    close |= modal.should_close();
    (close, result)
}

/// A title, optional description and one name field. Returns the trimmed name once submitted,
/// plus whether the dialog was cancelled.
fn name_form(
    ui: &mut Ui,
    heading: &str,
    about: Option<&str>,
    hint: &str,
    ok_label: &str,
    name: &mut String,
) -> (Option<String>, bool) {
    kit::title(ui, heading);
    if let Some(about) = about {
        kit::description(ui, about);
    }
    let field = kit::field(ui, name, hint, false);
    kit::focus_initially(ui, &field);
    let footer = kit::footer(ui, &[(ok_label, Tone::Primary)], true);
    let name = name.trim().to_string();
    ((footer.action.is_some() && !name.is_empty()).then_some(name), footer.cancel)
}
