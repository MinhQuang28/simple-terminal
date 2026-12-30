//! Thumbnails of the images just pasted into a pane, floating above its prompt until they are
//! sent: the program only shows a path or a tag such as "[Image #1]" for them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{
    Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Id, Image, Rect, Response, Sense, Stroke,
    StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2,
};
use uuid::Uuid;

use super::render::Grid;
use super::session::TerminalSession;
use super::snapshot::{Cell, Frame};
use crate::ui::design::{RADIUS_ROW, TEXT_BODY, hairline, space, surface_frame};

/// Largest a thumbnail is shown, in points.
pub(super) const MAX_SIZE: Vec2 = vec2(160.0, 96.0);
/// Smallest tile, so a sliver of an image still has room for its close button.
const MIN_TILE: f32 = 48.0;
/// Newest images shown; the rest are still attached.
pub(super) const MAX_SHOWN: usize = 4;
const CLOSE_SIZE: f32 = 18.0;
const FADE_IN: Duration = Duration::from_millis(180);
const FADE_OUT: Duration = Duration::from_millis(280);

/// A pasted image's thumbnail, from the paste until its prompt is sent or it is dismissed.
pub(super) struct ImagePreview {
    pub(super) id: Uuid,
    pending: Receiver<TextureHandle>,
    /// The thumbnail and when it was first shown.
    shown: Option<(TextureHandle, Instant)>,
    /// The saved file, once written.
    pub(super) path: Option<PathBuf>,
    leaving: Option<Instant>,
}

impl ImagePreview {
    pub(super) fn new(id: Uuid, pending: Receiver<TextureHandle>) -> Self {
        Self { id, pending, shown: None, path: None, leaving: None }
    }

    pub(super) fn dismiss(&mut self) {
        self.leaving.get_or_insert_with(Instant::now);
    }

    /// Takes in the thumbnail when it is ready. Returns whether the preview is still wanted.
    fn update(&mut self) -> bool {
        if self.shown.is_none() {
            match self.pending.try_recv() {
                Ok(texture) => self.shown = Some((texture, Instant::now())),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return false,
            }
        }
        match self.leaving {
            Some(at) => self.shown.is_some() && at.elapsed() < FADE_OUT,
            None => true,
        }
    }

    /// How visible it is, 0 to 1, eased at both ends.
    fn presence(&self) -> f32 {
        let Some((_, since)) = &self.shown else { return 0.0 };
        let entering = since.elapsed().as_secs_f32() / FADE_IN.as_secs_f32();
        let left = self.leaving.map_or(1.0, |at| 1.0 - at.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32());
        1.0 - (1.0 - entering.min(left).clamp(0.0, 1.0)).powi(3)
    }
}

/// `image` averaged down to fit a thumbnail at `scale` pixels per point; never scaled up.
pub(super) fn thumbnail(image: &ColorImage, scale: f32) -> ColorImage {
    fit(image, MAX_SIZE * scale)
}

