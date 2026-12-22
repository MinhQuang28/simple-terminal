//! The design language every surface shares: one spacing scale, one radius per role, one type
//! scale, one padding per kind of surface, one way to show a shortcut or a section caption.
//! Floating surfaces themselves (frames, popups, headers) live in [`super::surface`].

use eframe::egui::{
    Color32, CornerRadius, FontFamily, FontId, Response, RichText, Sense, Stroke, StrokeKind, Ui, vec2,
};

pub use super::surface::{header, header_beside, menu, popup, segmented, surface_frame};

/// The spacing scale, on a 4-point grid. Every gap, margin and padding in the chrome is one of
/// these, so neighbouring surfaces line up and breathe alike.
pub mod space {
    /// Between a label and its note, or icon and text inside a control.
    pub const XS: f32 = 4.0;
    /// Between items of a group: rows, fields, buttons in a row.
    pub const S: f32 = 8.0;
    /// Between groups inside a surface.
    pub const M: f32 = 12.0;
    /// Inner padding of popups and cards; the ends of a button.
    pub const L: f32 = 16.0;
}

/// Corner radius of floating surfaces: popups, dialogs, cards.
pub const RADIUS_SURFACE: u8 = 12;
/// Corner radius of selectable rows and controls.
pub const RADIUS_ROW: u8 = 6;
/// Corner radius of small marks inside a row: shortcut chips, checkboxes.
pub const RADIUS_CHIP: u8 = 4;
/// Inner padding of menus: lists of rows, whose own 6-point inset brings the text to
/// `space::M` from the edge.
pub const MENU_PADDING: i8 = 6;
/// Inner padding of popups and cards anchored to a control: `space::L`.
pub const POPUP_PADDING: i8 = 16;
/// Inner padding of centered modal dialogs: a step more room than a popup, still on the grid.
pub const DIALOG_PADDING: i8 = 20;
/// Height of a single-line list row.
pub const ROW_HEIGHT: f32 = 32.0;

/// Type scale, in points.
pub const TEXT_TITLE: f32 = 15.5;
pub const TEXT_BODY: f32 = 13.5;
pub const TEXT_SECONDARY: f32 = 12.5;
pub const TEXT_CAPTION: f32 = 11.5;
/// Tags and counts beside a label.
pub const TEXT_MICRO: f32 = 10.5;
/// Digits inside a round badge on an icon.
pub const TEXT_BADGE: f32 = 9.0;

/// Text that leads a row, such as a repo's name over its branch.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(crate::font_catalog::UI_MEDIUM_FAMILY.into()))
}

/// Failures and anything about to be lost, in the theme's red.
pub fn danger(ui: &Ui) -> Color32 {
    ui.visuals().error_fg_color
}

/// Healthy states, in the theme's green.
pub fn success(ui: &Ui) -> Color32 {
    crate::theme::success(ui.ctx())
}

/// Black or white, whichever reads better on `fill`.
pub fn on_color(fill: Color32) -> Color32 {
    let [r, g, b, _] = fill.to_array().map(f32::from);
    let luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    if luminance > 0.6 { Color32::from_rgb(0x15, 0x15, 0x15) } else { Color32::WHITE }
}

/// Outlines a hand-painted control while it holds keyboard focus, as egui does for its own.
pub fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        let stroke = Stroke::new(1.5, ui.visuals().hyperlink_color);
        ui.painter().rect_stroke(response.rect, CornerRadius::same(radius), stroke, StrokeKind::Inside);
    }
}

/// Hairline for borders and separators.
pub fn hairline(ui: &Ui) -> Color32 {
    ui.visuals().text_color().gamma_multiply(0.12)
}

/// Background of the keyboard-selected row: a wash of the accent.
pub fn selection_fill(ui: &Ui) -> Color32 {
    ui.visuals().hyperlink_color.gamma_multiply(0.22)
}

/// A fill a step off the surface it sits on, for soft controls: secondary buttons, the track
/// of a segmented control, icon tiles.
pub fn raised_fill(ui: &Ui) -> Color32 {
    let visuals = ui.visuals();
    visuals.window_fill.lerp_to_gamma(visuals.text_color(), 0.10)
}

/// Uppercase caption introducing a group of rows.
pub fn section_label(ui: &mut Ui, text: &str) {
    let color = ui.visuals().weak_text_color();
    ui.add_space(space::XS);
    ui.label(RichText::new(text.to_uppercase()).size(TEXT_CAPTION).strong().color(color));
    ui.add_space(space::XS / 2.0);
}

/// Hairline across the available width with breathing room around it.
pub fn divider(ui: &mut Ui) {
    ui.add_space(space::XS);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, hairline(ui)));
    ui.add_space(space::XS);
}

/// Centered muted text for a list with nothing in it.
pub fn empty_state(ui: &mut Ui, text: &str) {
    ui.add_space(space::L);
    ui.vertical_centered(|ui| {
        let color = ui.visuals().weak_text_color();
        ui.label(RichText::new(text).size(TEXT_SECONDARY).color(color));
    });
    ui.add_space(space::L);
}

/// A keyboard shortcut as a small outlined chip, e.g. "⇧⌘T".
pub fn kbd(ui: &mut Ui, keys: &str) {
    let color = ui.visuals().text_color().gamma_multiply(0.7);
    let galley = ui.painter().layout_no_wrap(keys.to_string(), FontId::proportional(TEXT_CAPTION), color);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(10.0, 4.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIUS_CHIP),
        ui.visuals().text_color().gamma_multiply(0.06),
        Stroke::new(1.0, hairline(ui)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + vec2(5.0, 2.0), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_light_accents_is_dark_and_on_dark_accents_is_white() {
        assert_eq!(on_color(Color32::from_rgb(0xf5, 0xc5, 0x42)), Color32::from_rgb(0x15, 0x15, 0x15));
        assert_eq!(on_color(Color32::from_rgb(0x2b, 0x5c, 0xd6)), Color32::WHITE);
    }
}
