//! What an agent's last turn changed: its prompt, then each file with lines added and removed; a
//! click opens the file's diff.

use eframe::egui::{
    Align, Context, CornerRadius, CursorIcon, Id, Label, Layout, Modal, RichText, ScrollArea, Sense, Ui,
    UiBuilder, vec2,
};
use uuid::Uuid;

use super::Action;
use super::design::{self, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, empty_state};
use super::file_icon;
use super::widgets::{glyph_button, muted, right_aligned};
use crate::turn_changes::{FileChange, TurnSummary};

const WIDTH: f32 = 560.0;
const ROW: f32 = 28.0;

/// Draws the changes of `summary` (none yet when `None`); returns whether it stays open.
pub fn show(
    ctx: &Context,
    title: &str,
    repo: Uuid,
    summary: Option<&TurnSummary>,
    actions: &mut Vec<Action>,
) -> bool {
    let mut open = true;
    let frame = design::surface_frame(&ctx.global_style().visuals, 16);
    let modal = Modal::new(Id::unique("turn-changes")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Last turn · {title}")).size(design::TEXT_TITLE).strong());
            right_aligned(ui, |ui| {
                if glyph_button(ui, "×").on_hover_text("Close").clicked() {
                    open = false;
                }
            });
        });
        let Some(summary) = summary else {
            empty_state(ui, "No finished turn yet — its changes show here once the agent is done");
            return;
        };
        if let Some(prompt) = summary.prompt.as_ref().filter(|p| p.as_str() != title) {
            let prompt = RichText::new(format!("“{prompt}”")).size(TEXT_SECONDARY).italics();
            ui.add(Label::new(prompt.color(ui.visuals().text_color())).truncate());
        }
        let ago = super::widgets::ago(summary.finished_at, crate::model::now_secs());
        let line = format!("{} · finished {ago}", summary.short());
        ui.label(RichText::new(line).size(TEXT_CAPTION).color(muted(ui)));
        ui.add_space(2.0);
        ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for file in &summary.files {
                if file_row(ui, file).clicked() {
                    actions.push(Action::OpenDiff { repo, path: summary.root.join(&file.path) });
                    open = false;
                }
            }
        });
        let note = "Counts every change in the checkout during the turn, including other agents' and yours.";
        ui.label(RichText::new(note).size(TEXT_CAPTION).color(muted(ui)));
    });
    open && !modal.should_close()
}

/// A file's icon, name and folder, with its counts at the right.
fn file_row(ui: &mut Ui, file: &FileChange) -> eframe::egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(design::RADIUS_ROW),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    let (folder, name) = match file.path.rsplit_once('/') {
        Some((folder, name)) => (folder, name),
        None => ("", file.path.as_str()),
    };
    let mut row = ui.new_child(
        UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 0.0))).layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    right_aligned(&mut row, |ui| {
        match (file.added, file.removed) {
            (Some(added), Some(removed)) => {
                ui.label(RichText::new(format!("−{removed}")).size(TEXT_SECONDARY).color(design::danger(ui)));
                ui.label(RichText::new(format!("+{added}")).size(TEXT_SECONDARY).color(design::success(ui)));
            }
            _ => _ = ui.label(RichText::new("binary").size(TEXT_CAPTION).color(muted(ui))),
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            file_icon::show(ui, 15.0, name, false, false);
            ui.add(Label::new(RichText::new(name).size(TEXT_BODY)).truncate().selectable(false));
            ui.add(
                Label::new(RichText::new(folder).size(TEXT_CAPTION).color(muted(ui)))
                    .truncate()
                    .selectable(false),
            );
        });
    });
    response.on_hover_text(&file.path).on_hover_cursor(CursorIcon::PointingHand)
}
