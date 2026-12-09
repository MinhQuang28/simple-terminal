//! Agents waiting for permission, shown in a warm card at the top of the notifications: where,
//! what each asks, and Allow, Deny or Show without switching to its pane.

use eframe::egui::{CornerRadius, Frame, Label, Margin, RichText, Sense, Stroke, Ui};

use super::Action;
use super::design::{self, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY};
use super::dialog_kit::{Tone, button};
use super::spinner::blocked_color;
use super::widgets::{AGENT, right_aligned};
use crate::inbox::Source;
use crate::model::AppState;
use crate::session_pool::SessionPool;

/// Agents currently waiting for permission, with where they are and what they ask.
pub struct Approval {
    source: Source,
    title: String,
    request: String,
}

pub fn pending(state: &AppState, pool: &SessionPool) -> Vec<Approval> {
    let mut out = Vec::new();
    for repo in state.projects.iter().flat_map(|p| &p.repos) {
        for tab in &repo.tabs {
            for pane in &tab.panes {
                let Some(request) = pool.get(pane.id).and_then(|s| s.approval_request()) else { continue };
                out.push(Approval {
                    source: Source { repo: repo.id, tab: tab.id, pane: pane.id },
                    title: format!("{} · {}", repo.name, tab.title),
                    request: request.to_string(),
                });
            }
        }
    }
    out
}

/// Agents waiting for permission, in a warm card at the top: where, what it asks, and Allow,
/// Deny or Show without switching to its pane.
pub fn section(ui: &mut Ui, approvals: &[Approval], actions: &mut Vec<Action>) {
    if approvals.is_empty() {
        return;
    }
    let warm = blocked_color(ui);
    Frame::new()
        .fill(warm.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0, warm.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(design::space::M as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = design::space::S;
            let heading = format!("WAITING FOR APPROVAL · {}", approvals.len());
            ui.label(RichText::new(heading).size(TEXT_CAPTION).strong().color(warm));
            for (index, approval) in approvals.iter().enumerate() {
                if index > 0 {
                    design::divider(ui);
                }
                ui.push_id(approval.source.pane, |ui| approval_row(ui, approval, actions));
            }
        });
}

fn approval_row(ui: &mut Ui, approval: &Approval, actions: &mut Vec<Action>) {
    let Source { repo, tab, pane } = approval.source;
    let title = Label::new(RichText::new(&approval.title).size(TEXT_BODY).strong()).sense(Sense::click());
    if ui.add(title.truncate().selectable(false)).on_hover_text("Go to the agent").clicked() {
        actions.push(Action::SelectTab { repo, tab });
        ui.close();
    }
    Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let request = RichText::new(&approval.request).monospace().size(TEXT_SECONDARY).color(AGENT);
            ui.add(Label::new(request).truncate());
        });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = design::space::S;
        right_aligned(ui, |ui| {
            if button(ui, "Allow", Tone::Primary).on_hover_text("Allow once, as Enter would").clicked() {
                actions.push(Action::AnswerApproval { pane, allow: true });
            }
            if button(ui, "Deny", Tone::Secondary).clicked() {
                actions.push(Action::AnswerApproval { pane, allow: false });
            }
            if button(ui, "Show", Tone::Secondary).on_hover_text("See the whole question").clicked() {
                actions.push(Action::Peek(pane));
                ui.close();
            }
        });
    });
}
