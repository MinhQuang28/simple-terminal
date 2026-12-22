use eframe::egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, TextStyle, Ui, pos2, vec2,
};

use crate::ui::design::{RADIUS_ROW, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY};
use crate::ui::widgets::muted;

/// Space above and below each row's content.
const ROW_PADDING_Y: f32 = 10.0;
/// Height of the band a row's title shares with its control, so a switch, a field or a segmented
/// group all sit level with the title's line whatever the description below does.
const CONTROL_BAND: f32 = 32.0;
/// Part of a row's width kept for its control, and for a switch.
const CONTROL_SHARE: f32 = 0.45;
const SWITCH_SHARE: f32 = 0.15;
const SEGMENT_WIDTH: f32 = 64.0;
const SEGMENT_HEIGHT: f32 = 26.0;
/// Space between a segment's label and its edges.
const SEGMENT_PADDING_X: f32 = 12.0;
/// Space between the group's outline and its segments.
const SEGMENT_INSET: f32 = 3.0;
const SEGMENT_GAP: f32 = 2.0;
const CARD_PADDING_X: i8 = 20;

/// Uppercase caption above a card, e.g. "THEME".
pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(22.0);
    ui.label(RichText::new(text.to_uppercase()).size(TEXT_CAPTION).strong().color(muted(ui)));
    ui.add_space(8.0);
}

/// A rounded group of settings rows separated by hairlines.
pub struct Card<'a> {
    ui: &'a mut Ui,
    rows: usize,
}

impl Card<'_> {
    /// A row with a title and description on the left and `control` on the right.
    pub fn row(&mut self, title: &str, description: &str, control: impl FnOnce(&mut Ui)) {
        self.row_with(title, description, false, CONTROL_SHARE, control);
    }

    /// A row switching `on`; a switch being small, the description gets nearly the whole width.
    pub fn switch(&mut self, title: &str, description: &str, on: &mut bool) {
        self.row_with(title, description, false, SWITCH_SHARE, |ui| {
            toggle(ui, on);
        });
    }

    /// [`Card::row`] whose description is a warning, in the theme's red.
    pub fn row_warning(&mut self, title: &str, warning: &str, control: impl FnOnce(&mut Ui)) {
        self.row_with(title, warning, true, CONTROL_SHARE, control);
    }

    fn row_with(
        &mut self,
        title: &str,
        description: &str,
        warning: bool,
        control_share: f32,
        control: impl FnOnce(&mut Ui),
    ) {
        self.separator();
        let ui = &mut *self.ui;
        ui.add_space(ROW_PADDING_Y);
        ui.horizontal_top(|ui| {
            let text_width = (ui.available_width() * (1.0 - control_share)).max(220.0);
            ui.allocate_ui_with_layout(vec2(text_width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.allocate_ui_with_layout(
                    vec2(text_width, CONTROL_BAND),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(title).size(TEXT_BODY).color(ui.visuals().strong_text_color()),
                        );
                    },
                );
                if !description.is_empty() {
                    let color = if warning { crate::ui::design::danger(ui) } else { muted(ui) };
                    ui.label(RichText::new(description).size(TEXT_SECONDARY).color(color));
                }
            });
            let control_width = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(control_width, CONTROL_BAND),
                Layout::right_to_left(Align::Center),
                control,
            );
        });
        ui.add_space(ROW_PADDING_Y);
    }

    /// Free-form content spanning the card's width.
    pub fn block(&mut self, add_contents: impl FnOnce(&mut Ui)) {
        self.separator();
        self.ui.add_space(14.0);
        add_contents(self.ui);
        self.ui.add_space(14.0);
    }

    fn separator(&mut self) {
        if self.rows > 0 {
            let full = self.ui.max_rect().expand2(vec2(f32::from(CARD_PADDING_X), 0.0));
            let y = self.ui.cursor().top();
            let stroke = Stroke::new(1.0, border(self.ui));
            self.ui.painter().hline(full.x_range(), y, stroke);
        }
        self.rows += 1;
    }
}

pub fn card(ui: &mut Ui, add_rows: impl FnOnce(&mut Card<'_>)) {
    let visuals = ui.visuals();
    let fill = visuals.extreme_bg_color.lerp_to_gamma(visuals.text_color(), 0.035);
    let inner_width = ui.available_width() - 2.0 * f32::from(CARD_PADDING_X) - 2.0;
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border(ui)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(CARD_PADDING_X, 0))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            add_rows(&mut Card { ui, rows: 0 });
        });
}

fn border(ui: &Ui) -> Color32 {
    ui.visuals().text_color().gamma_multiply(0.12)
}

/// Joined buttons where exactly one option is selected, like "Block | Bar | Underline". Each
/// segment is as wide as its label needs (at least [`SEGMENT_WIDTH`]) and drawn in place, so
/// hovering, pressing or picking one never changes the group's size or moves anything.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let font = TextStyle::Button.resolve(ui.style());
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            let text = ui.painter().layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE);
            (text.size().x + 2.0 * SEGMENT_PADDING_X).max(SEGMENT_WIDTH).ceil()
        })
        .collect();
    let inner = widths.iter().sum::<f32>() + SEGMENT_GAP * options.len().saturating_sub(1) as f32;
    let size = vec2(inner + 2.0 * SEGMENT_INSET, SEGMENT_HEIGHT + 2.0 * SEGMENT_INSET);
    // Taken before the group is placed: unique among the groups in `ui`, and the same each frame.
    let id = ui.next_auto_id();
    // Bounded first: in a row's right-to-left layout a bare allocation takes the row's height.
    let group = ui
        .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.allocate_exact_size(size, Sense::hover()).0
        })
        .inner;
    if !ui.is_rect_visible(group) {
        return false;
    }
    let stroke = Stroke::new(1.0, border(ui));
    ui.painter().rect_stroke(group, CornerRadius::same(RADIUS_ROW), stroke, StrokeKind::Inside);

    let mut changed = false;
    let mut x = group.left() + SEGMENT_INSET;
    for (index, (&(option, label), width)) in options.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, group.top() + SEGMENT_INSET), vec2(width, SEGMENT_HEIGHT));
        x += width + SEGMENT_GAP;
        let response =
            ui.interact(rect, id.with(index), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let selected = *value == option;
        if response.clicked() && !selected {
            *value = option;
            changed = true;
        }
        let selected = *value == option;
        let visuals = ui.visuals();
        let (fill, color) = if selected {
            (visuals.selection.bg_fill, visuals.strong_text_color())
        } else if response.hovered() {
            (visuals.widgets.hovered.weak_bg_fill, visuals.text_color())
        } else {
            (Color32::TRANSPARENT, muted(ui))
        };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font.clone(), color);
    }
    changed
}

/// An iOS-style on/off switch.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let size = vec2(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let off_fill = ui.visuals().text_color().gamma_multiply(0.18);
    let fill = off_fill.lerp_to_gamma(ui.visuals().hyperlink_color, t);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    let x = eframe::egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    painter.circle_filled(eframe::egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    response
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
