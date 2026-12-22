//! The images an agent's finished reply mentions, read off the reply's own text: on screen a long
//! path is broken across lines, and agents wrap paths in Markdown.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::Context;

use super::image_file;
use super::links;
use super::loaded_image::LoadedImage;
use crate::agent_events::Reply;
use crate::pasteboard_files::url_path;

/// Images of one reply that get a thumbnail; the strip counts the rest.
const MAX_IMAGES: usize = 8;
/// Words of a file name with spaces in it.
const MAX_WORDS: usize = 12;
/// Side the thumbnails are read at, in points: larger than shown, as their middle is cut out.
const THUMB_SIDE: f32 = 64.0;
const FADE_IN: Duration = Duration::from_millis(180);
const FADE_OUT: Duration = Duration::from_millis(280);

/// The images of the agent's last reply, from when it finished until the next prompt.
#[derive(Default)]
pub(super) struct ReplyImages {
    /// A reply not looked through yet, as that waits for the pane to be on screen.
    reply: Option<Reply>,
    pub(super) images: Vec<LoadedImage>,
    /// How many more the reply mentioned.
    pub(super) more: usize,
    shown: Option<Instant>,
    leaving: Option<Instant>,
}

impl ReplyImages {
    /// The agent finished another turn: its images replace the last one's.
    pub(super) fn replied(&mut self, reply: Reply) {
        *self = Self { reply: Some(reply), ..Self::default() };
    }

    pub(super) fn dismiss(&mut self) {
        self.reply = None;
        self.leaving.get_or_insert_with(Instant::now);
    }

    /// Reads what is still to be read. Returns whether there is anything to show.
    pub(super) fn update(&mut self, cwd: &Path, ctx: &Context) -> bool {
        if let Some(Reply { text, cwd: told }) = self.reply.take() {
            let mut paths = image_paths(&text, told.as_deref().unwrap_or(cwd));
            self.more = paths.len().saturating_sub(MAX_IMAGES);
            paths.truncate(MAX_IMAGES);
            self.images = paths.into_iter().map(|path| LoadedImage::load(path, THUMB_SIDE, ctx)).collect();
        }
        self.images.retain_mut(LoadedImage::update);
        if self.leaving.is_some_and(|at| self.shown.is_none() || at.elapsed() >= FADE_OUT) {
            *self = Self::default();
        }
        // Shown whole, rather than growing as each thumbnail arrives.
        if self.images.is_empty() || (self.shown.is_none() && self.images.iter().any(|i| i.texture.is_none())) {
            return false;
        }
        self.shown.get_or_insert_with(Instant::now);
        true
    }

    /// How visible the strip is, 0 to 1, eased at both ends.
    pub(super) fn presence(&self) -> f32 {
        let Some(since) = self.shown else { return 0.0 };
        let entering = since.elapsed().as_secs_f32() / FADE_IN.as_secs_f32();
        let left = self.leaving.map_or(1.0, |at| 1.0 - at.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32());
        1.0 - (1.0 - entering.min(left).clamp(0.0, 1.0)).powi(3)
    }

    pub(super) fn leaving(&self) -> bool {
        self.leaving.is_some()
    }
}

/// The image files `text` names that exist, in order and once each; relative ones are in `cwd`.
fn image_paths(text: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for line in text.lines() {
        for (dot, _) in line.match_indices('.') {
            let Some(end) = extension_end(line, dot) else { continue };
            // The shortest run of words before the extension that names a file: names have spaces.
            let starts = line[..dot].char_indices().rev().filter(|(_, c)| starts_path(*c));
            let starts = starts.map(|(i, c)| i + c.len_utf8()).chain([0]).take(MAX_WORDS);
            let path = starts.filter(|start| *start < dot).find_map(|start| resolve(&line[start..end], cwd));
            if let Some(path) = path.filter(|path| !found.contains(path)) {
                found.push(path);
            }
        }
    }
    found
}

/// Where the image extension starting at the dot ends, if it is one.
fn extension_end(line: &str, dot: usize) -> Option<usize> {
    let rest = &line[dot + 1..];
    let end = dot + 1 + rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
    image_file::is_image(Path::new(&format!("x{}", &line[dot..end]))).then_some(end)
}

/// Whether a path may start after `c`.
fn starts_path(c: char) -> bool {
    c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | '[' | '<' | '*' | '|' | '=' | ':' | '“' | '‘')
}

fn resolve(name: &str, cwd: &Path) -> Option<PathBuf> {
    let path = links::expand(name, cwd)?;
    if path.is_file() {
        // Without the "./" some are written with.
        return Some(path.components().collect());
    }
    // Links in Markdown write a space as "%20".
    let decoded = name.contains('%').then(|| url_path(&format!("file://{}", path.display())))??;
    decoded.is_file().then_some(decoded)
}

#[cfg(test)]
#[path = "reply_images_tests.rs"]
mod tests;
