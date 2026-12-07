//! The diff's header, as Git Plus draws it: file icon, `folder/` + name and status letter; at the
//! right the whitespace pill, change navigation and the options menu.

use eframe::egui::{
    Align2, FontId, Id, Key, Modifiers, Popup, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2,
};

use super::colors::{self, spacing};
use super::file_row::{status_letter, truncated};
use super::icons::{self, Icon};
use crate::git_plus::working_tree::ChangedFile;

const HEADER: f32 = 38.0;

/// Icon, `folder/` + name, status letter; at the right the whitespace pill, `‹ 2/5 ›` and the
/// options menu. Returns the row to scroll to when a jump was asked for.
pub(super) fn show(
    ui: &mut Ui,
    salt: uuid::Uuid,
    file: &ChangedFile,
    ignore: &mut bool,
    starts: &[usize],
) -> Option<usize> {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::hover()).0;
    ui.painter().rect_filled(rect, 0.0, colors::header_background(ui));
    ui.painter().hline(rect.x_range(), rect.bottom(), eframe::egui::Stroke::new(1.0, colors::separator(ui)));
    let inner = rect.shrink2(vec2(spacing::M, 0.0));
    let (dir, name) = file.path.rsplit_once('/').unwrap_or(("", file.path.as_str()));
    let icon = Rect::from_center_size(pos2(inner.left() + 8.0, inner.center().y), vec2(16.0, 16.0));
    crate::ui::file_icon::paint(ui.painter(), icon, crate::file_icons::for_file(name));
    let mut x = icon.right() + spacing::S;
    let secondary = colors::secondary(ui);
    for (text, color) in [
        (if dir.is_empty() { String::new() } else { format!("{dir}/") }, secondary),
        (name.to_string(), ui.visuals().strong_text_color()),
    ] {
        let galley = truncated(ui, &text, 13.0, color, (inner.center().x - x).max(20.0));
        let width = galley.size().x;
        ui.painter().galley(pos2(x, inner.center().y - galley.size().y / 2.0), galley, color);
        x += width;
    }
    let (letter, color) = status_letter(ui, file.status);
    ui.painter().text(
        pos2(x + 8.0, inner.center().y),
        Align2::LEFT_CENTER,
        letter,
        FontId::monospace(12.0),
        color,
    );

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 2.0;
    let options = icons::button(&mut child, Icon::Settings, "Diff options");
    Popup::menu(&options).show(|ui| ui.checkbox(ignore, "Ignore Whitespace"));
    let jump_id = Id::unique(("git-diff-jump", salt, &file.path));
    let current: Option<usize> = child.data(|d| d.get_temp(jump_id));
    let mut step = 0;
    if starts.len() > 1 {
        child.add_space(spacing::S);
        if icons::button(&mut child, Icon::ChevronDown, "Next change (⌥⌘↓)").clicked() {
            step = 1;
        }
        let index = current.and_then(|c| starts.iter().position(|s| *s == c)).unwrap_or(0);
        child.label(RichText::new(format!("{}/{}", index + 1, starts.len())).size(11.5).color(secondary));
        if icons::button(&mut child, Icon::ChevronUp, "Previous change (⌥⌘↑)").clicked() {
            step = -1;
        }
    }
    if *ignore {
        child.add_space(spacing::S);
        pill(&mut child, Icon::EyeOff, "whitespace ignored")
            .on_hover_text("Hunk and line staging is off while whitespace is ignored");
    }
    let keys = Modifiers::COMMAND | Modifiers::ALT;
    if ui.input_mut(|i| i.consume_key(keys, Key::ArrowDown)) {
        step = 1;
    }
    if ui.input_mut(|i| i.consume_key(keys, Key::ArrowUp)) {
        step = -1;
    }
    let next = match (step, current) {
        (0, _) => return None,
        (1, None) => starts.first().copied(),
        (1, Some(c)) => starts.iter().copied().find(|&s| s > c).or(Some(c)),
        (_, Some(c)) => starts.iter().rev().copied().find(|&s| s < c).or(Some(c)),
        (_, None) => None,
    }?;
    ui.data_mut(|d| d.insert_temp(jump_id, next));
    Some(next)
}

/// Git Plus's `StatusPill`: a tinted capsule with an icon and a few words.
fn pill(ui: &mut Ui, icon: Icon, text: &str) -> eframe::egui::Response {
    let tint = colors::secondary(ui);
    eframe::egui::Frame::new()
        .fill(tint.gamma_multiply(0.14))
        .corner_radius(10)
        .inner_margin(eframe::egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                icons::show(ui, icon, 12.0, tint);
                ui.label(RichText::new(text).size(11.5).color(tint));
            });
        })
        .response
}
