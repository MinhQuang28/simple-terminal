//! The status bar's model label for the active Claude Code pane, and the popup it opens to
//! switch that session to another model or effort level.

use eframe::egui::{Align2, FontId, Label, RectAlign, RichText, ScrollArea, Sense, Ui, vec2};

use super::Action;
use super::claude_icon;
use super::context_menu::{caption, divider};
use super::design::{self, RADIUS_ROW, TEXT_BODY, TEXT_SECONDARY};
use super::widgets::{muted, text_button};
use crate::claude_models::ModelOption;

const WIDTH: f32 = 300.0;
const ROW_HEIGHT: f32 = 30.0;

/// Draws `current`, the model answering in the active pane, and its `effort` as a button that lists
/// `models` and the levels that model takes.
pub fn show(
    ui: &mut Ui,
    current: &str,
    effort: Option<&str>,
    models: &[ModelOption],
    actions: &mut Vec<Action>,
) {
    let label = match effort {
        Some(effort) => format!("✦ {current} · {}", level_name(effort)),
        None => format!("✦ {current}"),
    };
    let button = text_button(ui, &label, TEXT_SECONDARY).on_hover_text("Switch model or effort");
    design::menu(ui, &button, WIDTH, RectAlign::TOP_START, |ui| {
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.add_space(10.0);
            claude_icon::icon(ui, 14.0);
            let title = RichText::new("Claude models").size(TEXT_SECONDARY).strong().color(muted(ui));
            ui.add(Label::new(title).selectable(false));
        });
        if models.is_empty() {
            let waiting = RichText::new("Asking Claude for its models…").size(TEXT_SECONDARY);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(waiting.color(muted(ui)));
            });
        }
        ScrollArea::vertical().max_height(ROW_HEIGHT * 9.5).show(ui, |ui| {
            for model in models {
                if row(ui, &model.name, model.name == current) {
                    actions.push(Action::SetAgentModel(model.value.clone()));
                    ui.close();
                }
            }
        });
        let efforts = models.iter().find(|m| m.name == current).map_or(&[][..], |m| &m.efforts);
        if !efforts.is_empty() {
            divider(ui);
            caption(ui, "Effort");
            effort_switch(ui, efforts, effort, actions);
        }
    });
}

/// The levels side by side, from quick answers to the longest thinking.
fn effort_switch(ui: &mut Ui, levels: &[String], current: Option<&str>, actions: &mut Vec<Action>) {
    let names: Vec<String> = levels.iter().map(|level| level_name(level)).collect();
    let options: Vec<_> = names.iter().map(|name| (name.as_str(), None)).collect();
    // One that isn't listed leaves none raised.
    let selected = levels.iter().position(|l| Some(l.as_str()) == current).unwrap_or(usize::MAX);
    if let Some(picked) = design::segmented(ui, &options, selected) {
        actions.push(Action::SetAgentEffort(levels[picked].clone()));
        ui.close();
    }
}

/// "High" for `high`, "XHigh" for `xhigh`.
fn level_name(level: &str) -> String {
    if level == "xhigh" {
        return "XHigh".into();
    }
    let mut chars = level.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A model's row, with a check mark on the one in use; returns whether it was clicked.
fn row(ui: &mut Ui, name: &str, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, RADIUS_ROW, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let color = if selected { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let font = FontId::proportional(TEXT_BODY);
    ui.painter().text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, font.clone(), color);
    if selected {
        ui.painter().text(rect.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, "✓", font, color);
    }
    response.clicked()
}
