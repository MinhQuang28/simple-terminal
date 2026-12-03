//! The find box shared by the terminal and the editor: the query with its match-case, whole-word
//! and regex switches inside the field, the result count, and previous, next and close.

use eframe::egui::{
    Align, Align2, CornerRadius, FontId, Frame, Id, Key, Layout, Modifiers, Rect, Response, Sense, Stroke,
    StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2,
};

use crate::ui::design::{RADIUS_CHIP, RADIUS_ROW, TEXT_BODY, TEXT_SECONDARY};
use crate::ui::widgets::{accent, muted};

/// How a query is matched. All off: the text as typed, ignoring case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    pub case: bool,
    pub word: bool,
    pub regex: bool,
}

/// What the user did in the box this frame.
pub struct FindBox {
    /// The query field.
    pub edit: Response,
    /// `1` for the next match, `-1` for the previous one.
    pub step: i32,
    pub close: bool,
    /// The query or a switch changed.
    pub changed: bool,
}

/// The regular expression that finds `query` under `options`.
pub fn pattern(query: &str, options: FindOptions) -> String {
    let mut pattern = if options.regex { query.to_string() } else { regex::escape(query) };
    if options.word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    if !options.case {
        pattern.insert_str(0, "(?i)");
    }
    pattern
}

const HEIGHT: f32 = 28.0;
const FIELD_WIDTH: f32 = 300.0;
const BUTTON: f32 = 26.0;
const TOGGLE: f32 = 22.0;
/// The box's width, from the field to ×, for bars that size themselves to it.
pub const WIDTH: f32 = FIELD_WIDTH + 6.0 + 3.0 * BUTTON + 2.0 + 6.0;

/// Draws the box in a row: the field with its switches, the result count (`status`, e.g.
/// "2 of 5" or "No results"), then previous, next and close.
pub fn show(ui: &mut Ui, query: &mut String, options: &mut FindOptions, status: &str) -> FindBox {
    ui.spacing_mut().item_spacing.x = 0.0;
    let id = ui.make_persistent_id("find-query");
    let (mut step, mut close) = (0, false);
    if ui.memory(|m| m.has_focus(id)) {
        // Shift first: the plain pattern would take a shifted Enter too.
        let (back, forward, escape) = ui.input_mut(|i| {
            let back = i.consume_key(Modifiers::SHIFT, Key::Enter);
            (back, i.consume_key(Modifiers::NONE, Key::Enter), i.key_pressed(Key::Escape))
        });
        step = if back { -1 } else { i32::from(forward) };
        close = escape;
    }
    let switches = [
        ("Aa", "Match case", &mut options.case),
        ("ab", "Match whole word", &mut options.word),
        (".*", "Use regular expression", &mut options.regex),
    ];
    let (edit, switched) = field(ui, FIELD_WIDTH, id, query, "Find", status, switches);
    let changed = switched || edit.changed();
    ui.add_space(6.0);
    let none = status == "No results";
    let can_step = !query.is_empty() && !none;
    if icon_button(ui, Icon::Up, "Previous match (⇧Enter)", can_step).clicked() {
        step = -1;
    }
    ui.add_space(2.0);
    if icon_button(ui, Icon::Down, "Next match (Enter)", can_step).clicked() {
        step = 1;
    }
    ui.add_space(6.0);
    close |= icon_button(ui, Icon::Close, "Close (Esc)", true).clicked();
    FindBox { edit, step, close, changed }
}

