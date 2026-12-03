//! One command's keys on the Keyboard page: a chip per key with × to remove it, a + chip to
//! record another, and Reset once it differs from the default.

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, KeyboardShortcut, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    vec2,
};

use super::keyboard::Change;
use crate::keymap::Keymap;
use crate::keymap_hint;
use crate::ui::design::{RADIUS_ROW, TEXT_BODY, TEXT_SECONDARY, focus_ring, selection_fill};
use crate::ui::widgets::{muted, text_button};

const CHIP_HEIGHT: f32 = 26.0;
const CHIP_PADDING: f32 = 10.0;
/// Room for the × at a chip's right end.
const REMOVE_WIDTH: f32 = 18.0;

/// What the user did with the row's controls.
pub enum RowEvent {
    Change(Change),
    /// + was clicked: record a key for the command.
    Record,
    /// The waiting chip was clicked: stop recording.
    Cancel,
}

/// The row's controls, laid out from the right (+, the keys, Reset); `waiting` while it records.
pub fn controls(ui: &mut Ui, keymap: &Keymap, command: &str, waiting: bool) -> Option<RowEvent> {
    ui.spacing_mut().item_spacing.x = 6.0;
    let mut event = None;
    if waiting {
        let lit = chip(ui, "Press keys…", ChipStyle::Waiting).on_hover_text("Esc to cancel");
        if lit.clicked() {
            event = Some(RowEvent::Cancel);
        }
    } else {
        let tip = if keymap.bindings(command).is_empty() { "Add a key" } else { "Add another key" };
        if chip(ui, "+", ChipStyle::Add).on_hover_text(tip).clicked() {
            event = Some(RowEvent::Record);
        }
    }
    let keys = keymap.bindings(command);
    if keys.is_empty() && !waiting {
        chip(ui, "Not set", ChipStyle::Empty);
    }
    // Right to left, so the first key ends up leftmost as in the menus.
    for key in keys.iter().rev() {
        if let Some(removed) = key_chip(ui, key) {
            event = Some(RowEvent::Change(Change::RemoveOne(removed)));
        }
    }
    if !keymap.is_default(command) && text_button(ui, "Reset", TEXT_SECONDARY).clicked() {
        event = Some(RowEvent::Change(Change::Reset));
    }
    event
}

#[derive(Clone, Copy, PartialEq)]
enum ChipStyle {
    Key,
    Add,
    Waiting,
    Empty,
}

/// A key's chip with × at its end; returns the key when × was clicked.
fn key_chip(ui: &mut Ui, key: &KeyboardShortcut) -> Option<KeyboardShortcut> {
    let text = keymap_hint::format(key);
    let response = chip(ui, &text, ChipStyle::Key);
    let remove = Rect::from_min_max(
        response.rect.right_top() - vec2(REMOVE_WIDTH + 4.0, 0.0),
        response.rect.right_bottom(),
    );
    let id = response.id.with("remove");
    let hit = ui.interact(remove, id, Sense::click()).on_hover_text("Remove this key");
    let color = if hit.hovered() { crate::ui::design::danger(ui) } else { muted(ui) };
    ui.painter().text(
        remove.center() - vec2(2.0, 0.0),
        Align2::CENTER_CENTER,
        "×",
        FontId::proportional(14.0),
        color,
    );
    hit.clicked().then_some(*key)
}

fn chip(ui: &mut Ui, text: &str, style: ChipStyle) -> Response {
    let visuals = ui.visuals();
    let color = match style {
        ChipStyle::Waiting => visuals.strong_text_color(),
        ChipStyle::Key => visuals.text_color(),
        ChipStyle::Add | ChipStyle::Empty => muted(ui),
    };
    let font = FontId::proportional(if style == ChipStyle::Add { 15.0 } else { TEXT_BODY });
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let extra = if style == ChipStyle::Key { REMOVE_WIDTH } else { 0.0 };
    let width = (galley.size().x + 2.0 * CHIP_PADDING + extra).max(CHIP_HEIGHT);
    let sense = if style == ChipStyle::Empty { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, CHIP_HEIGHT), sense);
    let radius = CornerRadius::same(RADIUS_ROW);
    let (fill, outline) = match style {
        ChipStyle::Waiting => (selection_fill(ui), ui.visuals().selection.stroke.color),
        _ if response.hovered() && style != ChipStyle::Empty => {
            (ui.visuals().widgets.hovered.weak_bg_fill, muted(ui).gamma_multiply(0.8))
        }
        ChipStyle::Empty => (Color32::TRANSPARENT, muted(ui).gamma_multiply(0.35)),
        _ => (Color32::TRANSPARENT, muted(ui).gamma_multiply(0.6)),
    };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0, outline), StrokeKind::Inside);
    let text_left = rect.left() + (rect.width() - extra - galley.size().x) / 2.0;
    let pos = eframe::egui::pos2(text_left, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
    focus_ring(ui, &response, RADIUS_ROW);
    response
}
