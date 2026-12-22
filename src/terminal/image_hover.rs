//! The large view of an image beside what names it: its path in the output while ⌘ is held, or its
//! thumbnail above the prompt.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, CornerRadius, FontId, Image, Rect, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::image_file;
use super::image_preview::fit;
use super::links::{Link, Span};
use super::render::Grid;
use crate::ui::design::{RADIUS_ROW, TEXT_CAPTION, space, surface_frame};
use crate::ui::widgets::{human_size, muted};

/// Largest the image is shown, in points.
const MAX_SIZE: Vec2 = vec2(360.0, 270.0);
const FADE_IN: Duration = Duration::from_millis(140);

/// The image under the pointer, kept while it stays there.
pub(super) struct HoverImage {
    path: PathBuf,
    modified: Option<SystemTime>,
    pending: Option<Receiver<Loaded>>,
    /// The image and when it was first shown.
    shown: Option<(Loaded, Instant)>,
}

struct Loaded {
    texture: TextureHandle,
    /// Its size in pixels and on disk, e.g. "1280 × 720 · 245 KB".
    details: String,
}

impl HoverImage {
    fn load(path: PathBuf, modified: Option<SystemTime>, ctx: &egui::Context) -> Self {
        let (tx, pending) = mpsc::channel();
        let (ctx, file) = (ctx.clone(), path.clone());
        let spawned = thread::Builder::new().name("image-hover".into()).spawn(move || {
            let max = MAX_SIZE * ctx.pixels_per_point();
            if let Some(image) = image_file::load(&file, max.max_elem() as u32) {
                let name = format!("hovered-image:{}", file.display());
                let texture = ctx.load_texture(name, fit(&image, max), TextureOptions::LINEAR);
                let _ = tx.send(Loaded { texture, details: details(&file) });
                ctx.request_repaint();
            }
        });
        if let Err(err) = spawned {
            log::error!("Failed to start loading the image under the pointer: {err}");
        }
        Self { path, modified, pending: Some(pending), shown: None }
    }

    fn update(&mut self) {
        match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(loaded)) => {
                // An image that changed on disk is swapped in place rather than faded in again.
                let since = self.shown.as_ref().map_or_else(Instant::now, |(_, since)| *since);
                self.shown = Some((loaded, since));
                self.pending = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.pending = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }
}

fn details(path: &Path) -> String {
    let pixels = image_file::dimensions(path).map(|(width, height)| format!("{width} × {height}"));
    let bytes = path.metadata().ok().map(|m| human_size(m.len()));
    pixels.into_iter().chain(bytes).collect::<Vec<_>>().join(" · ")
}

/// The image file `span` links to, if it is one, and the cells the link covers.
pub(super) fn target(span: &Span, grid: Grid) -> Option<(PathBuf, Rect)> {
    let path = image_path(&span.link)?;
    let (row, cols) = span.rows.first()?;
    let first = grid.cell_rect(*row, cols.start, cols.len());
    let last = span.rows.last().map_or(first, |(row, cols)| grid.cell_rect(*row, cols.start, cols.len()));
    Some((path, first.with_max_y(last.bottom())))
}

/// The image file `link` leads to, if it is one.
fn image_path(link: &Link) -> Option<PathBuf> {
    let path = match link {
        Link::File { path, .. } => path.clone(),
        Link::Url(url) => crate::pasteboard_files::url_path(url)?,
        Link::Pane(_) => return None,
    };
    (image_file::is_image(&path) && path.is_file()).then_some(path)
}

/// Shows the image `hovered` names beside where it is named, inside `pane`.
pub(super) fn show(
    ui: &mut Ui,
    state: &mut Option<HoverImage>,
    hovered: Option<(PathBuf, Rect)>,
    pane: Rect,
) {
    let Some((path, beside)) = hovered else {
        *state = None;
        return;
    };
    let modified = modified(&path);
    match state {
        Some(image) if image.path == path && image.modified == modified => {}
        // Rewritten while hovered: the old image stays up until the new one is read.
        Some(image) if image.path == path => {
            let shown = image.shown.take();
            *image = HoverImage { shown, ..HoverImage::load(path, modified, ui.ctx()) };
        }
        _ => *state = Some(HoverImage::load(path, modified, ui.ctx())),
    }
    let Some(image) = state else { return };
    image.update();
    let Some((Loaded { texture, details }, since)) = &image.shown else { return };
    let entering = (since.elapsed().as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);
    if entering < 1.0 {
        ui.ctx().request_repaint();
    }
    let opacity = 1.0 - (1.0 - entering).powi(3);
    let size = texture.size_vec2() / ui.pixels_per_point();
    let caption = ui.painter().layout_no_wrap(details.clone(), FontId::proportional(TEXT_CAPTION), muted(ui));
    let inner = vec2(size.x.max(caption.size().x), size.y + space::S + caption.size().y);
    let card = place(pane, beside.left(), (beside.top(), beside.bottom()), inner + Vec2::splat(2.0 * space::S));
    ui.scope_builder(UiBuilder::new().max_rect(card), |ui| {
        ui.set_clip_rect(pane.intersect(ui.clip_rect()));
        ui.multiply_opacity(opacity);
        ui.painter().add(surface_frame(ui.visuals(), 0).paint(card));
        let inner = card.shrink(space::S);
        let image = Rect::from_center_size(inner.center_top() + vec2(0.0, size.y / 2.0), size);
        Image::new(texture).corner_radius(CornerRadius::same(RADIUS_ROW)).paint_at(ui, image);
        let at = pos2(inner.left(), inner.bottom() - caption.size().y);
        ui.painter().galley(at, caption, muted(ui));
    });
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

/// Where a card of `size` goes: under the link, above it when there is no room below, and as far
/// right as the link starts without leaving `pane`.
fn place(pane: Rect, left: f32, (top, bottom): (f32, f32), size: Vec2) -> Rect {
    let below = bottom + space::XS;
    let above = top - space::XS - size.y;
    let y = if below + size.y > pane.bottom() && above >= pane.top() { above } else { below };
    let x = left.min(pane.right() - space::S - size.x).max(pane.left());
    Rect::from_min_size(pos2(x, y), size)
}

#[cfg(test)]
#[path = "image_hover_tests.rs"]
mod tests;
