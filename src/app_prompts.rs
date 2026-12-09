//! Dialogs that act on running panes: an agent's queue, one prompt sent to several panes, and
//! the search across every terminal's output.

use eframe::egui;
use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::model::PaneKind;
use crate::prompt_queue::{self, Submitted};
use crate::terminal_search::{self, PaneText};
use crate::ui::broadcast_dialog::{self, BroadcastDialog, Target};
use crate::ui::dialog_kit as kit;
use crate::ui::dialogs::Dialog;
use crate::ui::queue_dialog::{self, QueueDialog, QueueView};
use crate::ui::sidebar::tab_title;
use crate::ui::terminal_search_panel::{self, TerminalSearch};
use crate::ui::toast;

impl RepodeckApp {
    /// Opens the queue of `pane`, or of the active pane, when it runs an agent.
    pub(crate) fn open_queue(&mut self, pane: Option<Uuid>) {
        let pane = pane.or_else(|| self.terminal_pane(&self.ctx)).or_else(|| self.active_pane_id());
        let Some(pane) = pane else { return };
        if !self.is_agent_pane(pane) {
            toast::info(&self.ctx, "Prompts queue up for agents: this pane isn't running one");
            return;
        }
        self.dialog = Some(Dialog::Queue(QueueDialog { pane, draft: String::new() }));
    }

    pub(crate) fn open_broadcast(&mut self) {
        self.dialog = Some(Dialog::Broadcast(BroadcastDialog::new()));
    }

    pub(crate) fn is_agent_pane(&self, pane: Uuid) -> bool {
        let agent_tab = self.state.find_pane(pane).is_some_and(|(_, _, p)| p.kind == PaneKind::Agent);
        agent_tab || self.pool.agent_status(pane).is_some()
    }

    /// Draws the queue or broadcast dialog when one is open; false for any other dialog.
    pub(crate) fn show_prompt_dialog(&mut self, ctx: &egui::Context) -> bool {
        match self.dialog.take() {
            Some(Dialog::Queue(mut dialog)) => {
                if self.show_queue(ctx, &mut dialog) {
                    self.dialog = Some(Dialog::Queue(dialog));
                }
                true
            }
            Some(Dialog::Broadcast(mut dialog)) => {
                if self.show_broadcast(ctx, &mut dialog) {
                    self.dialog = Some(Dialog::Broadcast(dialog));
                }
                true
            }
            Some(Dialog::TerminalSearch(mut search)) => {
                if self.show_terminal_search(ctx, &mut search) {
                    self.dialog = Some(Dialog::TerminalSearch(search));
                }
                true
            }
            other => self.show_agent_sheet(ctx, other),
        }
    }

    /// Returns whether the dialog stays open.
    fn show_queue(&mut self, ctx: &egui::Context, dialog: &mut QueueDialog) -> bool {
        let status = self.pool.agent_status(dialog.pane);
        let found = self.state.find_pane(dialog.pane);
        let Some(title) =
            found.map(|(repo, tab, _)| format!("{} · {}", repo.name, tab_title(tab, &self.pool, &repo.name)))
        else {
            return false;
        };
        let Some(pane) = self.state.pane_mut(dialog.pane) else { return false };
        let modal = kit::modal(ctx, |ui| {
            queue_dialog::show(ui, dialog, QueueView { title: &title, status, queue: &mut pane.queue })
        });
        let dismissed = modal.should_close();
        let outcome = modal.inner;
        self.dirty |= outcome.edited;
        if let Some(text) = outcome.submit {
            self.submit_prompt(dialog.pane, text);
        }
        !(outcome.close || dismissed)
    }