/// `image` averaged down to at most `max` pixels; never scaled up.
pub(super) fn fit(image: &ColorImage, max: Vec2) -> ColorImage {
    let [width, height] = image.size;
    let ratio = (max.x / width as f32).min(max.y / height as f32).min(1.0);
    let fit = |side: usize| ((side as f32 * ratio).round() as usize).max(1);
    let (w, h) = (fit(width), fit(height));
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let rows = y * height / h..((y + 1) * height / h).max(y * height / h + 1);
        for x in 0..w {
            let cols = x * width / w..((x + 1) * width / w).max(x * width / w + 1);
            let mut sum = [0u32; 4];
            for row in rows.clone() {
                for color in &image.pixels[row * width + cols.start..row * width + cols.end] {
                    for (total, part) in sum.iter_mut().zip(color.to_array()) {
                        *total += u32::from(part);
                    }
                }
            }
            let count = (rows.len() * cols.len()) as u32;
            let [r, g, b, a] = sum.map(|total| (total / count) as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new([w, h], pixels)
}

/// Draws `session`'s previews at the right of `rect`, above `prompt` (its top and bottom). A click
/// opens the image; its × hides the preview only, the image stays in the prompt. Returns the image
/// under the pointer and where its large view goes beside, and moves `prompt`'s top above itself.
pub(super) fn overlay(
    ui: &mut Ui,
    session: &mut TerminalSession,
    rect: Rect,
    prompt: &mut (f32, f32),
    pane: &Response,
) -> Option<(PathBuf, Rect)> {
    session.previews.retain_mut(ImagePreview::update);
    let first = session.previews.iter().filter(|p| p.shown.is_some()).count().saturating_sub(MAX_SHOWN);
    let scale = ui.pixels_per_point();
    let mut tiles: Vec<(&mut ImagePreview, TextureHandle, Vec2)> = session
        .previews
        .iter_mut()
        .filter_map(|p| p.shown.as_ref().map(|(t, _)| t.clone()).map(|t| (p, t)))
        .skip(first)
        .map(|(preview, texture)| {
            let size = texture.size_vec2() / scale;
            (preview, texture, size)
        })
        .collect();
    if tiles.is_empty() {
        return None;
    }
    let tile_size = |image: Vec2| image.max(Vec2::splat(MIN_TILE));
    let inner = tiles.iter().fold(vec2(-space::S, 0.0), |sum, (_, _, image)| {
        let tile = tile_size(*image);
        vec2(sum.x + tile.x + space::S, sum.y.max(tile.y))
    });
    let card = place(rect, *prompt, inner + Vec2::splat(2.0 * space::S));
    *prompt = (prompt.0.min(card.top()), prompt.1.max(card.bottom()));
    // The card goes with its last tile rather than blinking out from behind it.
    let card_presence = tiles.iter().map(|(p, ..)| p.presence()).fold(0.0, f32::max);
    if tiles.iter().any(|(p, ..)| p.leaving.is_some() || p.presence() < 1.0) {
        ui.ctx().request_repaint();
    }

    let mut hovered = None;
    ui.scope_builder(UiBuilder::new().max_rect(card), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.multiply_opacity(card_presence);
        // Clicks between the tiles mustn't reach the terminal underneath.
        ui.interact(card, pane.id.with("image-previews"), Sense::click_and_drag());
        ui.painter().add(surface_frame(ui.visuals(), 0).paint(card));
        let mut left = card.left() + space::S;
        for (preview, texture, image) in &mut tiles {
            let tile = Rect::from_min_size(pos2(left, card.top() + space::S), tile_size(*image));
            left = tile.right() + space::S;
            let image = Rect::from_center_size(tile.center(), *image);
            let (clicked, over) = show_tile(ui, pane.id.with(preview.id), preview, texture, image, tile);
            if clicked {
                pane.request_focus();
            }
            if let Some(path) = preview.path.clone().filter(|_| over) {
                hovered = Some((path, card.with_min_x(tile.left()).with_max_x(tile.right())));
            }
        }
    });
    hovered
}

/// One thumbnail with its close button. Returns whether it was clicked, and whether the pointer is
/// on the image.
fn show_tile(
    ui: &mut Ui,
    id: Id,
    preview: &mut ImagePreview,
    texture: &TextureHandle,
    image: Rect,
    tile: Rect,
) -> (bool, bool) {
    let radius = CornerRadius::same(RADIUS_ROW);
    let open = ui.interact(tile, id, Sense::click());
    let close_rect = Rect::from_min_size(
        pos2(tile.right() - CLOSE_SIZE - space::XS, tile.top() + space::XS),
        Vec2::splat(CLOSE_SIZE),
    );
    let close = ui.interact(close_rect, id.with("close"), Sense::click()).on_hover_text("Hide preview");

    ui.scope(|ui| {
        ui.multiply_opacity(preview.presence());
        Image::new(texture).corner_radius(radius).paint_at(ui, image);
        let border = if open.hovered() { ui.visuals().hyperlink_color } else { hairline(ui) };
        ui.painter().rect_stroke(tile, radius, Stroke::new(1.0, border), StrokeKind::Inside);
        let fill = Color32::from_black_alpha(if close.hovered() { 230 } else { 160 });
        ui.painter().circle_filled(close_rect.center(), CLOSE_SIZE / 2.0, fill);
        let font = FontId::proportional(TEXT_BODY);
        ui.painter().text(close_rect.center(), Align2::CENTER_CENTER, "×", font, Color32::WHITE);
    });

    if close.hovered() || (open.hovered() && preview.path.is_some()) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if close.clicked() {
        preview.dismiss();
        return (true, false);
    }
    if let Some(path) = preview.path.as_ref().filter(|_| open.clicked()) {
        open_image(path);
    }
    (open.clicked(), open.hovered())
}

pub(super) fn open_image(path: &Path) {
    if let Err(err) = crate::detached::start(Command::new("open").arg(path)) {
        log::error!("Failed to open {}: {err}", path.display());
    }
}

/// Top and bottom of what the previews must leave readable: an agent's prompt box down to the
/// cursor, or the cursor's row in any other program.
pub(super) fn prompt_rows(frame: &Frame, grid: Grid) -> (f32, f32) {
    let cursor = frame.cursor.row;
    let is_rule = |c: &&Cell| c.col == 0 && c.c == '─' && c.row < cursor;
    let rule = frame.cells.iter().filter(is_rule).map(|c| c.row).max();
    let y = |row: i32| grid.origin.y + row as f32 * grid.cell.y;
    (y(rule.unwrap_or(cursor)), y(cursor + 1))
}

/// Where a card of `size` goes in `pane`: right-aligned above the prompt, or below it when the
/// prompt is too near the top.
pub(super) fn place(pane: Rect, (top, bottom): (f32, f32), size: Vec2) -> Rect {
    let above = top - space::S - size.y;
    let y = if above >= pane.top() + space::S { above } else { bottom + space::S };
    let y = y.min(pane.bottom() - space::S - size.y).max(pane.top());
    Rect::from_min_size(pos2(pane.right() - space::L - size.x, y), size)
}

#[cfg(test)]
#[path = "image_preview_tests.rs"]
mod tests;
