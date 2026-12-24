use eframe::egui::{Align, Frame, Label, Layout, Panel, Rect, RichText, ScrollArea, Ui};
use uuid::Uuid;

use super::Action;
use super::agent_status;
use super::agents_popup;
use super::chevron;
use super::chrome::window_drag_area;
use super::context_menu::{Item, divider, submenu};
use super::design::{TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, space};
use super::icons::Icon;
use super::question_card::{self, Waiting};
use super::repo_drag::{self, RepoSpan};
use super::repo_indicators::busy_mark;
use super::sidebar_rows::repo_block;
use super::widgets::{glyph_button, icon_button, menu_icon, muted, right_aligned, row_hovered, row_sized};
use crate::agent_events::AgentStatus;
use crate::agent_launch::{Agent, agent_of};
use crate::file_drag::FileDrag;
use crate::git_watcher::GitWatcher;
use crate::model::{AppState, PaneKind, Project, Repo, Tab, now_secs};
use crate::pr_status::PrWatcher;
use crate::programs::{self, Program};
use crate::session_pool::SessionPool;
use crate::tab_title;

pub(super) const TRAFFIC_LIGHTS_HEIGHT: f32 = 34.0;
/// Space between projects, which with their captions is all that separates them.
const PROJECT_GAP: f32 = space::L + space::XS;
/// Where the text of rows starts, for the title to line up with.
const TEXT_LEFT: f32 = 12.0;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    state: &AppState,
    git: &GitWatcher,
    prs: &PrWatcher,
    pool: &SessionPool,
    drag: &FileDrag,
    questions: &[Waiting],
    actions: &mut Vec<Action>,
) {
    ui.visuals_mut().override_text_color = Some(state.settings.theme.sidebar_text());
    // Room for the macOS traffic lights, which float over the hidden titlebar.
    let strip = ui.max_rect().with_max_y(ui.max_rect().top() + TRAFFIC_LIGHTS_HEIGHT);
    window_drag_area(ui, strip);
    ui.add_space(TRAFFIC_LIGHTS_HEIGHT);
    ui.horizontal(|ui| {
        ui.add_space(TEXT_LEFT);
        section_title(ui, "Projects");
        right_aligned(ui, |ui| {
            // Match the inner shrink of the rows below so the buttons line up.
            ui.add_space(6.0);
            if glyph_button(ui, "+").on_hover_text("New project").clicked() {
                actions.push(Action::OpenNewProject);
            }
        });
    });
    ui.add_space(space::M);

    Panel::bottom("sidebar-footer").show_separator_line(false).frame(Frame::new()).show(ui, |ui| {
        ui.horizontal(|ui| {
            if icon_button(ui, "⚙")
                .on_hover_text(crate::keymap_hint::with_hint("Settings", "settings.open"))
                .clicked()
            {
                actions.push(Action::OpenSettings);
            }
            agents_popup::show(ui, state, pool, actions);
        });
    });
    question_card::show(ui, questions, actions);

    let mut spans: Vec<(Uuid, Rect)> = Vec::new();
    let mut repo_spans: Vec<RepoSpan> = Vec::new();
    let list = ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let now = now_secs();
        for (index, project) in state.projects.iter().enumerate() {
            if index > 0 {
                ui.add_space(PROJECT_GAP);
            }
            let top = ui.cursor().top();
            project_row(ui, project, pool, actions);
            if !project.collapsed {
                ui.add_space(4.0);
                for repo in &project.repos {
                    // A worktree shows inside the repo it was made from.
                    if repo.worktree_of.is_some_and(|main| project.repos.iter().any(|r| r.id == main)) {
                        continue;
                    }
                    let worktrees: Vec<&Repo> =
                        project.repos.iter().filter(|r| r.worktree_of == Some(repo.id)).collect();
                    let top = ui.cursor().top();
                    repo_block(ui, repo, &worktrees, state, git, prs, pool, now, actions);
                    let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
                    repo_spans.push(RepoSpan { project: project.id, repo: repo.id, rect });
                }
                if project.repos.is_empty() {
                    let (response, ()) = row_sized(ui, false, 12.0, 28.0, |ui| {
                        ui.label(RichText::new("Add repositories…").color(muted(ui)).size(TEXT_BODY));
                    });
                    if response.clicked() {
                        actions.push(Action::AddRepos(project.id));
                    }
                }
            }
            let span = ui.max_rect().x_range();
            spans.push((project.id, Rect::from_x_y_ranges(span, top..=ui.cursor().top())));
        }
        if state.projects.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new("No projects yet.").color(muted(ui)));
            if ui.button("New project").clicked() {
                actions.push(Action::OpenNewProject);
            }
        }
    });
    drop_target(ui, drag, &spans, actions);
    repo_drag::drop_target(ui, state, list.inner_rect, &spans, &repo_spans, actions);
}

