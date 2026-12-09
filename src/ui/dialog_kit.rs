//! One look for every modal dialog: a title, an optional description, fields, and a footer with
//! the actions right-aligned, the default one filled in the accent color.

use eframe::egui::{
    Align, Align2, Context, CornerRadius, FontId, Id, Key, Layout, Modal, ModalResponse, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, vec2,
};

use super::buttons::BUTTON_HEIGHT;
pub use super::buttons::{Tone, button};
use super::design::{
    self, DIALOG_PADDING, RADIUS_CHIP, TEXT_BODY, TEXT_SECONDARY, TEXT_TITLE, on_color, space,
};
use super::widgets::{accent, muted};

const WIDTH: f32 = 400.0;
/// Inner margin of text fields, so their text sits where a button's label does.
const FIELD_MARGIN: Vec2 = vec2(10.0, 7.0);

/// What the footer's buttons reported this frame.
#[derive(Default)]
pub struct Footer {
    /// Index into the actions passed to [`footer`].
    pub action: Option<usize>,
    pub cancel: bool,
}

/// Shows a centered modal with the dialog frame; `Esc` and clicks outside ask to close it.
pub fn modal<R>(ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> ModalResponse<R> {
    let frame = design::surface_frame(&ctx.global_style().visuals, DIALOG_PADDING);
    Modal::new(Id::unique("repodeck-dialog")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = space::S;
        add_contents(ui)
    })
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(TEXT_TITLE).strong());
}

pub fn description(ui: &mut Ui, text: &str) {
    // Closer to the title it explains than the usual gap.
    ui.add_space(-3.0);
    ui.label(RichText::new(text).size(TEXT_SECONDARY).color(muted(ui)));
}

/// A full-width single-line field; `code` sets a monospace font.
pub fn field(ui: &mut Ui, value: &mut String, hint: &str, code: bool) -> Response {
    let font = if code { FontId::monospace(13.0) } else { FontId::proportional(TEXT_BODY) };
    let edit = TextEdit::singleline(value)
        .hint_text(hint)
        .font(font)
        .margin(FIELD_MARGIN)
        .desired_width(f32::INFINITY);
    ui.add(edit)
}

/// Puts the caret in `field` once the dialog has taken focus from the pane behind it. Asking
/// every frame would reset egui's key filter and cancel IME composition on each keystroke.
pub fn focus_initially(ui: &Ui, field: &Response) {
    if ui.memory(|m| m.focused().is_none()) {
        field.request_focus();
    }
}

/// A full-width multi-line field.
pub fn text_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize) -> Response {
    let edit = TextEdit::multiline(value)
        .hint_text(hint)
        .font(FontId::proportional(TEXT_BODY))
        .margin(FIELD_MARGIN)
        .desired_rows(rows)
        .desired_width(f32::INFINITY);
    ui.add(edit)
}

/// A multi-line prompt field where Enter submits and ⇧Enter starts a new line; returns the field
/// and whether Enter was pressed in it this frame.
pub fn prompt_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize) -> (Response, bool) {
    let id = ui.make_persistent_id("prompt-area");
    let focused = ui.memory(|m| m.has_focus(id));
    // Taken out before the field sees it, which would type a newline.
    let submitted = focused
        && ui.input_mut(|i| {
            let enter = i.events.iter().position(|e| {
                matches!(e, eframe::egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none())
            });
            enter.map(|at| i.events.remove(at)).is_some()
        });
    let edit = TextEdit::multiline(value)
        .id(id)
        .hint_text(hint)
        .font(FontId::proportional(TEXT_BODY))
        .margin(FIELD_MARGIN)
        .desired_rows(rows)
        .desired_width(f32::INFINITY);
    (ui.add(edit), submitted)
}

/// Right-aligned buttons: "Cancel" at the left, then `actions` with the first (the default) at
/// the right edge. When `enter_submits`, the Enter key counts as clicking the default.
pub fn footer(ui: &mut Ui, actions: &[(&str, Tone)], enter_submits: bool) -> Footer {
    let mut footer = Footer::default();
    actions_row(ui, |ui| {
        for (index, (label, tone)) in actions.iter().enumerate() {
            if button(ui, label, *tone).clicked() {
                footer.action = Some(index);
            }
        }
        footer.cancel = button(ui, "Cancel", Tone::Secondary).clicked();
    });
    if enter_submits && footer.action.is_none() && ui.input(|i| i.key_pressed(Key::Enter)) {
        footer.action = Some(0);
    }
    footer
}

/// The dialog's bottom row, laid out right to left with the buttons' spacing, one button tall:
/// a plain right-to-left layout would take all the height the modal could grow to and center
/// its buttons in it.
pub fn actions_row<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(space::M);
    let size = vec2(ui.available_width(), BUTTON_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        add_contents(ui)
    })
    .inner
}

/// A checkbox with its label, the box outlined so it reads on the dialog, filled in the accent
/// when on; the whole row toggles it.
pub fn check(ui: &mut Ui, on: bool, label: &str) -> Response {
    let text = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(TEXT_BODY),
        ui.visuals().text_color(),
    );
    let size = vec2(16.0 + 10.0 + text.size().x, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let check = Rect::from_center_size(rect.left_center() + vec2(8.0, 0.0), vec2(16.0, 16.0));
    let radius = CornerRadius::same(RADIUS_CHIP);
    if on {
        ui.painter().rect_filled(check, radius, accent(ui));
        ui.painter().text(
            check.center(),
            Align2::CENTER_CENTER,
            "✓",
            FontId::proportional(12.0),
            on_color(accent(ui)),
        );
    } else {
        let outline = muted(ui).gamma_multiply(if response.hovered() { 1.0 } else { 0.7 });
        ui.painter().rect_stroke(check, radius, Stroke::new(1.2, outline), StrokeKind::Inside);
    }
    ui.painter().galley(
        rect.left_center() + vec2(26.0, -text.size().y / 2.0),
        text,
        ui.visuals().text_color(),
    );
    response
}
