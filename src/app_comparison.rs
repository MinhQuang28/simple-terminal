//! Running one task with two agents and choosing between the results (`comparison`).

use eframe::egui;
use uuid::Uuid;

use crate::agent_launch;
use crate::app::{Job, RepodeckApp};
use crate::comparison::{self, Checkout, Comparison, Side};
use crate::model::PaneKind;
use crate::ui::compare_dialog::{self, Choice, CompareDialog};
use crate::ui::compare_sheet::{self, CompareSheet, SideView};
use crate::ui::dialog_kit as kit;
use crate::ui::dialogs::Dialog;
use crate::ui::toast;
use crate::worktree::{self, BranchFate};

impl RepodeckApp {
    /// Asks for the task and the two agents to give it to.
    pub(crate) fn open_new_comparison(&mut self, repo_id: Uuid) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        if worktree::list(&repo.path).is_empty() {
            toast::error(&self.ctx, format!("{} is not a git repository", repo.name));
            return;
        }
        let from = worktree::default_branch(&repo.path).unwrap_or_else(|| "the current commit".into());
        self.dialog = Some(Dialog::NewComparison(CompareDialog::new(repo_id, from, self.agent_choices())));
    }

    /// The agent of Settings, then the agent launch presets.
    fn agent_choices(&self) -> Vec<Choice> {
        let settings = &self.state.settings;
        let label = agent_launch::agent_of(&settings.agent_command).map_or("Agent", |a| a.label());
        let presets = settings.presets.iter().filter(|p| p.agent && !p.command.trim().is_empty());
        let presets = presets.map(|p| {
            let command = p.command.trim().to_string();
            let name = Some(p.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&command).to_string();
            Choice { label: name, command: Some(command) }
        });
        std::iter::once(Choice { label: label.into(), command: None }).chain(presets).collect()
    }

    /// Returns whether the dialog stays open.
    pub(crate) fn show_new_comparison(&mut self, ctx: &egui::Context, dialog: &mut CompareDialog) -> bool {
        let modal = kit::modal(ctx, |ui| compare_dialog::show(ui, dialog));
        let dismissed = modal.should_close();
        let outcome = modal.inner;
        if let Some((prompt, agents)) = outcome.start {
            self.start_comparison(dialog.repo, prompt, agents);
            return false;
        }
        !(outcome.close || dismissed)
    }

    fn start_comparison(&mut self, repo_id: Uuid, prompt: String, agents: [Choice; 2]) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        let source = repo.path.clone();
        toast::info(&self.ctx, "Making two worktrees…");
        self.spawn_job("comparison-start", move || {
            let made = comparison::check_out(&source, &prompt);
            Box::new(move |app: &mut RepodeckApp| match made {
                Ok(checkouts) => app.run_comparison(repo_id, prompt, agents, checkouts),
                Err(err) => {
                    toast::error(&app.ctx, "The comparison did not start: see the notifications");
                    app.report_error("Comparison not started", err);
                }
            }) as Job
        });
    }

    /// Starts an agent on the task in each of the worktrees made for it, leaving the view as is.
    fn run_comparison(&mut self, from: Uuid, prompt: String, agents: [Choice; 2], made: [Checkout; 2]) {
        let mut sides = Vec::new();
        for (agent, checkout) in agents.into_iter().zip(made) {
            for warning in checkout.warnings {
                self.report_error("Worktree copy incomplete", warning);
            }
            let repo = self.list_worktree(from, &checkout.path);
            self.start_setup(repo);
            let Some(pane) = self.start_task(repo, prompt.clone(), agent.command, None) else { continue };
            let Checkout { branch, base, .. } = checkout;
            sides.push(Side { repo, pane, agent: agent.label, branch, base });
        }
        let Ok(sides) = <[Side; 2]>::try_from(sides) else { return };
        self.state.comparisons.push(Comparison { id: Uuid::new_v4(), prompt, sides });
        self.dirty = true;
        toast::success(&self.ctx, "Both agents started. “Comparison results” in the repo's menu shows them.");
    }

    pub(crate) fn open_comparison(&mut self, id: Uuid) {
        self.dialog = Some(Dialog::Comparison(Box::new(CompareSheet::new(id, self.ctx.clone()))));
    }

    /// Returns whether the sheet stays open.
    pub(crate) fn show_comparison(&mut self, ctx: &egui::Context, sheet: &mut CompareSheet) -> bool {
        let Some(comparison) = self.state.comparison(sheet.id).cloned() else { return false };
        let mut views = Vec::new();
        for (index, side) in comparison.sides.iter().enumerate() {
            let Some(repo) = self.state.repo(side.repo) else { return false };
            let status = self.git.status(&repo.path);
            let generation = status.as_ref().map_or(0, |s| s.generation);
            if sheet.sides[index].wants(generation) {
                self.count_changes(sheet.id, index, generation, repo.path.clone(), side.base.clone());
            }
            views.push(SideView {
                side,
                path: repo.path.clone(),
                branch: status.as_ref().map(|s| s.branch.clone()).unwrap_or_else(|| side.branch.clone()),
                git: status,
                agent: self.pool.agent_status(side.pane),
            });
        }
        let Ok(views) = <[SideView; 2]>::try_from(views) else { return false };
        let outcome = compare_sheet::show(ctx, sheet, &comparison.prompt, &views, &self.state.settings);
        if let Some(pane) = outcome.go_to {
            self.focus_pane(pane);
            return false;
        }
        if let Some(index) = outcome.keep {
            self.keep_side(&comparison, index);
            return false;
        }
        outcome.open
    }

    /// Lists what a side changed, for the sheet if it is still open by then.
    fn count_changes(
        &self,
        id: Uuid,
        index: usize,
        generation: u64,
        path: std::path::PathBuf,
        base: String,
    ) {
        self.spawn_job("comparison-changes", move || {
            let files = comparison::changes(&path, &base);
            Box::new(move |app: &mut RepodeckApp| {
                if let Some(Dialog::Comparison(sheet)) = &mut app.dialog
                    && sheet.id == id
                {
                    sheet.sides[index].loaded(generation, files);
                }
            }) as Job
        });
    }

    /// Ends the comparison with side `index`: the other's worktree, changes and branch are deleted.
    fn keep_side(&mut self, comparison: &Comparison, index: usize) {
        let (kept, other) = (&comparison.sides[index], &comparison.sides[1 - index]);
        let Some(path) = self.state.repo(other.repo).map(|r| r.path.clone()) else { return };
        // Only the branch made for the comparison goes: the agent may have switched to another.
        let own = worktree::current_branch(&path).as_ref() == Some(&other.branch);
        self.state.comparisons.retain(|c| c.id != comparison.id);
        self.dirty = true;
        self.focus_pane(kept.pane);
        self.remove_worktree(other.repo, if own { BranchFate::Delete } else { BranchFate::Keep }, true);
    }

    /// Runs the repo's worktree setup command, if it has one, in a shell tab of its own started
    /// now: a tab in the background otherwise starts only once it is shown.
    pub(crate) fn start_setup(&mut self, repo: Uuid) {
        let setup = self.state.repo(repo).map(|r| r.setup_command.clone()).unwrap_or_default();
        if !setup.is_empty()
            && let Some(pane) = self.add_tab(repo, PaneKind::Shell, None)
        {
            self.pool.set_startup(pane, setup);
            if let Err(err) = crate::socket_commands::start(self, pane) {
                self.report_error("Worktree setup did not start", err);
            }
        }
    }

    /// Starts an agent (`command`, or the one of Settings) on `task` in a background tab of `repo`,
    /// reporting to the `parent` pane that asked for it; returns its pane.
    pub(crate) fn start_task(
        &mut self,
        repo: Uuid,
        task: String,
        command: Option<String>,
        parent: Option<Uuid>,
    ) -> Option<Uuid> {
        let pane = self.add_tab(repo, PaneKind::Agent, None)?;
        if let Some(command) = command {
            self.set_pane_command(pane, command);
        }
        self.set_pane_parent(pane, parent);
        self.pool.set_startup(pane, task);
        if let Err(err) = crate::socket_commands::start(self, pane) {
            self.report_error("The agent did not start in the worktree", err);
        }
        Some(pane)
    }
}
