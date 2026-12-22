//! Floating surfaces: the frame they all share, popups and menus anchored to a control, the
//! header that opens a popup or dialog, and the segmented switch that sits under a header.
//!
//! A popup reads top-down in one structure: header (title, muted subtitle, the main action at
//! the right), then an optional switch, then its content, each a `space::M` apart.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Layout, Margin, Popup,
    PopupCloseBehavior, Rect, RectAlign, Response, RichText, Sense, Shadow, Stroke, Ui, UiBuilder, Visuals,
    pos2, vec2,
};

use super::buttons::BUTTON_HEIGHT;
use super::design::{
    self, MENU_PADDING, POPUP_PADDING, RADIUS_SURFACE, TEXT_BODY, TEXT_SECONDARY, TEXT_TITLE, space,
};

/// Gap between a popup and the control it hangs from.
const ANCHOR_GAP: f32 = 6.0;
/// Space between a menu's rows: their hover fills nearly touch, as in a native menu.
const MENU_ROW_GAP: f32 = 2.0;
const SEGMENT_HEIGHT: f32 = 32.0;
/// Space between the switch's track and the raised selected segment.
const SEGMENT_INSET: f32 = 3.0;

/// The frame of every floating surface, over the window fill with a hairline and soft shadow.
pub fn surface_frame(visuals: &Visuals, padding: i8) -> Frame {
    Frame::new()
        .fill(visuals.window_fill)
        .stroke(Stroke::new(1.0, visuals.text_color().gamma_multiply(0.12)))
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(Margin::same(padding))
        .shadow(Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) })
}

/// A card of content anchored below the right end of `button`, `width` wide: a [`header`] and
/// what it introduces. Closes on clicks outside.
pub fn popup<R>(
    ui: &Ui,
    button: &Response,
    width: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    anchored(ui, button, width, POPUP_PADDING, space::S, RectAlign::BOTTOM_END, add_contents)
}

/// A list of rows anchored to `button` by `align`, `width` wide, in the tighter menu padding.
/// Closes on clicks outside; rows close it themselves when picked.
pub fn menu<R>(
    ui: &Ui,
    button: &Response,
    width: f32,
    align: RectAlign,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    anchored(ui, button, width, MENU_PADDING, MENU_ROW_GAP, align, add_contents)
}

fn anchored<R>(
    ui: &Ui,
    button: &Response,
    width: f32,
    padding: i8,
    row_gap: f32,
    align: RectAlign,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    // Laid out top-down whatever layout the button sits in.
    Popup::from_toggle_button_response(button)
        .align(align)
        .gap(ANCHOR_GAP)
        .layout(Layout::top_down(Align::Min))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(surface_frame(ui.visuals(), padding))
        .width(width)
        .show(|ui| {
            ui.set_width(width - 2.0 * f32::from(padding));
            ui.spacing_mut().item_spacing.y = row_gap;
            add_contents(ui)
        })
        .map(|response| response.inner)
}

/// The top of a popup or dialog: a bold `title` with an optional muted `subtitle` under it on the
/// left, and `trailing` (the main action, a close button) laid out from the right edge, centered
/// on the title block. Both lines truncate to the room `trailing` leaves.
pub fn header(ui: &mut Ui, title: &str, subtitle: Option<&str>, trailing: impl FnOnce(&mut Ui)) {
    header_beside(ui, 0.0, |_, _| {}, title, subtitle, trailing);
}

/// [`header`] with an icon before its text, `icon_size` square and drawn by `paint_icon`.
pub fn header_beside(
    ui: &mut Ui,
    icon_size: f32,
    paint_icon: impl FnOnce(&Ui, Rect),
    title: &str,
    subtitle: Option<&str>,
    trailing: impl FnOnce(&mut Ui),
) {
    let title_font = FontId::proportional(TEXT_TITLE);
    let subtitle_font = FontId::proportional(TEXT_SECONDARY);
    let line_gap = 2.0;
    let block_height = ui.ctx().fonts_mut(|fonts| {
        let below = subtitle.map_or(0.0, |_| line_gap + fonts.row_height(&subtitle_font));
        fonts.row_height(&title_font) + below
    });
    let size = vec2(ui.available_width(), block_height.max(BUTTON_HEIGHT));
    // Bounded first: a bare right-to-left layout would take all the height the surface could
    // grow to and center its contents in it.
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        trailing(ui);
        let mut rest = ui.available_rect_before_wrap();
        if icon_size > 0.0 {
            let center = pos2(rest.left() + icon_size / 2.0, rest.center().y);
            paint_icon(ui, Rect::from_center_size(center, vec2(icon_size, icon_size)));
            rest.min.x += icon_size + space::M;
        }
        let top = rest.center().y - block_height / 2.0;
        let block = Rect::from_min_size(pos2(rest.left(), top), vec2(rest.width(), block_height));
        ui.scope_builder(UiBuilder::new().max_rect(block).layout(Layout::top_down(Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = line_gap;
            let title = RichText::new(title).font(title_font).strong();
            ui.add(Label::new(title).truncate().selectable(false));
            if let Some(subtitle) = subtitle {
                let color = ui.visuals().weak_text_color();
                let subtitle = RichText::new(subtitle).font(subtitle_font).color(color);
                ui.add(Label::new(subtitle).truncate().selectable(false));
            }
        });
    });
    // With the surface's item gap this makes `space::M` down to the content.
    ui.add_space(space::XS);
}

/// A full-width switch between `options`, each a label with an optional muted count, the
/// selected one raised out of a pill track; returns the option clicked this frame, if it isn't
/// the selected one.
pub fn segmented(ui: &mut Ui, options: &[(&str, Option<usize>)], selected: usize) -> Option<usize> {
    // Taken before allocating: unique among the switches in `ui`, and the same each frame.
    let id = ui.next_auto_id();
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), SEGMENT_HEIGHT), Sense::hover());
    if options.is_empty() || !ui.is_rect_visible(track) {
        return None;
    }
    let painter = ui.painter().clone();
    painter.rect_filled(track, CornerRadius::same((SEGMENT_HEIGHT / 2.0) as u8), design::raised_fill(ui));
    let inner = track.shrink(SEGMENT_INSET);
    let width = inner.width() / options.len() as f32;
    let radius = CornerRadius::same((inner.height() / 2.0) as u8);
    let mut clicked = None;
    for (index, (label, count)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(inner.left() + width * index as f32, inner.top()),
            vec2(width, inner.height()),
        );
        let response =
            ui.interact(rect, id.with(index), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let on = index == selected;
        if on {
            let visuals = ui.visuals();
            painter.rect_filled(rect, radius, visuals.window_fill.lerp_to_gamma(visuals.text_color(), 0.24));
        }
        let visuals = ui.visuals();
        let ink = if on || response.hovered() { visuals.strong_text_color() } else { visuals.text_color() };
        let mut job = LayoutJob::default();
        job.append(label, 0.0, TextFormat::simple(FontId::proportional(TEXT_BODY), ink));
        if let Some(count) = count {
            let format = TextFormat::simple(FontId::proportional(TEXT_SECONDARY), visuals.weak_text_color());
            job.append(&count.to_string(), 6.0, format);
        }
        let galley = painter.layout_job(job);
        painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
        if response.clicked() && !on {
            clicked = Some(index);
        }
    }
    clicked
}
