//! Agents overview (⇧⌘A): every agent pane in every project on one sheet — what it is doing and
//! for how long, its task, model and context, where it runs, and anything that looks wrong
//! (`agent_health`). The ones that need a look come first; a click goes to the pane.

use eframe::egui::{Context, Id, Modal, RichText, ScrollArea, Ui};

use super::Action;
pub use super::agents_overview_data::{AgentRow, rows};
use super::agents_overview_row as row;
use super::design::{self, TEXT_CAPTION, TEXT_SECONDARY, empty_state};
use super::widgets::muted;
use super::workspace_overview::RepoRow;
use crate::agent_events::AgentStatus;
use crate::claude_status_line::StatusLine;
use crate::pr_status::CheckState;

const WIDTH: f32 = 860.0;
const LIST_HEIGHT: f32 = 460.0;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum View {
    #[default]
    Agents,
    Repos,
}

/// Draws the overview; returns whether it stays open.
pub fn show(
    ctx: &Context,
    rows: &[AgentRow],
    repos: &[RepoRow],
    limits: Option<&StatusLine>,
    actions: &mut Vec<Action>,
) -> bool {
    let mut open = true;
    let view_id = Id::unique("agents-overview-view");
    let mut view: View = ctx.data(|d| d.get_temp(view_id)).unwrap_or_default();
    let frame = design::surface_frame(&ctx.global_style().visuals, design::DIALOG_PADDING);
    let modal = Modal::new(Id::unique("agents-overview")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = design::space::S;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = design::space::XS;
            for (label, which) in [("Agents", View::Agents), ("Repos", View::Repos)] {
                if view_tab(ui, label, view == which).clicked() {
                    view = which;
                }
            }
            ui.add_space(design::space::S);
            let line = if view == View::Agents { summary(rows) } else { repos_summary(repos) };
            ui.label(RichText::new(line).size(TEXT_SECONDARY).color(muted(ui)));
            super::widgets::right_aligned(ui, |ui| {
                if super::widgets::glyph_button(ui, "×").on_hover_text("Close").clicked() {
                    open = false;
                }
                if let Some(limits) = limits.map(limits_text).filter(|t| !t.is_empty()) {
                    ui.add(
                        eframe::egui::Label::new(RichText::new(limits).size(TEXT_CAPTION).color(muted(ui)))
                            .truncate(),
                    );
                }
            });
        });
        ui.add_space(design::space::XS);
        ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            match view {
                View::Agents => open &= !agents_list(ui, rows, actions),
                View::Repos => open &= !super::workspace_overview::show(ui, repos, actions),
            }
        });
        if view == View::Agents && !rows.is_empty() {
            footnote(ui);
        }
    });
    ctx.data_mut(|d| d.insert_temp(view_id, view));
    open && !modal.should_close()
}

/// The agents, most pressing first; returns whether a click asks to close the sheet.
fn agents_list(ui: &mut Ui, rows: &[AgentRow], actions: &mut Vec<Action>) -> bool {
    if rows.is_empty() {
        empty_state(ui, "No agents yet — ⇧⌘T starts one");
        return false;
    }
    row::header(ui);
    for agent in rows {
        let (response, chip) = ui.push_id(agent.pane, |ui| row::show(ui, agent)).inner;
        if let Some(chip) = chip {
            actions.push(match chip {
                row::Chip::LastTurn => Action::OpenTurnChanges(agent.pane),
                row::Chip::Brief => Action::OpenBrief(agent.pane),
                row::Chip::Answer { allow } => Action::AnswerApproval { pane: agent.pane, allow },
            });
        } else if response.clicked() {
            actions.push(Action::SelectTab { repo: agent.repo, tab: agent.tab });
            actions.push(Action::FocusPane { tab: agent.tab, pane: agent.pane });
            return true;
        }
    }
    false
}

/// A title-sized tab of the sheet, underlined in the accent while shown.
fn view_tab(ui: &mut Ui, label: &str, selected: bool) -> eframe::egui::Response {
    let color = if selected { ui.visuals().strong_text_color() } else { muted(ui) };
    let text = RichText::new(label).size(design::TEXT_TITLE).color(color);
    let text = if selected { text.strong() } else { text };
    let response =
        ui.add(eframe::egui::Label::new(text).sense(eframe::egui::Sense::click()).selectable(false));
    if selected {
        let rect = response.rect;
        let y = rect.bottom() + 3.0;
        ui.painter().hline(rect.x_range(), y, eframe::egui::Stroke::new(2.0, super::widgets::accent(ui)));
    }
    ui.add_space(8.0);
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// "6 repos · 2 with changes · 1 failing CI".
fn repos_summary(repos: &[RepoRow]) -> String {
    let changed = repos.iter().filter(|r| r.changed > 0).count();
    let failing =
        repos.iter().filter(|r| r.pr.as_ref().is_some_and(|p| p.1 == Some(CheckState::Failing))).count();
    let mut parts = vec![format!("{} {}", repos.len(), if repos.len() == 1 { "repo" } else { "repos" })];
    if changed > 0 {
        parts.push(format!("{changed} with changes"));
    }
    if failing > 0 {
        parts.push(format!("{failing} failing CI"));
    }
    parts.join(" · ")
}

/// "5 agents · 2 working · 1 needs you · 3 issues".
fn summary(rows: &[AgentRow]) -> String {
    let count = |f: &dyn Fn(&AgentRow) -> bool| rows.iter().filter(|r| f(r)).count();
    let working = count(&|r| r.status == Some(AgentStatus::Working));
    let waiting = count(&|r| r.status.is_some_and(|s| s.needs_attention() && s != AgentStatus::Done));
    let issues: usize = rows.iter().map(|r| r.issues.len()).sum();
    let noun = if rows.len() == 1 { "agent" } else { "agents" };
    let mut parts = vec![format!("{} {noun}", rows.len())];
    if working > 0 {
        parts.push(format!("{working} working"));
    }
    if waiting > 0 {
        parts.push(format!("{waiting} need you"));
    }
    if issues > 0 {
        parts.push(if issues == 1 { "1 issue".into() } else { format!("{issues} issues") });
    }
    parts.join(" · ")
}

/// "5h limit 42% · week 18%".
fn limits_text(limits: &StatusLine) -> String {
    let windows = [("5h limit", &limits.five_hour), ("week", &limits.seven_day)];
    let parts: Vec<String> = windows
        .iter()
        .filter_map(|(name, limit)| limit.as_ref().map(|l| format!("{name} {:.0}%", l.used_percent)))
        .collect();
    parts.join(" · ")
}

fn footnote(ui: &mut Ui) {
    let text = "Checks: working with no output for 10m, waiting on you for 5m, context over 80%, \
                failed turns, exited processes, paused queues.";
    ui.label(RichText::new(text).size(TEXT_CAPTION).color(muted(ui)));
}
