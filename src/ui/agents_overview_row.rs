//! One agent on the overview sheet, in columns: who and where, status and for how long, task with
//! any issues under it, model, context use.

use eframe::egui::{
    Align, Color32, CornerRadius, CursorIcon, Label, Layout, Rect, Response, RichText, Sense, Ui, UiBuilder,
    pos2, vec2,
};

use super::agent_status;
use super::agents_overview_data::AgentRow;
use super::design::{self, TEXT_CAPTION, TEXT_MICRO, TEXT_SECONDARY, selection_fill};
use super::program_icon;
use super::widgets::{muted, tag};
use crate::agent_events::AgentStatus;
use crate::agent_health::{self, Severity};

const HEIGHT: f32 = 50.0;
const PAD: f32 = 10.0;
/// Widths of the fixed columns; the task takes what is left.
const AGENT: f32 = 250.0;
const STATUS: f32 = 128.0;
const MODEL: f32 = 96.0;
const CONTEXT: f32 = 74.0;

/// The column names over the list.
pub fn header(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let names = ["AGENT", "STATUS", "TASK", "MODEL", "CONTEXT"];
    for (cell, name) in columns(rect).into_iter().zip(names) {
        let color = muted(ui);
        let font = eframe::egui::FontId::proportional(TEXT_MICRO);
        ui.painter().text(cell.left_center(), eframe::egui::Align2::LEFT_CENTER, name, font, color);
    }
}

/// What a click on one of a row's chips asks for, rather than going to the pane.
pub enum Chip {
    LastTurn,
    Brief,
    Answer { allow: bool },
}

/// The row's response, and the chip clicked in it, if any.
pub fn show(ui: &mut Ui, agent: &AgentRow) -> (Response, Option<Chip>) {
    let mut chip = None;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(design::RADIUS_ROW),
            selection_fill(ui).gamma_multiply(0.6),
        );
    }
    let [who, status, task, model, context] = columns(rect);
    cell(ui, who, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            program_icon::icon(ui, 18.0, agent.program);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                text(ui, &agent.title, TEXT_SECONDARY, ui.visuals().strong_text_color());
                text(ui, &agent.place, TEXT_CAPTION, muted(ui));
            });
        });
    });
    cell(ui, status, |ui| status_cell(ui, agent));
    cell(ui, task, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        match &agent.task {
            Some(task) => text(ui, task, TEXT_SECONDARY, ui.visuals().text_color()),
            None => text(ui, "—", TEXT_SECONDARY, muted(ui)),
        }
        if !agent.issues.is_empty()
            || agent.last_turn.is_some()
            || agent.asks_approval
            || agent.brief.is_some()
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if agent.asks_approval {
                    if tag(ui, "Allow", design::success(ui))
                        .on_hover_text("Allow once, as Enter would")
                        .clicked()
                    {
                        chip = Some(Chip::Answer { allow: true });
                    }
                    if tag(ui, "Deny", design::danger(ui)).on_hover_text("Decline, as Escape would").clicked()
                    {
                        chip = Some(Chip::Answer { allow: false });
                    }
                }
                if let Some((done, all)) = agent.brief {
                    let text = if all == 0 { "Brief".to_string() } else { format!("Brief {done}/{all}") };
                    let color = if all > 0 && done == all { design::success(ui) } else { muted(ui) };
                    if tag(ui, &text, color).on_hover_text("Goal and acceptance criteria").clicked() {
                        chip = Some(Chip::Brief);
                    }
                }
                if let Some(turn) = &agent.last_turn {
                    let last = tag(ui, &format!("Last turn: {turn}"), ui.visuals().hyperlink_color);
                    if last.on_hover_text("See the files it changed").clicked() {
                        chip = Some(Chip::LastTurn);
                    }
                }
                for issue in &agent.issues {
                    let color = match issue.severity {
                        Severity::Danger => design::danger(ui),
                        Severity::Warn => ui.visuals().warn_fg_color,
                    };
                    tag(ui, &issue.label, color).on_hover_text(&issue.detail);
                }
            });
        }
    });
    cell(ui, model, |ui| {
        let model = agent.model.as_deref().unwrap_or("—");
        text(ui, model, TEXT_CAPTION, muted(ui));
    });
    cell(ui, context, |ui| {
        if let Some(used) = agent.context {
            context_bar(ui, used);
        }
    });
    (response.on_hover_cursor(CursorIcon::PointingHand), chip)
}

/// Splits a row into its five columns, inset by the row padding.
fn columns(rect: Rect) -> [Rect; 5] {
    let inner = rect.shrink2(vec2(PAD, 0.0));
    let task = (inner.width() - AGENT - STATUS - MODEL - CONTEXT).max(120.0);
    let mut x = inner.left();
    [AGENT, STATUS, task, MODEL, CONTEXT].map(|width| {
        let cell = Rect::from_min_max(pos2(x, inner.top()), pos2(x + width - 8.0, inner.bottom()));
        x += width;
        cell
    })
}

/// A table cell: its contents stacked and clipped to `rect`.
pub(super) fn cell(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui)) {
    let builder =
        UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min).with_main_align(Align::Center));
    let mut child = ui.new_child(builder);
    child.spacing_mut().item_spacing.y = 3.0;
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child);
}

/// One line of text, cut to fit.
pub(super) fn text(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.add(Label::new(RichText::new(text).size(size).color(color)).truncate().selectable(false));
}

fn status_cell(ui: &mut Ui, agent: &AgentRow) {
    ui.spacing_mut().item_spacing.y = 3.0;
    match agent.status {
        Some(AgentStatus::Idle) | None if agent.started => text(ui, "Idle", TEXT_SECONDARY, muted(ui)),
        Some(status) => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                agent_status::pill(ui, status);
                // Done is only a dot in the sidebar; here it gets its word too.
                if status == AgentStatus::Done {
                    text(ui, status.label(), TEXT_SECONDARY, agent_status::color(ui, status));
                }
            });
            let since = format!("for {}", agent_health::duration(agent.in_status));
            text(ui, &since, TEXT_CAPTION, muted(ui));
        }
        None => text(ui, "Not started", TEXT_SECONDARY, muted(ui)),
    }
}

/// A short bar filled to `used` percent, with the number beside it.
fn context_bar(ui: &mut Ui, used: f64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(30.0, 5.0), Sense::hover());
        let color = match used {
            90.0.. => design::danger(ui),
            80.0.. => ui.visuals().warn_fg_color,
            _ => design::success(ui),
        };
        ui.painter().rect_filled(rect, 2.5, ui.visuals().text_color().gamma_multiply(0.12));
        let filled = Rect::from_min_size(
            rect.min,
            vec2(rect.width() * (used as f32 / 100.0).clamp(0.0, 1.0), rect.height()),
        );
        ui.painter().rect_filled(filled, 2.5, color);
        text(ui, &format!("{used:.0}%"), TEXT_CAPTION, muted(ui));
    });
}
