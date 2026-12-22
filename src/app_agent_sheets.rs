//! The sheets about agents drawn over the window: the overview, a turn's changes, a repo's
//! permission rules and a task brief. They need the sessions, so the app draws them.

use eframe::egui;

use crate::app::RepodeckApp;
use crate::ui::brief_dialog::{self, BriefDialog};
use crate::ui::dialog_kit as kit;
use crate::ui::dialogs::Dialog;

impl RepodeckApp {
    /// Draws `dialog` if it is one of these sheets, keeping it open as it asks; returns whether
    /// it was one, putting anything else back.
    pub(crate) fn show_agent_sheet(&mut self, ctx: &egui::Context, dialog: Option<Dialog>) -> bool {
        let Some(dialog) = dialog else { return false };
        match dialog {
            Dialog::Permissions(dialog) => {
                let mut actions = Vec::new();
                if crate::ui::permissions_dialog::show(ctx, &dialog, &mut actions) {
                    self.dialog = Some(Dialog::Permissions(dialog));
                }
                for action in actions {
                    self.apply(action, ctx);
                }
                true
            }
            Dialog::TurnChanges(pane) => {
                let Some((repo, tab, found)) = self.state.find_pane(pane) else { return true };
                let title = crate::ui::sidebar::tab_title(tab, &self.pool, "Agent");
                let repo = repo.id;
                let mut actions = Vec::new();
                let summary = found.last_turn.as_ref();
                if crate::ui::turn_changes_dialog::show(ctx, &title, repo, summary, &mut actions) {
                    self.dialog = Some(Dialog::TurnChanges(pane));
                }
                for action in actions {
                    self.apply(action, ctx);
                }
                true
            }
            Dialog::AgentsOverview => {
                let rows = crate::ui::agents_overview::rows(&self.state, &self.pool, &self.git);
                let limits =
                    [self.usage.latest(), self.pool.latest_limits(crate::agent_launch::Agent::Claude)]
                        .into_iter()
                        .flatten()
                        .max_by_key(|l| l.reported_at);
                let mut actions = Vec::new();
                let repos =
                    crate::ui::workspace_overview::rows(&self.state, &self.pool, &self.git, &self.prs, &rows);
                if crate::ui::agents_overview::show(ctx, &rows, &repos, limits.as_ref(), &mut actions) {
                    self.dialog = Some(Dialog::AgentsOverview);
                    // Times and health move on their own.
                    ctx.request_repaint_after(std::time::Duration::from_secs(1));
                }
                for action in actions {
                    self.apply(action, ctx);
                }
                true
            }
            Dialog::Brief(mut dialog) => {
                if self.show_brief(ctx, &mut dialog) {
                    self.dialog = Some(Dialog::Brief(dialog));
                }
                true
            }
            Dialog::NewComparison(mut dialog) => {
                if self.show_new_comparison(ctx, &mut dialog) {
                    self.dialog = Some(Dialog::NewComparison(dialog));
                }
                true
            }
            Dialog::Comparison(mut sheet) => {
                if self.show_comparison(ctx, &mut sheet) {
                    self.dialog = Some(Dialog::Comparison(sheet));
                }
                true
            }
            other => {
                self.dialog = Some(other);
                false
            }
        }
    }

    /// Returns whether the dialog stays open.
    fn show_brief(&mut self, ctx: &egui::Context, dialog: &mut BriefDialog) -> bool {
        let Some((repo, tab, found)) = self.state.find_pane(dialog.pane) else { return false };
        if found.brief != dialog.seen {
            dialog.seen = found.brief.clone();
            dialog.brief = found.brief.clone().unwrap_or_default();
        }
        let status = match self.pool.agent_status(dialog.pane) {
            Some(crate::agent_events::AgentStatus::Idle) => "Idle",
            Some(status) => status.label(),
            None => "Not started",
        };
        let place =
            format!("{} · {} · {status}", repo.name, crate::ui::sidebar::tab_title(tab, &self.pool, "Agent"));
        let modal = kit::modal(ctx, |ui| brief_dialog::show(ui, dialog, &place));
        let dismissed = modal.should_close();
        let outcome = modal.inner;
        if outcome.save {
            let brief = Some(dialog.brief.clone()).filter(|b| !b.is_empty());
            let prompt = brief.as_ref().map(crate::task_brief::Brief::prompt);
            dialog.seen = brief.clone();
            if let Some(pane) = self.state.pane_mut(dialog.pane) {
                pane.brief = brief;
                self.dirty = true;
            }
            if let Some(prompt) = prompt.filter(|_| outcome.send) {
                self.submit_prompt(dialog.pane, prompt);
            }
        }
        !(outcome.close || dismissed)
    }
}
