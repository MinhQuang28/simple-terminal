//! One prompt to several panes at once: pick the panes, grouped by repo, and send. Agents busy
//! with something else get it queued instead, so nothing is typed over their work.

use std::collections::HashSet;

use eframe::egui::{Align, Layout, RichText, ScrollArea, Ui};
use uuid::Uuid;

use super::agent_status;
use super::design::{TEXT_CAPTION, TEXT_SECONDARY, section_label};
use super::dialog_kit::{self as kit, Tone};
use super::widgets::{muted, text_button};
use crate::agent_events::AgentStatus;
use crate::prompt_queue;

const LIST_HEIGHT: f32 = 260.0;

pub struct BroadcastDialog {
    pub text: String,
    pub selected: HashSet<Uuid>,
    /// Whether the first frame picked the default panes yet.
    pub seeded: bool,
}

impl BroadcastDialog {
    pub fn new() -> Self {
        Self { text: String::new(), selected: HashSet::new(), seeded: false }
    }
}

/// A pane that can take the prompt: a running terminal or agent.
pub struct Target {
    pub pane: Uuid,
    pub repo_name: String,
    pub tab_title: String,
    pub status: Option<AgentStatus>,
    pub agent: bool,
    /// In the selected repo or one of its worktrees.
    pub nearby: bool,
}

#[derive(Default)]
pub struct BroadcastOutcome {
    pub close: bool,
    pub send: Option<(String, Vec<Uuid>)>,
}

/// `targets` are the running panes; `not_started` counts the others, which can't take text yet.
pub fn show(
    ui: &mut Ui,
    dialog: &mut BroadcastDialog,
    targets: &[Target],
    not_started: usize,
) -> BroadcastOutcome {
    let mut outcome = BroadcastOutcome::default();
    if !dialog.seeded {
        dialog.selected = pick(targets, |t| t.agent && t.nearby && prompt_queue::can_send_now(t.status));
        dialog.seeded = true;
    }
    kit::title(ui, "Send to several panes");
    kit::description(ui, "Agents that are busy get it queued, and take it when they finish.");
    let (field, entered) = kit::prompt_area(ui, &mut dialog.text, "Prompt or command…", 3);
    kit::focus_initially(ui, &field);

    // One pill high, so the caption centers on the pills rather than riding above them.
    let row = eframe::egui::vec2(ui.available_width(), super::widgets::SMALL_PILL_HEIGHT);
    let layout = eframe::egui::Layout::left_to_right(eframe::egui::Align::Center);
    ui.allocate_ui_with_layout(row, layout, |ui| {
        ui.spacing_mut().item_spacing.x = super::design::space::XS;
        ui.label(RichText::new("Select").size(TEXT_CAPTION).color(muted(ui)));
        ui.add_space(super::design::space::XS);
        if text_button(ui, "Agents here", TEXT_CAPTION).clicked() {
            dialog.selected = pick(targets, |t| t.agent && t.nearby);
        }
        if text_button(ui, "Free agents", TEXT_CAPTION).clicked() {
            dialog.selected = pick(targets, |t| t.agent && prompt_queue::can_send_now(t.status));
        }
        if text_button(ui, "All", TEXT_CAPTION).clicked() {
            dialog.selected = pick(targets, |_| true);
        }
        if text_button(ui, "None", TEXT_CAPTION).clicked() {
            dialog.selected.clear();
        }
    });
    target_list(ui, dialog, targets);
    if not_started > 0 {
        let text = match not_started {
            1 => "1 pane hasn't started yet: open its tab once to include it".to_string(),
            n => format!("{n} panes haven't started yet: open their tabs once to include them"),
        };
        ui.label(RichText::new(text).size(TEXT_CAPTION).color(muted(ui)));
    }

    let count = targets.iter().filter(|t| dialog.selected.contains(&t.pane)).count();
    let queued = targets
        .iter()
        .filter(|t| dialog.selected.contains(&t.pane) && !prompt_queue::can_send_now(t.status))
        .count();
    kit::actions_row(ui, |ui| {
        let label = match count {
            0 => "Send".to_string(),
            1 => "Send to 1 pane".to_string(),
            n => format!("Send to {n} panes"),
        };
        let ready = count > 0 && !dialog.text.trim().is_empty();
        // Dimmed and inert until there is something to send and somewhere to send it.
        let clicked = ui.add_enabled_ui(ready, |ui| kit::button(ui, &label, Tone::Primary).clicked()).inner;
        if (clicked || entered) && ready {
            let panes = targets.iter().map(|t| t.pane).filter(|p| dialog.selected.contains(p)).collect();
            outcome.send = Some((dialog.text.trim().to_string(), panes));
        }
        outcome.close = kit::button(ui, "Cancel", Tone::Secondary).clicked();
        if queued > 0 {
            let text = format!("{queued} busy: queued");
            ui.label(RichText::new(text).size(TEXT_SECONDARY).color(muted(ui)));
        }
    });
    outcome
}

fn pick(targets: &[Target], keep: impl Fn(&Target) -> bool) -> HashSet<Uuid> {
    targets.iter().filter(|t| keep(t)).map(|t| t.pane).collect()
}

/// The panes grouped under their repo's name, each with a checkbox and its state.
fn target_list(ui: &mut Ui, dialog: &mut BroadcastDialog, targets: &[Target]) {
    if targets.is_empty() {
        ui.label(RichText::new("No terminal or agent is running.").size(TEXT_SECONDARY).color(muted(ui)));
        return;
    }
    ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        let mut repo = None;
        for target in targets {
            if repo != Some(&target.repo_name) {
                repo = Some(&target.repo_name);
                section_label(ui, &target.repo_name);
            }
            ui.horizontal(|ui| {
                let on = dialog.selected.contains(&target.pane);
                if kit::check(ui, on, &target.tab_title).clicked() {
                    if on {
                        dialog.selected.remove(&target.pane);
                    } else {
                        dialog.selected.insert(target.pane);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| match target.status {
                    Some(status) if target.agent && status != AgentStatus::Idle => {
                        agent_status::pill(ui, status)
                    }
                    _ => {
                        let kind = if target.agent { "Ready" } else { "Terminal" };
                        ui.add(
                            eframe::egui::Label::new(RichText::new(kind).size(TEXT_CAPTION).color(muted(ui)))
                                .truncate(),
                        );
                    }
                });
            });
        }
    });
}
