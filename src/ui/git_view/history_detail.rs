//! The History tab's commit: Git Plus's `CommitDetailView` header (subject, full message on
//! demand, author, SHA with copy, date, line totals) over the selected file's diff; and the
//! commit's files under the commit list.

use eframe::egui::{Rect, RichText, ScrollArea, Sense, Stroke, Ui, vec2};

use super::colors::{self, git_colors};
use super::diff_lines;
use super::diff_pane;
use super::file_row;
use super::icons::{self, Icon};
use crate::git_view_history::History;
use crate::model::Repo;
use crate::ui::context_menu::Item;
use crate::ui::design::{TEXT_BODY, TEXT_SECONDARY, TEXT_TITLE};

/// "N changed files" and the commit's files; clicking one shows its diff.
pub fn files(ui: &mut Ui, repo: &Repo, h: &mut History) {
    let Some(files) = h.detail.files.clone() else {
        ui.label(RichText::new("Loading…").color(colors::secondary(ui)));
        return;
    };
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover()).0;
    ui.painter().rect_filled(rect, 0.0, colors::header_background(ui));
    let label = match files.len() {
        1 => "1 changed file".to_string(),
        n => format!("{n} changed files"),
    };
    ui.painter().text(
        rect.center(),
        eframe::egui::Align2::CENTER_CENTER,
        label,
        eframe::egui::FontId::proportional(12.5),
        ui.visuals().text_color(),
    );
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, colors::separator(ui)));
    ScrollArea::vertical().id_salt(("git-commit-files", repo.id)).auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for file in &files {
            let selected = h.detail.file.as_deref() == Some(file.path.as_str());
            let row = file_row::show(ui, file, selected, true).row;
            if row.clicked() {
                h.detail.file = Some(file.path.clone());
            }
            row.context_menu(|ui| {
                if Item::new(Icon::Copy, "Copy Path").clicked(ui) {
                    ui.ctx().copy_text(file.path.clone());
                }
            });
        }
    });
}

/// The commit's header and the selected file's diff, read-only.
pub fn show(ui: &mut Ui, repo: &Repo, h: &mut History) {
    let Some(commit) = h.selected_commit().cloned() else {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 2.0 - 20.0);
            ui.label(
                RichText::new("No Commit Selected").size(TEXT_TITLE).strong().color(colors::secondary(ui)),
            );
        });
        return;
    };
    let full_id = ui.scope_id().with(("git-commit-full", repo.id));
    let mut full: bool = ui.data(|d| d.get_temp(full_id).unwrap_or(false));
    let before = ui.cursor().top();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&commit.subject).size(TEXT_TITLE).strong());
                if !h.detail.body.trim().lines().skip(1).all(|l| l.trim().is_empty()) {
                    let (icon, help) = if full {
                        (Icon::ChevronUp, "Hide full message")
                    } else {
                        (Icon::ChevronDown, "Show full message")
                    };
                    if icons::button(ui, icon, help).clicked() {
                        full = !full;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let secondary = colors::secondary(ui);
                ui.label(RichText::new(&commit.author).size(12.0));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.label(RichText::new(&commit.short).size(12.0).monospace());
                    if icons::button(ui, Icon::Copy, "Copy SHA").clicked() {
                        ui.ctx().copy_text(commit.hash.clone());
                    }
                });
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                ui.label(
                    RichText::new(crate::ui::widgets::ago(commit.time.max(0) as u64, now))
                        .size(12.0)
                        .color(secondary),
                );
                if let Some(files) = &h.detail.files {
                    let adds: u32 = files.iter().filter_map(|f| f.additions).sum();
                    let dels: u32 = files.iter().filter_map(|f| f.deletions).sum();
                    let colors = git_colors(ui);
                    ui.label(RichText::new(format!("+{adds}")).size(12.0).color(colors.added));
                    ui.label(RichText::new(format!("−{dels}")).size(12.0).color(colors.deleted));
                }
            });
            if full {
                let body = h.detail.body.split_once('\n').map_or("", |(_, b)| b.trim());
                ui.add(eframe::egui::Label::new(RichText::new(body).size(TEXT_SECONDARY)).selectable(true));
            }
        });
    });
    ui.add_space(10.0);
    ui.data_mut(|d| d.insert_temp(full_id, full));
    let line = Rect::from_min_max(eframe::egui::pos2(ui.max_rect().left(), before), ui.cursor().left_top());
    ui.painter().hline(ui.max_rect().x_range(), line.bottom(), Stroke::new(1.0, colors::separator(ui)));
    let Some(file) = h.selected_file().cloned() else {
        if h.detail.files.as_ref().is_some_and(Vec::is_empty) {
            ui.label(
                RichText::new("This commit changes no files.").size(TEXT_BODY).color(colors::secondary(ui)),
            );
        }
        return;
    };
    let Some(raw) = h.detail.diff.clone() else { return };
    let rows = diff_lines::parse(&raw);
    let mut ignore = h.detail.ignore_whitespace;
    diff_pane::body(ui, repo.id, &file, &rows, &mut ignore, false, &Default::default());
    h.detail.ignore_whitespace = ignore;
}