    fn show_broadcast(&mut self, ctx: &egui::Context, dialog: &mut BroadcastDialog) -> bool {
        let targets = self.broadcast_targets();
        let terminal_panes = self.state.projects.iter().flat_map(|p| &p.repos).flat_map(|r| &r.tabs);
        let all = terminal_panes.filter(|t| !t.is_document()).map(|t| t.panes.len()).sum::<usize>();
        let not_started = all.saturating_sub(targets.len());
        let modal = kit::modal(ctx, |ui| broadcast_dialog::show(ui, dialog, &targets, not_started));
        let dismissed = modal.should_close();
        let outcome = modal.inner;
        let Some((text, panes)) = outcome.send else { return !(outcome.close || dismissed) };
        let (mut sent, mut queued) = (0, 0);
        for pane in panes {
            match self.submit_prompt(pane, text.clone()) {
                Some(Submitted::Sent) => sent += 1,
                Some(Submitted::Queued) => queued += 1,
                None => {}
            }
        }
        if sent + queued == 0 {
            toast::error(ctx, "Nothing sent: none of the panes could take the prompt");
            return false;
        }
        let summary = match (sent, queued) {
            (s, 0) => format!("Sent to {s} {}", plural(s)),
            (0, q) => format!("Queued for {q} busy {}", plural(q)),
            (s, q) => format!("Sent to {s} {} · queued for {q}", plural(s)),
        };
        toast::success(ctx, summary);
        false
    }

    /// Every running pane, the selected repo's family (it and its worktrees) first.
    fn broadcast_targets(&self) -> Vec<Target> {
        let family = |id: Uuid| self.state.repo(id).map(|r| r.worktree_of.unwrap_or(r.id));
        let here = self.state.selected_repo.and_then(family);
        let mut targets = Vec::new();
        for repo in self.state.projects.iter().flat_map(|p| &p.repos) {
            for tab in repo.tabs.iter().filter(|t| !t.is_document()) {
                for pane in tab.panes.iter().filter(|p| self.pool.get(p.id).is_some()) {
                    targets.push(Target {
                        pane: pane.id,
                        repo_name: repo.name.clone(),
                        tab_title: tab_title(tab, &self.pool, &repo.name),
                        status: self.pool.agent_status(pane.id),
                        agent: self.is_agent_pane(pane.id),
                        nearby: here.is_some() && family(repo.id) == here,
                    });
                }
            }
        }
        targets.sort_by_key(|t| !t.nearby);
        targets
    }

    /// Sends `text` to `pane` now when its agent is free and nothing is queued ahead, else queues
    /// it; `None` when the pane isn't running.
    pub(crate) fn submit_prompt(&mut self, pane: Uuid, text: String) -> Option<Submitted> {
        self.pool.get(pane)?;
        let status = self.pool.agent_status(pane);
        let queue = &mut self.state.pane_mut(pane)?.queue;
        let (how, now) = prompt_queue::submit(queue, status, text);
        if let (Some(text), Some(session)) = (now, self.pool.get_mut(pane)) {
            prompt_queue::send(session, &text);
        }
        self.dirty = true;
        Some(how)
    }
}

impl RepodeckApp {
    /// Opens the search across terminals on a snapshot of every running pane's output.
    pub(crate) fn open_terminal_search(&mut self) {
        let mut snapshot = Vec::new();
        let mut not_started = 0;
        for repo in self.state.projects.iter().flat_map(|p| &p.repos) {
            for tab in repo.tabs.iter().filter(|t| !t.is_document()) {
                let place = format!("{} · {}", repo.name, tab_title(tab, &self.pool, &repo.name));
                for pane in &tab.panes {
                    let Some(session) = self.pool.get(pane.id) else {
                        not_started += 1;
                        continue;
                    };
                    let lines =
                        crate::terminal::text_lines(&session.term.lock(), terminal_search::LINES_PER_PANE);
                    snapshot.push(PaneText { pane: pane.id, place: place.clone(), lines });
                }
            }
        }
        self.dialog = Some(Dialog::TerminalSearch(TerminalSearch::new(snapshot, not_started)));
    }

    fn show_terminal_search(&mut self, ctx: &egui::Context, search: &mut TerminalSearch) -> bool {
        let outcome = terminal_search_panel::show(ctx, search);
        let Some((pane, line)) = outcome.open else { return !outcome.close };
        if self.focus_pane(pane)
            && let Some(session) = self.pool.get_mut(pane)
        {
            crate::terminal::view::reveal_match(session, &search.query, search.options, line);
        }
        false
    }
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "pane" } else { "panes" }
}
