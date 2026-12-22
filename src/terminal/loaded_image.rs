//! An image file read into a texture off the UI thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui::{Context, TextureHandle, TextureOptions, Vec2};

use super::image_file;
use super::image_preview::fit;

pub struct LoadedImage {
    pub path: PathBuf,
    pending: Option<Receiver<TextureHandle>>,
    /// The image, once read.
    pub texture: Option<TextureHandle>,
}

impl LoadedImage {
    /// Whether `path` is named as an image is.
    pub fn is_image(path: &Path) -> bool {
        image_file::is_image(path)
    }

    /// Starts reading the image at `path`, at most `side` points wide and high.
    pub fn load(path: PathBuf, side: f32, ctx: &Context) -> Self {
        let (tx, pending) = mpsc::channel();
        let (ctx, file) = (ctx.clone(), path.clone());
        let spawned = thread::Builder::new().name("load-image".into()).spawn(move || {
            let side = side * ctx.pixels_per_point();
            // One that can't be drawn drops the sender, which `update` tells.
            if let Some(image) = image_file::load(&file, side as u32) {
                let name = format!("image:{}", file.display());
                let small = fit(&image, Vec2::splat(side));
                let _ = tx.send(ctx.load_texture(name, small, TextureOptions::LINEAR));
            }
            drop(tx);
            ctx.request_repaint();
        });
        if let Err(err) = spawned {
            log::error!("Failed to start reading an image: {err}");
        }
        Self { path, pending: Some(pending), texture: None }
    }

    /// Takes in the image when it is ready. Returns whether there is one or may still be.
    pub fn update(&mut self) -> bool {
        match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(texture)) => (self.texture, self.pending) = (Some(texture), None),
            Some(Err(TryRecvError::Disconnected)) => self.pending = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        self.texture.is_some() || self.pending.is_some()
    }
}
