//! Agent permissions for a repo: the allow, ask and deny rules and mode from each settings file
//! Claude Code reads there, each file a click away in the editor.

use eframe::egui::{Context, Id, Modal, RichText, ScrollArea, Ui};
use uuid::Uuid;

use super::Action;
use super::design::{self, TEXT_CAPTION, TEXT_SECONDARY};
use super::dialog_kit::{Tone, button};
use super::widgets::{glyph_button, muted, right_aligned, tag};
use crate::claude_permissions::Rules;

const WIDTH: f32 = 600.0;

pub struct PermissionsDialog {
    pub repo: Uuid,
    pub repo_name: String,
    pub rules: Vec<Rules>,
}

/// Returns whether the dialog stays open.
pub fn show(ctx: &Context, dialog: &PermissionsDialog, actions: &mut Vec<Action>) -> bool {
    let mut open = true;
    let frame = design::surface_frame(&ctx.global_style().visuals, 16);
    let modal = Modal::new(Id::unique("agent-permissions")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            let title = format!("Agent permissions · {}", dialog.repo_name);
            ui.label(RichText::new(title).size(design::TEXT_TITLE).strong());
            right_aligned(ui, |ui| {
                if glyph_button(ui, "×").on_hover_text("Close").clicked() {
                    open = false;
                }
            });
        });
        ScrollArea::vertical().max_height(480.0).auto_shrink([false, true]).show(ui, |ui| {
            for (index, rules) in dialog.rules.iter().enumerate() {
                if index > 0 {
                    design::divider(ui);
                }
                if file_section(ui, rules) {
                    actions.push(Action::OpenFile { repo: dialog.repo, path: rules.path.clone() });
                    open = false;
                }
            }
        });
        let note = "Deny wins over ask, ask over allow. Claude Code reads these when a session starts.";
        ui.label(RichText::new(note).size(TEXT_CAPTION).color(muted(ui)));
    });
    open && !modal.should_close()
}

/// One settings file: where it is, its mode and rules. Returns whether "Open" was clicked.
fn file_section(ui: &mut Ui, rules: &Rules) -> bool {
    let mut open = false;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        design::section_label(ui, rules.scope.label());
        right_aligned(ui, |ui| {
            if rules.exists {
                open = button(ui, "Open", Tone::Secondary).on_hover_text("Edit it in the editor").clicked();
            }
        });
    });
    let path = rules.path.display().to_string().replace(&home(), "~");
    ui.label(RichText::new(path).size(TEXT_CAPTION).color(muted(ui)).monospace());
    if rules.broken {
        let text = "Not valid JSON — Claude Code ignores this file.";
        ui.label(RichText::new(text).size(TEXT_SECONDARY).color(design::danger(ui)));
        return open;
    }
    if !rules.exists || rules.is_empty() {
        let text = if rules.exists { "No permission rules" } else { "No file" };
        ui.label(RichText::new(text).size(TEXT_SECONDARY).color(muted(ui)));
        return open;
    }
    if let Some(mode) = &rules.default_mode {
        let bypass = mode == "bypassPermissions";
        let color = if bypass { design::danger(ui) } else { ui.visuals().text_color() };
        let text =
            if bypass { format!("Mode: {mode} — asks for nothing") } else { format!("Mode: {mode}") };
        ui.label(RichText::new(text).size(TEXT_SECONDARY).color(color));
    }
    let lists = [
        ("Deny", &rules.deny, design::danger(ui)),
        ("Ask", &rules.ask, ui.visuals().warn_fg_color),
        ("Allow", &rules.allow, design::success(ui)),
    ];
    for (name, list, color) in lists.into_iter().filter(|(_, list, _)| !list.is_empty()) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = eframe::egui::vec2(4.0, 4.0);
            ui.label(RichText::new(format!("{name} {}", list.len())).size(TEXT_CAPTION).color(muted(ui)));
            for rule in list {
                tag(ui, rule, color);
            }
        });
    }
    open
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "\u{0}".into())
}