/// A search field: a magnifier, the text, then `status` (a result count, may be empty) and
/// `switches` (glyph, tooltip, value) inside on the right. Returns the text field and whether a
/// switch was flipped.
pub fn field(
    ui: &mut Ui,
    width: f32,
    id: Id,
    text: &mut String,
    hint: &str,
    status: &str,
    switches: [(&str, &str, &mut bool); 3],
) -> (Response, bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = if focused { accent(ui) } else { ui.visuals().text_color().gamma_multiply(0.22) };
    let radius = CornerRadius::same(RADIUS_ROW + 1);
    ui.painter().rect(
        rect,
        radius,
        ui.visuals().extreme_bg_color,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    magnifier(
        ui,
        pos2(rect.left() + 13.0, rect.center().y),
        if focused { ui.visuals().text_color() } else { muted(ui) },
    );

    let toggles_width = 3.0 * TOGGLE + 2.0 * 2.0;
    let toggles = Rect::from_min_size(
        pos2(rect.right() - 4.0 - toggles_width, rect.center().y - TOGGLE / 2.0),
        vec2(toggles_width, TOGGLE),
    );
    // The count sits just before the switches, red when nothing matches.
    let color = if status == "No results" { crate::ui::design::danger(ui) } else { muted(ui) };
    let count = ui.painter().layout_no_wrap(status.to_string(), FontId::proportional(TEXT_SECONDARY), color);
    let count_left = toggles.left() - 8.0 - count.size().x;
    if !status.is_empty() {
        ui.painter().galley(pos2(count_left, rect.center().y - count.size().y / 2.0), count, color);
    }
    let text_end = if status.is_empty() { toggles.left() - 4.0 } else { count_left - 8.0 };
    let text_rect = Rect::from_min_max(pos2(rect.left() + 26.0, rect.top()), pos2(text_end, rect.bottom()));
    let mut text_ui =
        ui.new_child(UiBuilder::new().max_rect(text_rect).layout(Layout::left_to_right(Align::Center)));
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(hint)
        .font(FontId::proportional(TEXT_BODY))
        .frame(Frame::NONE)
        .margin(vec2(0.0, 0.0))
        .align(Align2::LEFT_CENTER)
        .desired_width(text_rect.width());
    let edit = text_ui.add(edit);

    let mut toggles_ui =
        ui.new_child(UiBuilder::new().max_rect(toggles).layout(Layout::left_to_right(Align::Center)));
    toggles_ui.spacing_mut().item_spacing.x = 2.0;
    let mut switched = false;
    for (glyph, tip, on) in switches {
        switched |= switch(&mut toggles_ui, glyph, on, tip);
    }
    (edit, switched)
}

/// A switch inside the field: outlined and lit in the accent while on.
fn switch(ui: &mut Ui, glyph: &str, on: &mut bool, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(TOGGLE, TOGGLE), Sense::click());
    let radius = CornerRadius::same(RADIUS_CHIP + 1);
    if *on {
        let stroke = Stroke::new(1.0, accent(ui).gamma_multiply(0.8));
        ui.painter().rect(rect, radius, accent(ui).gamma_multiply(0.22), stroke, StrokeKind::Inside);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, radius, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let color = if *on { ui.visuals().strong_text_color() } else { muted(ui) };
    // ".*" sits on the baseline; lift it to the middle like the letters beside it.
    let lift = if glyph == ".*" { vec2(0.0, -2.0) } else { vec2(0.0, 0.0) };
    ui.painter().text(rect.center() + lift, Align2::CENTER_CENTER, glyph, FontId::proportional(12.0), color);
    let clicked = response.on_hover_text(hint).clicked();
    *on ^= clicked;
    clicked
}

#[derive(Clone, Copy)]
enum Icon {
    Up,
    Down,
    Close,
}

/// A square button with a drawn icon, which stays crisp at any size; dimmed when `enabled` is off.
fn icon_button(ui: &mut Ui, icon: Icon, hint: &str, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), sense);
    if enabled && response.hovered() {
        let fill = ui.visuals().widgets.hovered.weak_bg_fill;
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_ROW), fill);
    }
    let color = match (enabled, response.hovered()) {
        (false, _) => muted(ui).gamma_multiply(0.45),
        (true, true) => ui.visuals().strong_text_color(),
        (true, false) => ui.visuals().text_color(),
    };
    let stroke = Stroke::new(1.6, color);
    let c = rect.center();
    let painter = ui.painter();
    match icon {
        Icon::Up => {
            painter.line(vec![c + vec2(-4.5, 2.25), c + vec2(0.0, -2.25), c + vec2(4.5, 2.25)], stroke);
        }
        Icon::Down => {
            painter.line(vec![c + vec2(-4.5, -2.25), c + vec2(0.0, 2.25), c + vec2(4.5, -2.25)], stroke);
        }
        Icon::Close => {
            painter.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
            painter.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
        }
    }
    response.on_hover_text(hint)
}

fn magnifier(ui: &Ui, center: eframe::egui::Pos2, color: eframe::egui::Color32) {
    let stroke = Stroke::new(1.4, color);
    let lens = center + vec2(-1.0, -1.0);
    ui.painter().circle_stroke(lens, 4.5, stroke);
    ui.painter().line_segment([lens + vec2(3.3, 3.3), lens + vec2(6.3, 6.3)], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_pattern_from_the_switches() {
        let options = |case, word, regex| FindOptions { case, word, regex };
        assert_eq!(pattern("a.b", options(false, false, false)), r"(?i)a\.b");
        assert_eq!(pattern("a.b", options(true, false, true)), "a.b");
        assert_eq!(pattern("a|b", options(true, true, true)), r"\b(?:a|b)\b");
    }
}
