//! The status bar's paperclip: attaches files to the active pane's conversation, and once it has
//! some counts them and lists them in a popup. Hovering an image there shows it large, a click
//! opens the file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui::{
    Align, CornerRadius, Id, Image, Label, Layout, Rect, RectAlign, Response, RichText, ScrollArea, Sense,
    TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::Action;
use super::context_menu::{Item, caption, divider};
use super::design::{self, RADIUS_CHIP, RADIUS_ROW, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, space};
use super::icons::Icon;
use super::widgets::{ago, human_size, icon_text_button, muted, row_sized};
use crate::chat_files::ChatFile;
use crate::file_icons;
use crate::keymap_hint::with_hint;
use crate::model::now_secs;
use crate::terminal::LoadedImage;

const WIDTH: f32 = 320.0;
const ROW_HEIGHT: f32 = 44.0;
/// Rows shown before the list scrolls.
const MAX_ROWS: f32 = 8.5;
const THUMB: f32 = 30.0;
/// Side a thumbnail is read at: larger than shown, as its middle is cut out.
const THUMB_SIDE: f32 = 64.0;
const LARGE_SIDE: f32 = 360.0;

/// Images read for the open popup, by path and the side they were read at.
type Images = Arc<Mutex<HashMap<(PathBuf, u32), LoadedImage>>>;

/// Draws the button for a conversation with `files`, newest first. Without any there is nothing to
/// list, so it goes straight to picking some.
pub fn show(ui: &mut Ui, files: &[ChatFile], actions: &mut Vec<Action>) {
    if files.is_empty() {
        let button = icon_text_button(ui, Icon::Attach, "Attach", TEXT_SECONDARY);
        if button.on_hover_text(with_hint("Attach files to this chat", "agent.attach")).clicked() {
            actions.push(Action::PickAttachments);
        }
        return;
    }
    let button = icon_text_button(ui, Icon::Attach, &files.len().to_string(), TEXT_SECONDARY)
        .on_hover_text("Attach files, or see those in this chat");
    let images_id = Id::unique("chat-files-images");
    let open = design::menu(ui, &button, WIDTH, RectAlign::TOP_START, |ui| {
        // As wide as the files' rows below it.
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            if Item::new(Icon::Attach, "Attach files…").command("agent.attach").clicked(ui) {
                actions.push(Action::PickAttachments);
                ui.close();
            }
        });
        divider(ui);
        caption(ui, "In this chat");
        let images: Images = ui.data_mut(|d| d.get_temp_mut_or_default::<Images>(images_id).clone());
        let height = ROW_HEIGHT * MAX_ROWS;
        ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
            let now = now_secs();
            for file in files {
                if row(ui, file, now, &images) {
                    actions.push(Action::OpenUrl(file.path.to_string_lossy().into_owned()));
                    ui.close();
                }
            }
        });
    });
    // Read again when next opened: files change, and textures take memory.
    if open.is_none() {
        ui.data_mut(|d| d.remove::<Images>(images_id));
    }
}

/// A file's row; returns whether it was clicked. One that is gone is greyed and does nothing.
fn row(ui: &mut Ui, file: &ChatFile, now: u64, images: &Images) -> bool {
    let visible = ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, vec2(WIDTH, ROW_HEIGHT)));
    if !visible {
        ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
        return false;
    }
    let found = file.path.metadata().ok();
    let when = match ago(file.added, now).as_str() {
        "" => None,
        "now" => Some("just now".to_string()),
        ago => Some(format!("{ago} ago")),
    };
    let what = match &found {
        Some(meta) if meta.is_dir() => Some("Folder".to_string()),
        Some(meta) => Some(human_size(meta.len())),
        None => Some("no longer on disk".to_string()),
    };
    let details = when.into_iter().chain(what).collect::<Vec<_>>().join(" · ");
    let is_image = found.is_some() && LoadedImage::is_image(&file.path);
    let response = ui
        .add_enabled_ui(found.is_some(), |ui| {
            let (response, ()) = row_sized(ui, false, 0.0, ROW_HEIGHT, |ui| {
                ui.spacing_mut().item_spacing = vec2(space::M, 2.0);
                let (slot, _) = ui.allocate_exact_size(Vec2::splat(THUMB), Sense::hover());
                let drawn = is_image && thumbnail(ui, slot, &file.path, images);
                if !drawn {
                    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                    let folder = found.as_ref().is_some_and(|m| m.is_dir());
                    let icon =
                        if folder { file_icons::for_folder(&name, false) } else { file_icons::for_file(&name) };
                    super::file_icon::paint(ui.painter(), slot.shrink(5.0), icon);
                }
                labels(ui, &display_name(&file.path), &details);
            });
            response
        })
        .inner;
    if is_image {
        large_view(&response, &file.path, images);
    } else {
        response.clone().on_hover_text(file.path.display().to_string());
    }
    response.clicked()
}

