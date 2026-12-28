use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use uuid::Uuid;

use super::image_file;
use super::image_preview::{ImagePreview, MAX_SHOWN, MAX_SIZE, thumbnail};
use super::input::paste_bytes;
use super::screen_content;
use super::session::TerminalSession;
use crate::clipboard_image;
use crate::file_drag::shell_paths;

/// Input queued behind a pasted image that is still being written to disk.
pub(super) enum Queued {
    /// The image's preview, and its file once saved.
    Image(Uuid, Receiver<anyhow::Result<PathBuf>>),
    Input(Vec<u8>),
}

/// `image`'s thumbnail as a texture.
fn texture(ctx: &egui::Context, id: Uuid, image: &ColorImage) -> TextureHandle {
    let small = thumbnail(image, ctx.pixels_per_point());
    ctx.load_texture(format!("pasted-image:{id}"), small, TextureOptions::LINEAR)
}

impl TerminalSession {
    /// Saves a pasted image off the UI thread (a Retina screenshot takes up to a second to
    /// encode), then pastes its path; programs such as Claude Code attach image files named in
    /// the prompt. A thumbnail shows over the pane meanwhile, until the prompt is sent.
    pub fn paste_image(&mut self, image: Arc<ColorImage>, ctx: &egui::Context) {
        let id = Uuid::new_v4();
        let (tx, saved) = mpsc::channel();
        let (thumb_tx, thumb) = mpsc::channel();
        let ctx = ctx.clone();
        let spawned = thread::Builder::new().name("paste-image".into()).spawn(move || {
            let _ = thumb_tx.send(texture(&ctx, id, &image));
            ctx.request_repaint();
            let _ = tx.send(clipboard_image::save_png(&image));
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                self.draft = true;
                self.queued.push_back(Queued::Image(id, saved));
                self.previews.push(ImagePreview::new(id, thumb));
            }
            Err(err) => log::error!("Failed to start saving the pasted image: {err}"),
        }
    }

    /// Pastes the paths of files copied in Finder or dropped on the pane, with a thumbnail for each
    /// image among them.
    pub fn paste_files(&mut self, paths: &[PathBuf], ctx: &egui::Context) {
        let paths: Vec<PathBuf> = paths.iter().map(|p| image_file::keep(p)).collect();
        // Right behind a word, an agent would read the first path as part of it.
        if self.is_agent() && screen_content::cursor_behind_word(&self.term.lock()) {
            self.send_input(b" ".to_vec());
        }
        let mode = *self.term.lock().mode();
        self.send_input(paste_bytes(&shell_paths(&paths), mode));
        let images: Vec<PathBuf> = paths.into_iter().filter(|p| image_file::is_image(p)).collect();
        for path in images.into_iter().rev().take(MAX_SHOWN).rev() {
            self.preview_file(path, ctx);
        }
    }

    fn preview_file(&mut self, path: PathBuf, ctx: &egui::Context) {
        let id = Uuid::new_v4();
        let (tx, thumb) = mpsc::channel();
        let (ctx, file) = (ctx.clone(), path.clone());
        let spawned = thread::Builder::new().name("image-preview".into()).spawn(move || {
            let scale = ctx.pixels_per_point();
            // One that can't be drawn drops the sender, which drops its preview.
            if let Some(image) = image_file::load(&file, (MAX_SIZE.max_elem() * scale) as u32) {
                let _ = tx.send(texture(&ctx, id, &image));
            }
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                let mut preview = ImagePreview::new(id, thumb);
                preview.path = Some(path);
                self.previews.push(preview);
            }
            Err(err) => log::error!("Failed to start drawing an image preview: {err}"),
        }
    }

    /// Typed or pasted input; while a pasted image is being saved it waits so it still lands
    /// after the image's path.
    pub fn send_input(&mut self, bytes: Vec<u8>) {
        self.note_escape(&bytes);
        self.note_draft(&bytes);
        // Enter sends the prompt and ⌃C clears it; either way its images are no longer in it.
        if matches!(bytes.as_slice(), b"\r" | b"\x03") {
            self.previews.iter_mut().for_each(ImagePreview::dismiss);
            self.reply_images.dismiss();
        }
        if self.queued.is_empty() {
            self.write(bytes);
        } else {
            self.queued.push_back(Queued::Input(bytes));
        }
    }

    /// Sends queued input in order, up to the first image that isn't saved yet.
    pub(super) fn flush_queued(&mut self) {
        while let Some(front) = self.queued.front() {
            let saved = match front {
                Queued::Input(_) => None,
                Queued::Image(id, rx) => match rx.try_recv() {
                    Ok(saved) => Some((*id, saved)),
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => {
                        Some((*id, Err(anyhow::anyhow!("image writer stopped"))))
                    }
                },
            };
            match (self.queued.pop_front(), saved) {
                (Some(Queued::Input(bytes)), _) => self.write(bytes),
                (_, Some((id, Ok(path)))) => {
                    self.write_paste(&format!("{} ", path.display()));
                    if let Some(preview) = self.previews.iter_mut().find(|p| p.id == id) {
                        preview.path = Some(path);
                    }
                }
                (_, Some((id, Err(err)))) => {
                    log::error!("Failed to save pasted image: {err:#}");
                    self.previews.retain(|p| p.id != id);
                }
                _ => {}
            }
        }
    }
}
