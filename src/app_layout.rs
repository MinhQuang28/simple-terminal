use eframe::egui::{CentralPanel, CornerRadius, Frame, Margin, Panel, Stroke};

use crate::agent_launch::Agent;
use crate::app::RepodeckApp;
use crate::claude_status_line::StatusLine;
use crate::ui::workspace::Workspace;
use crate::ui::{Action, chrome, code_sidebar, sidebar, workspace};

impl RepodeckApp {
    /// Sidebar, files panel, top/status bars, and the rounded content card in the middle.
    pub(crate) fn layout(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let theme = &self.state.settings.theme;
        let window_bg = theme.window_background();
        let card = Frame::new()
            .fill(theme.background.color())
            .stroke(Stroke::new(1.0, theme.border()))
            .corner_radius(CornerRadius::same(12));
        let status = self
            .state
            .selected_repo
            .and_then(|id| self.state.repo(id))
            .and_then(|r| self.git.status(&r.path));

        let questions = self.waiting_questions();
        let sidebar_frame =
            Frame::new().fill(window_bg).inner_margin(Margin { left: 10, right: 6, top: 0, bottom: 8 });
        let panel = Panel::left("sidebar")
            .resizable(true)
            .show_separator_line(false)
            .default_size(270.0)
            .size_range(200.0..=600.0)
            .frame(sidebar_frame)
            .show(ui, |ui| {
                let (pool, drag) = (&self.pool, &self.drag);
                sidebar::show(ui, &self.state, &self.git, &self.prs, pool, drag, &questions, actions)
            });
        let mut handles = vec![(panel.response.rect.right(), panel.response.rect, "sidebar")];
        let agent_status = self.active_status_line();
        let models = self.usage.models();
        // Codex and Antigravity have limits of their own, shown while their pane is the active one.
        let other_agent = self
            .active_pane_id()
            .and_then(|id| self.pool.get(id)?.agent_kind())
            .filter(|kind| *kind != Agent::Claude);
        // Only Claude Code's transcripts are known.
        let transcript = self
            .active_pane_id()
            .and_then(|id| self.pool.get(id))
            .filter(|session| other_agent.is_none() && session.is_agent())
            .and_then(|session| session.transcript());
        let files = transcript.map(|path| self.chat_files.of(path)).unwrap_or_default();
        let agent = chrome::AgentInfo {
            running: self.active_pane_id().and_then(|id| self.pool.get(id)).is_some_and(|s| s.is_agent()),
            files: &files,
            switchable: other_agent.is_none(),
            model: agent_status.as_ref().and_then(|s| s.model.as_deref()),
            effort: agent_status.as_ref().and_then(|s| s.effort.as_deref()),
            context: agent_status.as_ref().and_then(|s| s.context_percent),
            models: &models,
        };

        Panel::top("topbar")
            .exact_size(44.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(window_bg).inner_margin(Margin { left: 6, right: 6, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                let context = agent_status.as_ref().and_then(|s| s.context_percent);
                // Whichever is newer: what Claude was asked directly, or an agent pane's report.
                let limits = match other_agent {
                    Some(agent) => self.pool.latest_limits(agent),
                    None => [self.usage.latest(), self.pool.latest_limits(Agent::Claude)]
                        .into_iter()
                        .flatten()
                        .max_by_key(|l| l.reported_at),
                };
                let usage = (other_agent.unwrap_or(Agent::Claude), limits.as_ref(), context);
                chrome::top_bar(ui, &self.state, &self.inbox, &self.pool, usage, actions)
            });

        // Files, search and the library, on the right in every view under the top bar; ⌘B toggles
        // them.
        let selected = self.state.selected_repo.and_then(|id| self.state.repo(id));
        if let Some(repo) = selected.filter(|_| self.state.show_code_panel) {
            let frame =
                Frame::new().fill(window_bg).inner_margin(Margin { left: 6, right: 6, top: 0, bottom: 8 });
            let panel = Panel::right("code-sidebar")
                .resizable(true)
                .show_separator_line(false)
                .default_size(330.0)
                .size_range(270.0..=900.0)
                .frame(frame)
                .show(ui, |ui| {
                    let sources = code_sidebar::Sources {
                        tree: &mut self.file_tree,
                        search: &mut self.search,
                        library: &self.library,
                    };
                    code_sidebar::show(ui, &self.state, repo, sources, actions)
                });
            handles.push((panel.response.rect.left(), panel.response.rect, "code-sidebar"));
        }
        Panel::bottom("statusbar")
            .exact_size(28.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(window_bg).inner_margin(Margin::symmetric(6, 0)))
            .show(ui, |ui| {
                let selected = self.state.selected_repo;
                let running = chrome::GitRunning {
                    switching: selected.and_then(|id| self.git_views.switching(id)),
                    busy: selected.and_then(|id| self.git_views.busy(id)),
                };
                let status = status.as_deref();
                chrome::status_bar(ui, &self.state, status, running, &agent, &self.pool, actions)
            });

        CentralPanel::default().frame(Frame::new().fill(window_bg)).show(ui, |ui| {
            card.show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let mut ws = Workspace {
                    state: &self.state,
                    git: &self.git,
                    pool: &mut self.pool,
                    buffers: &mut self.buffers,
                    diffs: &mut self.diffs,
                    git_views: &mut self.git_views,
                    history: &self.claude_history,
                    drag: &self.drag,
                    pending_focus: &mut self.pending_focus,
                    goto: &mut self.pending_goto,
                    editor_commands: &mut self.editor_commands,
                    actions,
                };
                workspace::show(ui, &mut ws);
            });
        });
        for (edge, rect, name) in handles {
            resize_handle(ui, edge, rect, name, window_bg);
        }
    }

    /// What Claude Code last reported in the active pane, while an agent runs there.
    fn active_status_line(&self) -> Option<StatusLine> {
        let session = self.pool.get(self.active_pane_id()?)?;
        session.is_agent().then(|| session.agent_status_line()).flatten()
    }

    /// The selected repo's active pane.
    pub(crate) fn active_pane_id(&self) -> Option<uuid::Uuid> {
        let repo = self.state.selected_repo.and_then(|id| self.state.repo(id))?;
        let tab = repo.tabs.iter().find(|t| Some(t.id) == repo.active_tab)?;
        let pane = tab.panes.iter().find(|p| Some(p.id) == tab.active_pane).or(tab.panes.first())?;
        Some(pane.id)
    }
}

