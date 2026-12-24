//! The one action button every surface uses: a pill, filled flat by its tone, with no outline.
//! Dialog footers, popup headers, banners and empty states all draw their actions with it.

use std::sync::Arc;

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, FontId, Galley, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};

use super::design::{self, TEXT_BODY, space};
use super::widgets::accent;

/// Height of an action button; the corners are half of it, so every button is a pill.
pub const BUTTON_HEIGHT: f32 = 30.0;
/// Space between the label and each end of the pill.
const PADDING_X: f32 = space::L;
/// Short labels such as "OK" still get a comfortable target.
const MIN_WIDTH: f32 = 72.0;
const DESTRUCTIVE: Color32 = Color32::from_rgb(0xd9, 0x4b, 0x45);

/// How an action button is filled.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The accent-filled default action.
    Primary,
    /// A soft neutral fill, for alternatives such as "Cancel" or "Don't save".
    Secondary,
    /// Red-filled, for actions that delete something.
    Destructive,
}

/// How wide [`button`] draws `label`.
pub fn button_width(ui: &Ui, label: &str) -> f32 {
    width_of(&lay_out(ui, label, Color32::PLACEHOLDER))
}

fn lay_out(ui: &Ui, label: &str, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(TEXT_BODY), color)
}

fn width_of(label: &Galley) -> f32 {
    (label.size().x + 2.0 * PADDING_X).max(MIN_WIDTH)
}

/// A pill button filled by `tone`, brightening on hover and darkening while pressed.
pub fn button(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    let (fill, text) = colors(ui, tone);
    let galley = lay_out(ui, label, text);
    let width = width_of(&galley);
    let (rect, response) = ui.allocate_exact_size(vec2(width, BUTTON_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if response.is_pointer_button_down_on() {
            fill.lerp_to_gamma(Color32::BLACK, 0.12)
        } else if response.hovered() {
            fill.lerp_to_gamma(Color32::WHITE, 0.10)
        } else {
            fill
        };
        let radius = CornerRadius::same(pill_radius());
        ui.painter().rect(rect, radius, fill, Stroke::NONE, StrokeKind::Inside);
        design::focus_ring(ui, &response, pill_radius());
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, text);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Corner radius that turns a button-high rectangle into a pill.
pub fn pill_radius() -> u8 {
    (BUTTON_HEIGHT / 2.0) as u8
}

/// Fill and label color of `tone` in the active theme.
fn colors(ui: &Ui, tone: Tone) -> (Color32, Color32) {
    match tone {
        Tone::Primary => (accent(ui), design::on_color(accent(ui))),
        Tone::Destructive => (DESTRUCTIVE, Color32::WHITE),
        // A step off the surface it sits on, so it reads without an outline.
        Tone::Secondary => (design::raised_fill(ui), ui.visuals().strong_text_color()),
    }
}
