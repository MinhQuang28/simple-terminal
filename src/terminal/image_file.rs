//! Image files pasted or dropped into a pane: which files are images, their thumbnails, and
//! screenshots macOS is about to take away.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use eframe::egui::ColorImage;

use crate::{app_icon, clipboard_image};

const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "tiff", "tif", "bmp"];
const TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn is_image(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
    EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(extension))
}

/// The image at `path` at most `side` pixels wide and high, as Quick Look draws it: it reads every
/// format macOS does and turns photos upright. Runs a process, so call it off the UI thread.
pub(super) fn load(path: &Path, side: u32) -> Option<ColorImage> {
    // qlmanage never returns for a file that isn't there.
    if !path.is_file() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("repodeck-thumb-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).ok()?;
    let drawn = Command::new("/usr/bin/qlmanage")
        .args(["-t", "-s", &side.to_string(), "-o"])
        .args([dir.as_path(), path])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let png = drawn.ok().and_then(finish).and_then(|()| {
        let entry = fs::read_dir(&dir).ok()?.flatten().next()?;
        fs::read(entry.path()).ok()
    });
    let _ = fs::remove_dir_all(&dir);
    app_icon::decode(&png?)
}

/// The width and height in pixels of the image at `path`. Runs a process, as [`load`] does.
pub(super) fn dimensions(path: &Path) -> Option<(u32, u32)> {
    let sips = Command::new("/usr/bin/sips")
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&sips.stdout);
    let side = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name)?.trim().parse().ok());
    Some((side("pixelWidth:")?, side("pixelHeight:")?))
}

/// Waits for `child`, killing it when it takes longer than any image should.
fn finish(mut child: Child) -> Option<()> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return status.success().then_some(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// A path for `path` that stays readable. The floating thumbnail of a new screenshot (⇧⌘4) is
/// dropped as a temporary file only this app may read, gone within seconds, so it is copied beside
/// the pasted images.
pub(super) fn keep(path: &Path) -> PathBuf {
    if !is_temporary_screenshot(path) {
        return path.to_path_buf();
    }
    clipboard_image::keep_copy(path).unwrap_or_else(|err| {
        log::error!("Failed to keep the dropped screenshot: {err:#}");
        path.to_path_buf()
    })
}

/// macOS hands such a screenshot over in a `TemporaryItems/NSIRD_*` folder.
fn is_temporary_screenshot(path: &Path) -> bool {
    let name = |p: &Path| p.file_name().and_then(|n| n.to_str()).map(str::to_string).unwrap_or_default();
    is_image(path)
        && path.ancestors().skip(1).any(|dir| {
            name(dir).starts_with("NSIRD_") && dir.parent().is_some_and(|p| name(p) == "TemporaryItems")
        })
}

#[cfg(test)]
#[path = "image_file_tests.rs"]
mod tests;
