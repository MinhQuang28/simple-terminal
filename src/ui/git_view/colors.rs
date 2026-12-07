//! Git Plus's palette (GitHub Desktop's): status letters and diff lines, each
//! in a light and a dark variant picked by the current visuals.

use eframe::egui::{Color32, Ui};

pub struct GitColors {
    pub modified: Color32,
    pub added: Color32,
    pub deleted: Color32,
    pub renamed: Color32,
    pub conflict: Color32,
    pub added_line: Color32,
    pub added_gutter: Color32,
    pub removed_line: Color32,
    pub removed_gutter: Color32,
    pub hunk_line: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const LIGHT: GitColors = GitColors {
    modified: hex(0x9a6700),
    added: hex(0x1a7f37),
    deleted: hex(0xcb2431),
    renamed: hex(0x0366d6),
    conflict: hex(0xbc4c00),
    added_line: hex(0xe6ffec),
    added_gutter: hex(0xccffd8),
    removed_line: hex(0xffebe9),
    removed_gutter: hex(0xffd7d5),
    hunk_line: hex(0xeef5ff),
};

const DARK: GitColors = GitColors {
    modified: hex(0xd8b64a),
    added: hex(0x3fb950),
    deleted: hex(0xf85149),
    renamed: hex(0x58a6ff),
    conflict: hex(0xf0883e),
    added_line: hex(0x0f3b1d),
    added_gutter: hex(0x0b2e16),
    removed_line: hex(0x4a1215),
    removed_gutter: hex(0x3a0d10),
    hunk_line: hex(0x1d2633),
};

pub fn git_colors(ui: &Ui) -> &'static GitColors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

/// Git Plus's surface tones: shades of the text colour over the window, so they follow the theme.
fn shade(ui: &Ui, amount: f32) -> Color32 {
    ui.visuals().text_color().gamma_multiply(amount)
}

/// `.secondary`: captions, folders, line numbers, idle icons.
pub fn secondary(ui: &Ui) -> Color32 {
    crate::ui::widgets::muted(ui)
}

pub fn bar_hover(ui: &Ui) -> Color32 {
    shade(ui, 0.07)
}

pub fn row_hover(ui: &Ui) -> Color32 {
    shade(ui, 0.05)
}

/// Fill of a `.panel()` block, a step above the window.
pub fn panel_background(ui: &Ui) -> Color32 {
    shade(ui, 0.025)
}

/// Section and diff headers.
pub fn header_background(ui: &Ui) -> Color32 {
    shade(ui, 0.045)
}

pub fn separator(ui: &Ui) -> Color32 {
    crate::ui::design::hairline(ui)
}

/// Text fields and unchanged diff lines: the editor background.
pub fn context_line(ui: &Ui) -> Color32 {
    ui.visuals().extreme_bg_color
}

pub fn gutter(ui: &Ui) -> Color32 {
    shade(ui, 0.035)
}

pub fn accent(ui: &Ui) -> Color32 {
    crate::ui::widgets::accent(ui)
}

/// Spacing (4-point grid) and corner radii from Git Plus's `theme.swift`.
pub mod spacing {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
}

pub mod radius {
    pub const S: u8 = 6;
    pub const L: u8 = 14;
}
