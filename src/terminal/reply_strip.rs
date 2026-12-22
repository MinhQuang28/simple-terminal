//! The strip above the prompt with the images of the agent's last reply: a small thumbnail and
//! name for each. Hovering one shows it large, a click opens it, the × puts the strip away.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, FontId, Galley, Image, Rect, Response, Sense, Stroke, Ui, UiBuilder,
    Vec2, pos2, vec2,
};

use super::image_preview::{open_image, place};
use super::loaded_image::LoadedImage;
use super::reply_images::ReplyImages;
use crate::ui::design::{RADIUS_CHIP, RADIUS_ROW, TEXT_SECONDARY, space, surface_frame};
use crate::ui::widgets::muted;

const THUMB: f32 = 28.0;
const CHIP_HEIGHT: f32 = THUMB + 2.0 * space::XS;
const MAX_NAME_CHARS: usize = 24;
const CLOSE_WIDTH: f32 = 24.0;

/// Draws the strip over `rect`, the right end of its space above `prompt` (top and bottom).
/// Returns the image under the pointer and where its large view goes beside.
pub(super) fn overlay(
    ui: &mut Ui,
    images: &mut ReplyImages,
    rect: Rect,
    prompt: (f32, f32),
    cwd: &Path,
    pane: &Response,
) -> Option<(PathBuf, Rect)> {
    if !images.update(cwd, ui.ctx()) {
        return None;
    }
    let presence = images.presence();
    if presence < 1.0 || images.leaving() {
        ui.ctx().request_repaint();
    }
    let color = ui.visuals().text_color();
    let text = |text: String, color: Color32| {
        ui.painter().layout_no_wrap(text, FontId::proportional(TEXT_SECONDARY), color)
    };
    let names: Vec<Arc<Galley>> = images.images.iter().map(|i| text(short_name(&i.path), color)).collect();
    let widths: Vec<f32> = names.iter().map(|name| chip_width(name.size().x)).collect();
    let more_width = text("+99".into(), color).size().x + 2.0 * space::S;
    let room = rect.width() - 2.0 * space::L - 2.0 * space::XS - CLOSE_WIDTH;
    let fits = fitting(&widths, room, more_width, images.more > 0);
    let hidden = images.images.len() - fits + images.more;
    let count = text(format!("+{hidden}"), muted(ui));
    let chips: f32 = widths[..fits].iter().sum();
    let width = chips + if hidden > 0 { more_width } else { 0.0 } + CLOSE_WIDTH;
    let card = place(rect, prompt, vec2(width, CHIP_HEIGHT) + Vec2::splat(2.0 * space::XS));

    let mut hovered = None;
    ui.scope_builder(UiBuilder::new().max_rect(card), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.multiply_opacity(presence);
        // Clicks beside the chips mustn't reach the terminal underneath.
        ui.interact(card, pane.id.with("reply-images"), Sense::click_and_drag());
        ui.painter().add(surface_frame(ui.visuals(), 0).paint(card));
        let mut left = card.left() + space::XS;
        let mut next = |width: f32| {
            let slot = Rect::from_min_size(pos2(left, card.top() + space::XS), vec2(width, CHIP_HEIGHT));
            left = slot.right();
            slot
        };
        for ((image, name), width) in images.images.iter().zip(names).zip(&widths).take(fits) {
            let slot = next(*width);
            let response = chip(ui, pane, image, name, slot);
            if response.hovered() {
                hovered = Some((image.path.clone(), card.with_min_x(slot.left()).with_max_x(slot.right())));
            }
            if response.clicked() {
                open_image(&image.path);
                pane.request_focus();
            }
        }
        if hidden > 0 {
            let slot = next(more_width);
            ui.painter().galley(slot.center() - count.size() / 2.0, count, color);
        }
        if close_button(ui, pane, next(CLOSE_WIDTH)) {
            images.dismiss();
            pane.request_focus();
        }
    });
    hovered
}

fn chip_width(name: f32) -> f32 {
    space::XS + THUMB + space::S + name + space::M
}

/// How many chips of `widths` fit in `room`, at least one, leaving `more` for the count of the
/// others when there are any.
fn fitting(widths: &[f32], room: f32, more: f32, uncounted: bool) -> usize {
    let mut used = 0.0;
    let fits = widths.iter().enumerate().take_while(|(i, width)| {
        used += **width;
        let last = i + 1 == widths.len() && !uncounted;
        used + if last { 0.0 } else { more } <= room
    });
    fits.count().max(1).min(widths.len())
}

/// The file's name, cut in the middle so both what it is and its extension stay.
fn short_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= MAX_NAME_CHARS {
        return name.into_owned();
    }
    let tail = MAX_NAME_CHARS / 2 - 1;
    let head: String = chars[..MAX_NAME_CHARS - tail - 1].iter().collect();
    let tail: String = chars[chars.len() - tail..].iter().collect();
    format!("{head}…{tail}")
}

fn chip(ui: &mut Ui, pane: &Response, image: &LoadedImage, name: Arc<Galley>, slot: Rect) -> Response {
    let response = ui.interact(slot, pane.id.with(&image.path), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(slot, RADIUS_ROW, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let thumb = Rect::from_min_size(slot.min + Vec2::splat(space::XS), Vec2::splat(THUMB));
    if let Some(texture) = &image.texture {
        let radius = CornerRadius::same(RADIUS_CHIP);
        Image::new(texture).uv(middle(texture.size_vec2())).corner_radius(radius).paint_at(ui, thumb);
    }
    let at = pos2(thumb.right() + space::S, slot.center().y - name.size().y / 2.0);
    ui.painter().galley(at, name, ui.visuals().text_color());
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The square in the middle of an image of `size`, as texture coordinates.
fn middle(size: Vec2) -> Rect {
    let side = size.min_elem();
    Rect::from_center_size(pos2(0.5, 0.5), vec2(side / size.x, side / size.y))
}

fn close_button(ui: &mut Ui, pane: &Response, slot: Rect) -> bool {
    let response = ui.interact(slot, pane.id.with("hide-reply-images"), Sense::click());
    let color = if response.hovered() { ui.visuals().strong_text_color() } else { muted(ui) };
    let stroke = Stroke::new(1.3, color);
    let (c, r) = (slot.center(), 3.5);
    ui.painter().line_segment([c - Vec2::splat(r), c + Vec2::splat(r)], stroke);
    ui.painter().line_segment([c + vec2(-r, r), c + vec2(r, -r)], stroke);
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Hide images").clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_that_do_not_fit_are_counted() {
        assert_eq!(fitting(&[100.0, 100.0, 100.0], 300.0, 30.0, false), 3);
        assert_eq!(fitting(&[100.0, 100.0, 100.0], 300.0, 30.0, true), 2, "room for the count");
        assert_eq!(fitting(&[100.0, 100.0, 100.0], 290.0, 30.0, false), 2);
        assert_eq!(fitting(&[100.0], 50.0, 30.0, false), 1, "a narrow pane still shows one");
    }

    #[test]
    fn a_long_name_keeps_its_ends() {
        assert_eq!(short_name(Path::new("/a/home.png")), "home.png");
        let short = short_name(Path::new("/a/checkout-page-after-the-redesign.png"));
        assert_eq!((short.chars().count(), short.ends_with("design.png")), (MAX_NAME_CHARS, true));
        assert!(short.starts_with("checkout-pag"));
    }

    #[test]
    fn a_thumbnail_is_cut_from_the_middle() {
        assert_eq!(middle(vec2(200.0, 100.0)), Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0)));
    }
}
