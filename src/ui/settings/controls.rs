use eframe::egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Visuals, pos2, vec2,
};

use super::index;
use crate::ui::design::{
    self, RADIUS_SURFACE, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, TEXT_TITLE, space,
};
use crate::ui::widgets::muted;

/// Space above each section's caption.
const SECTION_GAP: f32 = 28.0;
/// Space above and below each row's content.
const ROW_PADDING_Y: f32 = 16.0;
const CARD_PADDING_X: i8 = 18;
const TEXT_ROW: f32 = 14.0;
/// Least height a row leaves its control.
const CONTROL_HEIGHT: f32 = 26.0;
/// Part of a row's width kept for its control, and for a switch.
const CONTROL_SHARE: f32 = 0.45;
const SWITCH_SHARE: f32 = 0.15;
const BUTTON_HEIGHT: f32 = 30.0;
const BUTTON_MIN_WIDTH: f32 = 64.0;
const BUTTON_PADDING_X: f32 = 13.0;
const BUTTON_RADIUS: u8 = 8;

/// Uppercase caption above a card, e.g. "THEME".
pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(SECTION_GAP);
    index::section(ui, text);
    caption(ui, text);
}

/// The caption alone, for a group within a section.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(space::XS);
        let text = RichText::new(text.to_uppercase()).font(design::medium(TEXT_CAPTION));
        ui.label(text.color(muted(ui)));
    });
    ui.add_space(space::S);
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
        index::row(ui, title);
        ui.add_space(ROW_PADDING_Y);
        let full = ui.available_width();
        // A control wider than its share, in a narrow window, takes the rest from the text.
        let width_id = ui.next_auto_id().with("control-width");
        let control_width: f32 = ui.data(|d| d.get_temp(width_id)).unwrap_or_default();
        let text_width = (full * (1.0 - control_share)).min(full - control_width - space::L).max(0.0);
        let left = ui.cursor().left();
        let text = ui.allocate_ui_with_layout(vec2(text_width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = if description.is_empty() { 0.0 } else { space::XS };
            // A title alone still leaves its control the height it needs.
            if description.is_empty() {
                ui.add_space((CONTROL_HEIGHT - TEXT_TITLE * 1.3).max(0.0) / 2.0);
            }
            let title = RichText::new(title).font(design::medium(TEXT_ROW));
            ui.label(title.color(ui.visuals().strong_text_color()));
            if description.is_empty() {
                ui.add_space((CONTROL_HEIGHT - TEXT_TITLE * 1.3).max(0.0) / 2.0);
            } else {
                let color = if warning { design::danger(ui) } else { muted(ui) };
                ui.label(RichText::new(description).size(TEXT_SECONDARY).color(color));
            }
        });
        // The control sits level with the middle of the text, however many lines that takes.
        let rows = text.response.rect;
        let height = rows.height().max(CONTROL_HEIGHT);
        let room = Rect::from_min_max(
            pos2(left + text_width + space::L, rows.center().y - height / 2.0),
            pos2(left + full, rows.center().y + height / 2.0),
        );
        let layout = Layout::right_to_left(Align::Center);
        let mut control_ui = ui.new_child(UiBuilder::new().max_rect(room).layout(layout));
        control(&mut control_ui);
        let width = control_ui.min_rect().width();
        ui.data_mut(|d| d.insert_temp(width_id, width));
        if width > control_width.max(room.width()) + 0.5 {
            ui.ctx().request_discard("a settings row's control needs more room");
        }
        ui.add_space(ROW_PADDING_Y);
    }

    /// Free-form content spanning the card's width.
    pub fn block(&mut self, add_contents: impl FnOnce(&mut Ui)) {
        self.separator();
        self.ui.add_space(ROW_PADDING_Y);
        add_contents(self.ui);
        self.ui.add_space(ROW_PADDING_Y);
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
    group(ui, card_fill(ui), Stroke::NONE, add_rows);
}

/// A [`card`] on a card, set apart by an outline.
pub fn inner_card(ui: &mut Ui, add_rows: impl FnOnce(&mut Card<'_>)) {
    group(ui, page_fill(ui.visuals()), Stroke::new(1.0, border(ui)), add_rows);
}

fn group(ui: &mut Ui, fill: Color32, stroke: Stroke, add_rows: impl FnOnce(&mut Card<'_>)) {
    let inner_width = ui.available_width() - 2.0 * f32::from(CARD_PADDING_X) - 2.0 * stroke.width;
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(Margin::symmetric(CARD_PADDING_X, 0))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            add_rows(&mut Card { ui, rows: 0 });
        });
}