/// The name over the details, both centred in the row.
fn labels(ui: &mut Ui, name: &str, details: &str) {
    let rest = ui.available_rect_before_wrap();
    let text = Rect::from_center_size(rest.center(), vec2(rest.width(), 34.0));
    let layout = Layout::top_down(Align::Min);
    ui.scope_builder(UiBuilder::new().max_rect(text).layout(layout), |ui| {
        ui.add(Label::new(RichText::new(name).size(TEXT_BODY)).selectable(false).truncate());
        let details = RichText::new(details).size(TEXT_CAPTION).color(muted(ui));
        ui.add(Label::new(details).selectable(false).truncate());
    });
}

/// A pasted image's file has a name Repodeck or Claude Code made up ("image-<hash>.png"), which
/// says nothing.
fn display_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let hash = stem.strip_prefix("image-").unwrap_or_default();
    let hashed = hash.len() >= 32 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    if hashed || path.starts_with(crate::clipboard_image::paste_dir()) {
        return "Pasted image".into();
    }
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Draws the middle of the image in `slot`; returns whether it can be drawn, or may be yet.
fn thumbnail(ui: &Ui, slot: Rect, path: &Path, images: &Images) -> bool {
    let Some(read) = texture(ui, path, THUMB_SIDE, images) else { return false };
    if let Some(texture) = read {
        let size = texture.size_vec2();
        let middle = Rect::from_center_size(pos2(0.5, 0.5), Vec2::splat(size.min_elem()) / size);
        let radius = CornerRadius::same(RADIUS_CHIP);
        Image::new(&texture).uv(middle).corner_radius(radius).paint_at(ui, slot);
    }
    true
}

fn large_view(response: &Response, path: &Path, images: &Images) {
    response.clone().on_hover_ui(|ui| {
        let Some(Some(texture)) = texture(ui, path, LARGE_SIDE, images) else { return };
        let size = texture.size_vec2() / ui.pixels_per_point();
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        Image::new(&texture).corner_radius(CornerRadius::same(RADIUS_ROW)).paint_at(ui, rect);
    });
}

/// The image at `path` read at `side`, or `Some(None)` while it is being read. `None` for one that
/// can't be.
fn texture(ui: &Ui, path: &Path, side: f32, images: &Images) -> Option<Option<TextureHandle>> {
    let mut images = images.lock().ok()?;
    let image = images
        .entry((path.to_path_buf(), side as u32))
        .or_insert_with(|| LoadedImage::load(path.to_path_buf(), side, ui.ctx()));
    image.update().then(|| image.texture.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_made_up_name_is_not_shown() {
        let hash = "7d71cc8538e7ee131fe17e6f42a0c4b1";
        assert_eq!(display_name(Path::new(&format!("/t/image-{hash}.png"))), "Pasted image");
        assert_eq!(display_name(&crate::clipboard_image::paste_dir().join("paste-1.png")), "Pasted image");
        assert_eq!(display_name(Path::new("/t/image-final.png")), "image-final.png");
    }
}
