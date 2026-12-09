//! Editing an agent's task brief: the goal, then acceptance criteria to tick off; saved with the
//! pane, and sent to the agent as a prompt if asked.

use eframe::egui::{Align, Color32, CornerRadius, Frame, Key, Layout, Margin, RichText, Stroke, Ui};
use uuid::Uuid;

use super::design::{TEXT_CAPTION, hairline, section_label};
use super::dialog_kit::{self as kit, Tone};
use super::widgets::{glyph_button, muted};
use crate::task_brief::{Brief, Criterion};

pub struct BriefDialog {
    pub pane: Uuid,
    /// The copy being edited; the pane's own changes only on save.
    pub brief: Brief,
    /// The pane's brief when the copy was taken: when it changes meanwhile (the agent ticked a
    /// criterion through `repodeck brief`), the copy takes it up.
    pub seen: Option<Brief>,
    pub draft: String,
}

#[derive(Default)]
pub struct BriefOutcome {
    pub close: bool,
    pub save: bool,
    /// Also send the brief to the agent (now, or queued if it is busy).
    pub send: bool,
}

/// `place` names the agent, e.g. "api · Claude · Working".
pub fn show(ui: &mut Ui, dialog: &mut BriefDialog, place: &str) -> BriefOutcome {
    let mut outcome = BriefOutcome::default();
    kit::title(ui, "Task brief");
    kit::description(ui, &format!("{place}. What the task is for and how to tell it is done."));
    section_label(ui, "Goal");
    let goal = kit::field(ui, &mut dialog.brief.goal, "e.g. Rate-limit the login API", false);
    kit::focus_initially(ui, &goal);
    let (done, all) = dialog.brief.progress();
    let heading = if all == 0 {
        "Acceptance criteria".to_string()
    } else {
        format!("Acceptance criteria · {done}/{all}")
    };
    section_label(ui, &heading);
    if !dialog.brief.criteria.is_empty() {
        criteria_list(ui, &mut dialog.brief.criteria);
    }
    let field = kit::field(ui, &mut dialog.draft, "Add a criterion, Enter to add", false);
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if entered && !dialog.draft.trim().is_empty() {
        let text = std::mem::take(&mut dialog.draft).trim().to_string();
        dialog.brief.criteria.push(Criterion { text, done: false });
        field.request_focus();
    }
    ui.label(
        RichText::new("Tick criteria as they are met; the agent is asked to report on each.")
            .size(TEXT_CAPTION)
            .color(muted(ui)),
    );
    kit::actions_row(ui, |ui| {
        let ready = !dialog.brief.is_empty();
        // Dimmed and inert until the brief has something to send.
        let send = ui.add_enabled_ui(ready, |ui| kit::button(ui, "Save and send to agent", Tone::Primary));
        if send.inner.clicked() && ready {
            (outcome.save, outcome.send) = (true, true);
        }
        outcome.save |= kit::button(ui, "Save", Tone::Secondary).clicked();
        outcome.close = kit::button(ui, "Cancel", Tone::Secondary).clicked();
    });
    outcome.close |= outcome.save;
    outcome
}

/// The criteria with a tick box and ×, in a hairline frame.
fn criteria_list(ui: &mut Ui, criteria: &mut Vec<Criterion>) {
    let mut remove = None;
    Frame::new()
        .stroke(Stroke::new(1.0, hairline(ui)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 4))
        .fill(Color32::TRANSPARENT)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (index, criterion) in criteria.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // Long criteria are cut so the × keeps its place; the full text is in the tooltip.
                    let short: String = criterion.text.chars().take(64).collect();
                    let label =
                        if short.len() < criterion.text.len() { format!("{short}…") } else { short };
                    if kit::check(ui, criterion.done, &label).on_hover_text(&criterion.text).clicked() {
                        criterion.done = !criterion.done;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glyph_button(ui, "×").on_hover_text("Remove").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
        });
    if let Some(index) = remove {
        criteria.remove(index);
    }
}