/// Lets the inner edge `x` of the side panel `name`, filled with `fill`, be dragged from either
/// side of it, with only the cursor to show for it. Call it after the panels beside it: egui's own
/// handle sits under them, so their content took every drag that started past the edge.
fn resize_handle(ui: &egui::Ui, x: f32, panel: egui::Rect, name: &str, fill: egui::Color32) {
    let radius = ui.style().interaction.resize_grab_radius_side;
    let rect = egui::Rect::from_x_y_ranges(x - radius..=x + radius, panel.y_range());
    // The id egui's `Panel` gives its resize handle, which is what it reads the drag from.
    let id = ui.scope_id().with(name).with("__resize");
    let on_top = egui::InteractOptions { move_to_top: true };
    let response = ui.interact_opt(rect, id, egui::Sense::click_and_drag(), on_top);
    if !response.hovered() && !response.dragged() {
        return;
    }
    ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    // The edge stays plain: paint over the line egui draws just inside it.
    let widgets = &ui.visuals().widgets;
    let width = widgets.hovered.fg_stroke.width.max(widgets.active.fg_stroke.width) + 1.0;
    let line = match x >= panel.right() {
        true => panel.with_min_x(x - width),
        false => panel.with_max_x(x + width),
    };
    ui.painter().rect_filled(line, 0.0, fill);
}

#[cfg(test)]
#[path = "app_layout_tests.rs"]
mod tests;