/// Dropping folders on a project adds them there; elsewhere in the sidebar, to the current one.
fn drop_target(ui: &Ui, drag: &FileDrag, spans: &[(Uuid, Rect)], actions: &mut Vec<Action>) {
    let panel = ui.max_rect();
    let Some(pointer) = drag.pointer() else { return };
    let project = spans.iter().find(|(_, rect)| rect.contains(pointer));
    if drag.hovering(panel) {
        FileDrag::paint_target(ui, project.map_or(panel, |(_, rect)| rect.expand(2.0)));
    }
    if let Some(paths) = drag.dropped_in(panel) {
        actions.push(Action::AddDroppedRepos { project: project.map(|(id, _)| *id), paths: paths.to_vec() });
    }
}

/// Heading of a sidebar section.
fn section_title(ui: &mut Ui, text: &str) {
    let title = RichText::new(text).color(ui.visuals().text_color()).size(TEXT_SECONDARY);
    ui.add(Label::new(title).selectable(false));
}

fn project_row(ui: &mut Ui, project: &Project, pool: &SessionPool, actions: &mut Vec<Action>) {
    let (response, ()) = row_sized(ui, false, 0.0, 26.0, |ui| {
        let hovered = row_hovered(ui);
        right_aligned(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            menu_icon(ui, "⋯", hovered, |ui| project_menu(ui, project, actions));
            // A folded project still says when an agent in it works or waits on the user.
            if project.collapsed {
                let tabs = || project.repos.iter().flat_map(|r| &r.tabs);
                if tabs().any(|t| tab_busy(t, pool)) {
                    busy_mark(ui);
                }
                if let Some(status) =
                    tabs().filter_map(|t| tab_status(t, pool)).filter(|s| s.needs_attention()).max()
                {
                    agent_status::pill(ui, status);
                }
            }
            // A caption rather than a row, so it doesn't read as another repo.
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(6.0);
                let color = muted(ui);
                let name =
                    RichText::new(project.name.to_uppercase()).strong().size(TEXT_CAPTION).color(color);
                ui.add(Label::new(name).truncate().selectable(false));
                chevron::show(ui, !project.collapsed);
            });
        });
    });
    if response.clicked() {
        actions.push(Action::ToggleProject(project.id));
    }
    response.context_menu(|ui| project_menu(ui, project, actions));
}

/// The menu of a project, on its "⋯" and on a right click.
fn project_menu(ui: &mut Ui, project: &Project, actions: &mut Vec<Action>) {
    if Item::new(Icon::FolderPlus, "Add repositories…").clicked(ui) {
        actions.push(Action::AddRepos(project.id));
    }
    if Item::new(Icon::Rename, "Rename…").clicked(ui) {
        actions.push(Action::OpenRenameProject(project.id));
    }
    divider(ui);
    if Item::new(Icon::Minus, "Remove project").danger().clicked(ui) {
        actions.push(Action::RemoveProject(project.id));
    }
}

