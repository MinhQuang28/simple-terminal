//! The commit box's fields, as Git Plus draws them: the summary with the Conventional Commit
//! prefix menu inside it, the description that grows while used, and the Co-author menu.

use eframe::egui::{
    CornerRadius, FontId, Id, Popup, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, vec2,
};

use super::colors::{self, radius, spacing};
use super::commit_box::Defaults;
use super::icons::{self, Icon};
use crate::git_plus::commit::{self, Draft};
use crate::model::Repo;
use crate::ui::design::{TEXT_BODY, TEXT_SECONDARY};

const PREFIXES: &[&str] =
    &["feat", "fix", "docs", "refactor", "perf", "test", "build", "ci", "chore", "style", "revert"];

/// The rounded field Git Plus puts both message parts in.
fn field_frame(ui: &Ui, rect: Rect, focused: bool) {
    let stroke = if focused { colors::accent(ui) } else { colors::separator(ui) };
    let r = CornerRadius::same(radius::S);
    ui.painter().rect(rect, r, colors::context_line(ui), Stroke::new(1.0, stroke), StrokeKind::Inside);
}

pub(super) fn summary(ui: &mut Ui, repo: &Repo, draft: &mut Draft, defaults: &Defaults) {
    let id = Id::unique(("git-summary", repo.id));
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover()).0;
    field_frame(ui, rect, ui.memory(|m| m.has_focus(id)));
    let text = rect.shrink2(vec2(spacing::S, 0.0)).with_max_x(rect.right() - 30.0);
    let edit = TextEdit::singleline(&mut draft.summary)
        .id(id)
        .frame(eframe::egui::Frame::NONE)
        .hint_text("Summary (required)")
        .font(FontId::proportional(TEXT_BODY))
        .desired_width(text.width());
    ui.put(text.shrink2(vec2(0.0, 6.0)), edit);
    let tag_rect = Rect::from_center_size(rect.right_center() - vec2(17.0, 0.0), vec2(22.0, 22.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(tag_rect));
    let tag =
        icons::tinted_button(&mut child, Icon::Tag, "Conventional Commit prefix", colors::accent(ui), 1.0);
    Popup::menu(&tag).show(|ui| {
        for prefix in PREFIXES {
            if ui.button(format!("{prefix}:")).clicked() {
                draft.summary = with_prefix(&draft.summary, prefix);
            }
        }
        let has_default = !defaults.summary.is_empty() || !defaults.description.is_empty();
        ui.separator();
        let reset = ui.add_enabled(has_default, eframe::egui::Button::new("Use Default Message"));
        if reset.on_disabled_hover_text("Set one in Settings → Git").clicked() {
            (draft.summary, draft.description) = (defaults.summary.into(), defaults.description.into());
        }
    });
}

/// One line until it is used, so the file list keeps the room.
pub(super) fn description(ui: &mut Ui, repo: &Repo, draft: &mut Draft) {
    let id = Id::unique(("git-description", repo.id));
    let focused = ui.memory(|m| m.has_focus(id));
    let height = if focused || !draft.description.is_empty() { 64.0 } else { 30.0 };
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()).0;
    field_frame(ui, rect, focused);
    let edit = TextEdit::multiline(&mut draft.description)
        .id(id)
        .frame(eframe::egui::Frame::NONE)
        .hint_text("Description")
        .font(FontId::proportional(TEXT_SECONDARY))
        .desired_width(rect.width() - 2.0 * spacing::S);
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(spacing::S, 6.0))));
    eframe::egui::ScrollArea::vertical().id_salt(id).show(&mut child, |ui| ui.add(edit));
}

/// Replaces an existing `type:` / `type(scope):` / `type!:` prefix, or adds one.
pub fn with_prefix(summary: &str, prefix: &str) -> String {
    let rest = match summary.split_once(':') {
        Some((head, rest))
            if PREFIXES.iter().any(|p| head.trim_end_matches('!').split('(').next() == Some(*p)) =>
        {
            rest.trim()
        }
        _ => summary.trim(),
    };
    format!("{prefix}: {rest}")
}

pub(super) fn co_author_menu(ui: &mut Ui, draft: &mut Draft, authors: &[String]) {
    let response = co_author_button(ui);
    Popup::menu(&response).show(|ui| {
        if authors.is_empty() {
            ui.label(RichText::new("No other authors in recent history").color(colors::secondary(ui)));
        }
        for author in authors {
            if ui.button(author).clicked() {
                draft.description = commit::with_co_author(&draft.description, author);
            }
        }
    });
}

/// "Co-author ⌄" in an outlined pill, so it reads as the menu button it is.
fn co_author_button(ui: &mut Ui) -> eframe::egui::Response {
    let accent = colors::accent(ui);
    let label = ui.painter().layout_no_wrap("Co-author".into(), FontId::proportional(TEXT_SECONDARY), accent);
    let (icon, chevron, gap) = (15.0, 11.0, 4.0);
    let width = spacing::S + icon + gap + label.size().x + gap + chevron + spacing::S;
    let height = crate::ui::widgets::SMALL_PILL_HEIGHT;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = response.hovered() || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    let fill = if hovered { accent.gamma_multiply(0.12) } else { eframe::egui::Color32::TRANSPARENT };
    let stroke = Stroke::new(1.0, accent.gamma_multiply(if hovered { 0.6 } else { 0.35 }));
    ui.painter().rect(rect, CornerRadius::same((height / 2.0) as u8), fill, stroke, StrokeKind::Inside);
    let mut x = rect.left() + spacing::S;
    icons::paint(ui, Rect::from_center_size(eframe::egui::pos2(x + icon / 2.0, rect.center().y), vec2(icon, icon)), Icon::UserPlus, accent);
    x += icon + gap;
    let text_top = rect.center().y - label.size().y / 2.0;
    let label_width = label.size().x;
    ui.painter().galley(eframe::egui::pos2(x, text_top), label, accent);
    x += label_width + gap;
    let at = eframe::egui::pos2(x + chevron / 2.0, rect.center().y);
    icons::paint(ui, Rect::from_center_size(at, vec2(chevron, chevron)), Icon::ChevronDown, accent);
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}