/// Behind the cards: the theme's background, a touch darker in a light theme so white ones show.
pub fn page_fill(visuals: &Visuals) -> Color32 {
    let background = visuals.extreme_bg_color;
    if visuals.dark_mode { background } else { background.lerp_to_gamma(Color32::BLACK, 0.015) }
}

pub fn card_fill(ui: &Ui) -> Color32 {
    let background = ui.visuals().extreme_bg_color;
    background.lerp_to_gamma(Color32::WHITE, if ui.visuals().dark_mode { 0.045 } else { 0.65 })
}

pub fn border(ui: &Ui) -> Color32 {
    ui.visuals().text_color().gamma_multiply(0.12)
}

/// Buttons side by side where exactly one is picked, like "Block  Bar  Underline". Each is as wide
/// as its label needs and drawn in place, so hovering, pressing or picking one moves nothing.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let widths: Vec<f32> = options.iter().map(|(_, label)| button_width(ui, label)).collect();
    let total = widths.iter().sum::<f32>() + space::S * options.len().saturating_sub(1) as f32;
    let size = vec2(total, BUTTON_HEIGHT);
    // Taken before the group is placed: unique among the groups in `ui`, and the same each frame.
    let id = ui.next_auto_id();
    // Bounded first: in a row's right-to-left layout a bare allocation takes the row's height.
    let group = ui
        .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.allocate_exact_size(size, Sense::hover()).0
        })
        .inner;
    let mut changed = false;
    let mut x = group.left();
    for (index, (&(option, label), width)) in options.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, group.top()), vec2(width, BUTTON_HEIGHT));
        x += width + space::S;
        let response = ui.interact(rect, id.with(index), Sense::click());
        if response.clicked() && *value != option {
            *value = option;
            changed = true;
        }
        paint_button(ui, &response, label, *value == option);
    }
    changed
}

/// An outlined button for something a row does, such as "Reset".
pub fn action(ui: &mut Ui, label: &str) -> Response {
    let size = vec2(button_width(ui, label), BUTTON_HEIGHT);
    let (_, response) = ui.allocate_exact_size(size, Sense::click());
    paint_button(ui, &response, label, false);
    response
}

fn button_width(ui: &Ui, label: &str) -> f32 {
    let font = design::medium(TEXT_BODY);
    let text = ui.painter().layout_no_wrap(label.into(), font, Color32::WHITE);
    (text.size().x + 2.0 * BUTTON_PADDING_X).max(BUTTON_MIN_WIDTH).ceil()
}

fn paint_button(ui: &Ui, response: &Response, label: &str, picked: bool) {
    let ink = ui.visuals().text_color();
    let (fill, outline, color) = if picked {
        (ink.gamma_multiply(0.09), ink.gamma_multiply(0.85), ui.visuals().strong_text_color())
    } else if response.hovered() {
        (ink.gamma_multiply(0.05), border(ui).gamma_multiply(1.8), ink)
    } else {
        (Color32::TRANSPARENT, border(ui).gamma_multiply(1.2), ink)
    };
    let radius = CornerRadius::same(BUTTON_RADIUS);
    ui.painter().rect(response.rect, radius, fill, Stroke::new(1.0, outline), StrokeKind::Inside);
    let center = response.rect.center();
    ui.painter().text(center, Align2::CENTER_CENTER, label, design::medium(TEXT_BODY), color);
    design::focus_ring(ui, response, BUTTON_RADIUS);
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

/// An on/off switch, in ink when on.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let ink = ui.visuals().strong_text_color().lerp_to_gamma(card_fill(ui), 0.15);
    let fill = ui.visuals().text_color().gamma_multiply(0.18).lerp_to_gamma(ink, t);
    let knob = Color32::WHITE.lerp_to_gamma(card_fill(ui), t);
    ui.painter().rect_filled(rect, CornerRadius::same(11), fill);
    let x = eframe::egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.5, knob);
    design::focus_ring(ui, &response, 11);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
