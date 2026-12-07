//! Git Plus's `WorkingFileRow`: file-type icon, name over its dimmed folder, `+a −d`, the
//! stage / unstage button (dimmed until the row is hovered or selected) and the status letter.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Galley, Rect, Response, Sense, Stroke, TextFormat, Ui, pos2, vec2,
};

use super::colors::{self, git_colors, radius};
use super::icons::{self, Icon};
use crate::git_plus::working_tree::{Area, ChangedFile};
use crate::ui::file_icon;

pub struct RowResponse {
    pub row: Response,
    /// The stage / unstage button was clicked.
    pub toggle: bool,
}

/// Two lines tall with the folder under the name, one without.
pub fn height(shows_folder: bool, file: &ChangedFile) -> f32 {
    if shows_folder && file.path.contains('/') { 38.0 } else { 26.0 }
}

pub fn show(ui: &mut Ui, file: &ChangedFile, selected: bool, shows_folder: bool) -> RowResponse {
    let (dir, name) = file.path.rsplit_once('/').unwrap_or(("", file.path.as_str()));
    let height = height(shows_folder, file);
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let hovered = row.hovered();
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(radius::S), crate::ui::design::selection_fill(ui));
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(radius::S), colors::row_hover(ui));
    }
    let secondary = colors::secondary(ui);
    // Right to left: status letter, stage button, line counts.
    let letter_rect = Rect::from_min_size(pos2(rect.right() - 8.0 - 14.0, rect.top()), vec2(14.0, height));
    let (letter, color) = status_letter(ui, file.status);
    painter.text(letter_rect.center(), Align2::CENTER_CENTER, letter, FontId::monospace(12.0), color);
    let button_rect =
        Rect::from_center_size(pos2(letter_rect.left() - 6.0 - 11.0, rect.center().y), vec2(22.0, 22.0));
    let mut right = button_rect.left() - 6.0;
    let counts = match (file.additions.unwrap_or(0), file.deletions.unwrap_or(0)) {
        (0, 0) => None,
        (adds, dels) => Some(format!("+{adds} −{dels}")),
    };
    if let Some(counts) = counts {
        let galley = painter.layout_no_wrap(counts, FontId::proportional(11.0), secondary);
        right -= galley.size().x;
        painter.galley(pos2(right, rect.center().y - galley.size().y / 2.0), galley, secondary);
        right -= 4.0;
    }
    let icon = Rect::from_center_size(pos2(rect.left() + 8.0 + 8.0, rect.center().y), vec2(16.0, 16.0));
    file_icon::paint(painter, icon, crate::file_icons::for_file(name));
    let text_left = icon.right() + 6.0;
    let width = (right - text_left).max(10.0);
    let deleted = file.status == 'D';
    let name_color = if deleted { secondary } else { ui.visuals().text_color() };
    let name_galley = truncated(ui, name, 13.0, name_color, width);
    let folder = match &file.old_path {
        Some(old) => format!("← {old}"),
        None => dir.to_string(),
    };
    let two_lines = height > 30.0;
    let name_top = if two_lines { rect.top() + 4.0 } else { rect.center().y - name_galley.size().y / 2.0 };
    let name_rect = Rect::from_min_size(pos2(text_left, name_top), name_galley.size());
    painter.galley(name_rect.min, name_galley, name_color);
    if deleted {
        painter.hline(name_rect.x_range(), name_rect.center().y, Stroke::new(1.0, secondary));
    }
    if two_lines {
        let folder_galley = truncated(ui, &folder, 11.0, secondary, width);
        painter.galley(pos2(text_left, name_rect.bottom() + 1.0), folder_galley, secondary);
    }
    let mut toggle = false;
    if matches!(file.area, Area::Staged | Area::Unstaged) {
        let (glyph, help) =
            if file.area == Area::Staged { (Icon::Minus, "Unstage") } else { (Icon::Plus, "Stage") };
        let mut child = ui.new_child(eframe::egui::UiBuilder::new().max_rect(button_rect).id_salt((
            "stage",
            &file.path,
            file.area as u8,
        )));
        // Always there, dimmed until the row is hovered or selected, so staging needn't be discovered.
        let opacity = if hovered || selected { 1.0 } else { 0.45 };
        toggle = icons::tinted_button(&mut child, glyph, help, secondary, opacity).clicked();
    }
    let tip = match &file.old_path {
        Some(old) => format!("{old} → {}", file.path),
        None => file.path.clone(),
    };
    RowResponse { row: row.on_hover_text_at_pointer(tip).interact(Sense::click()), toggle }
}

/// VS Code's letters as Git Plus shows them: untracked is `U`, a conflict `!`.
pub fn status_letter(ui: &Ui, status: char) -> (String, Color32) {
    let colors = git_colors(ui);
    let letter = match status {
        '?' => 'U',
        'U' => '!',
        other => other,
    };
    let color = match status {
        'A' | '?' => colors.added,
        'D' | 'U' => colors.deleted,
        'R' | 'C' => colors.renamed,
        _ => colors.modified,
    };
    (letter.to_string(), color)
}

/// One line of `text`, ending in "…" when wider than `width`.
pub fn truncated(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> Arc<Galley> {
    let mut job =
        LayoutJob::single_section(text.to_string(), TextFormat::simple(FontId::proportional(size), color));
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|f| f.layout_job(job))
}
