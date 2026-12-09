//! The queue of one agent: the prompts waiting their turn, each with ↑ ↓ and ×, and a field to
//! add one. Enter sends it straight away when the agent is free, else puts it at the back.

use eframe::egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use uuid::Uuid;

use super::design::{TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, danger, hairline};
use super::dialog_kit::{self as kit, Tone};
use super::widgets::{glyph_button, muted, text_button};
use crate::agent_events::AgentStatus;
use crate::prompt_queue;

/// The dialog's own state; the queue itself lives on the pane.
pub struct QueueDialog {
    pub pane: Uuid,
    pub draft: String,
}

/// The pane the dialog edits, as the app finds it this frame.
pub struct QueueView<'a> {
    pub title: &'a str,
    pub status: Option<AgentStatus>,
    pub queue: &'a mut Vec<String>,
}

#[derive(Default)]
pub struct QueueOutcome {
    pub close: bool,
    /// A prompt to send now or queue, as `prompt_queue::submit` decides.
    pub submit: Option<String>,
    /// The queue was reordered or trimmed.
    pub edited: bool,
}

pub fn show(ui: &mut Ui, dialog: &mut QueueDialog, view: QueueView<'_>) -> QueueOutcome {
    let mut outcome = QueueOutcome::default();
    let QueueView { title, status, queue } = view;
    kit::title(ui, "Queue prompts");
    let state = status.map(AgentStatus::label).unwrap_or("Not started");
    kit::description(
        ui,
        &format!("{title} · {state}. Each prompt is sent when the agent finishes the one before."),
    );
    if prompt_queue::paused(queue, status) {
        ui.label(
            RichText::new("Paused: the agent is waiting for you. The queue moves on once it finishes.")
                .size(TEXT_SECONDARY)
                .color(danger(ui)),
        );
    }
    if !queue.is_empty() {
        outcome.edited = queued_list(ui, queue);
    }
    let ahead = !queue.is_empty() || !prompt_queue::can_send_now(status);
    let hint = if ahead { "Next prompt…" } else { "Prompt to send now…" };
    let (field, entered) = kit::prompt_area(ui, &mut dialog.draft, hint, 3);
    kit::focus_initially(ui, &field);
    ui.label(RichText::new("Enter to add · ⇧Enter for a new line").size(TEXT_CAPTION).color(muted(ui)));
    kit::actions_row(ui, |ui| {
        let label = if ahead { "Add to queue" } else { "Send now" };
        let ready = !dialog.draft.trim().is_empty();
        // Dimmed and inert until there is a prompt.
        let clicked = ui.add_enabled_ui(ready, |ui| kit::button(ui, label, Tone::Primary).clicked()).inner;
        if (clicked || entered) && ready {
            outcome.submit = Some(std::mem::take(&mut dialog.draft).trim().to_string());
        }
        outcome.close = kit::button(ui, "Close", Tone::Secondary).clicked();
        if !queue.is_empty() && text_button(ui, "Clear queue", TEXT_SECONDARY).clicked() {
            queue.clear();
            outcome.edited = true;
        }
    });
    outcome
}

/// The queued prompts in sending order; returns whether one was moved or removed.
fn queued_list(ui: &mut Ui, queue: &mut Vec<String>) -> bool {
    let mut edit: Option<(usize, i32)> = None;
    Frame::new()
        .stroke(Stroke::new(1.0, hairline(ui)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .fill(Color32::TRANSPARENT)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let last = queue.len() - 1;
            for (index, prompt) in queue.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}", index + 1)).size(TEXT_CAPTION).color(muted(ui)));
                    let line = prompt.lines().next().unwrap_or_default();
                    let more = if prompt.lines().nth(1).is_some() { " …" } else { "" };
                    ui.add(
                        eframe::egui::Label::new(RichText::new(format!("{line}{more}")).size(TEXT_BODY))
                            .truncate(),
                    )
                    .on_hover_text(prompt);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glyph_button(ui, "×").on_hover_text("Remove").clicked() {
                            edit = Some((index, 0));
                        }
                        if index < last && glyph_button(ui, "↓").on_hover_text("Send later").clicked() {
                            edit = Some((index, 1));
                        }
                        if index > 0 && glyph_button(ui, "↑").on_hover_text("Send sooner").clicked() {
                            edit = Some((index, -1));
                        }
                    });
                });
            }
        });
    match edit {
        Some((index, 0)) => {
            queue.remove(index);
            true
        }
        Some((index, step)) => {
            queue.swap(index, (index as i32 + step) as usize);
            true
        }
        None => false,
    }
}