pub fn tab_menu(ui: &mut Ui, state: &AppState, repo: Uuid, tab: Uuid, actions: &mut Vec<Action>) {
    // A look at a tab that isn't on screen, without leaving the one that is.
    let shown =
        state.selected_repo == Some(repo) && state.repo(repo).is_some_and(|r| r.active_tab == Some(tab));
    let pane = state
        .repo(repo)
        .and_then(|r| r.tabs.iter().find(|t| t.id == tab))
        .and_then(|t| t.active_pane.or_else(|| t.panes.first().map(|p| p.id)));
    if let Some(pane) = pane.filter(|_| !shown)
        && Item::new(Icon::Eye, "Peek").clicked(ui)
    {
        actions.push(Action::Peek(pane));
    }
    if Item::new(Icon::Rename, "Rename tab…").clicked(ui) {
        actions.push(Action::OpenRenameTab { repo, tab });
    }
    let agent = pane.and_then(|p| state.find_pane(p)).is_some_and(|(_, _, p)| p.kind == PaneKind::Agent);
    if let Some(pane) = pane.filter(|_| agent) {
        divider(ui);
        if Item::new(Icon::Queue, "Queue prompts…").command("agent.queue_prompt").clicked(ui) {
            actions.push(Action::OpenQueue(Some(pane)));
        }
        if Item::new(Icon::Brief, "Task brief…").command("agent.brief").clicked(ui) {
            actions.push(Action::OpenBrief(pane));
        }
    }
    divider(ui);
    let found = state.repo(repo).and_then(|r| r.tabs.iter().find(|t| t.id == tab));
    if found.is_some_and(|t| !t.is_document()) && Item::new(Icon::Layout, "Save layout…").clicked(ui) {
        actions.push(Action::OpenSaveLayout { repo, tab });
    }
    let others: Vec<&Repo> = state.projects.iter().flat_map(|p| &p.repos).filter(|r| r.id != repo).collect();
    if !others.is_empty() {
        submenu(ui, Icon::MoveTo, "Move to", |ui| {
            for other in others {
                if Item::new(Icon::Folder, &other.name).clicked(ui) {
                    actions.push(Action::MoveTabToRepo { from: repo, tab, to: other.id });
                }
            }
        });
    }
    let settle = if found.is_some_and(|t| t.settled) {
        Item::new(Icon::Unsettle, "Bring back")
    } else {
        Item::new(Icon::Settle, "Hide until it needs you")
    };
    if settle.clicked(ui) {
        actions.push(Action::ToggleSettleTab { repo, tab });
    }
    divider(ui);
    if Item::new(Icon::Close, "Close tab").command("tab.close").danger().clicked(ui) {
        actions.push(Action::CloseTab { repo, tab });
    }
}

/// Tab label: the running task's summary, else `fallback`.
pub fn tab_title(tab: &Tab, pool: &SessionPool, fallback: &str) -> String {
    let pane = tab.active_pane.or_else(|| tab.panes.first().map(|p| p.id));
    let live = pane.and_then(|id| pool.get(id)).and_then(|s| s.title());
    tab_title::display(tab, live, fallback)
}

/// What the tab shows as its icon: the agent in it (one Repodeck started, or one reporting from
/// a terminal), else what its terminal is running, else the shell.
pub fn tab_program(tab: &Tab, pool: &SessionPool) -> &'static Program {
    let sessions = || tab.panes.iter().filter_map(|p| pool.get(p.id));
    if let Some(agent) = sessions().find_map(|s| s.agent_kind()) {
        return programs::agent(agent);
    }
    if tab.kind() == PaneKind::Agent {
        return programs::agent(tab_agent(tab, pool));
    }
    let pane = tab.active_pane.or_else(|| tab.panes.first().map(|p| p.id));
    let running = pane.and_then(|id| pool.get(id)).and_then(|s| s.running_command());
    running
        .map(|line| {
            programs::for_command(line).or_else(|| programs::get("program")).unwrap_or(programs::shell())
        })
        .unwrap_or(programs::shell())
}

/// Which agent the tab runs; Claude until its pane has started.
pub fn tab_agent(tab: &Tab, pool: &SessionPool) -> Agent {
    let started = || tab.panes.iter().find_map(|p| agent_of(p.command.as_deref()?));
    let live = tab.panes.iter().filter_map(|p| pool.get(p.id)).find_map(|s| s.agent_kind());
    live.or_else(started).unwrap_or(Agent::Claude)
}

/// Whether an agent in the tab reports it is working, or a pane is producing output the user
/// didn't type.
pub fn tab_busy(tab: &Tab, pool: &SessionPool) -> bool {
    tab.panes.iter().filter_map(|p| pool.get(p.id)).any(|s| {
        s.agent_status() == Some(AgentStatus::Working)
            || s.raw_title().is_some_and(tab_title::is_working)
            || s.is_busy()
    })
}

/// The most pressing agent status among the tab's panes.
pub fn tab_status(tab: &Tab, pool: &SessionPool) -> Option<AgentStatus> {
    tab.panes.iter().filter_map(|p| pool.agent_status(p.id)).max()
}
