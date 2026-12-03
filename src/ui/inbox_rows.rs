//! One notice in the notifications list: a tinted badge saying what kind it is, a title in words,
//! when, where it came from, and up to two lines of what was said. Unread ones are lit.

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align, Align2, Color32, CornerRadius, FontId, Label, Layout, Response, RichText, Sense, Shape,
    TextFormat, Ui, UiBuilder, vec2,
};

use super::agent_status;
use super::design::{self, RADIUS_ROW, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, selection_fill};
use super::widgets::{accent, ago, muted};
use crate::agent_events::AgentStatus;
use crate::inbox::Notice;

const BADGE: f32 = 26.0;

/// What a notice is, for its badge and title.
struct Kind {
    glyph: &'static str,
    title: String,
    color: Color32,
}

fn kind(ui: &Ui, notice: &Notice) -> Kind {
    let color = agent_status::color(ui, notice.status);
    let (glyph, title) = match (notice.label.as_str(), notice.status) {
        ("Notification", _) => return Kind { glyph: "i", title: "Message".into(), color: accent(ui) },
        (label, AgentStatus::Error) if label.starts_with("Command") => ("✕", label.to_string()),
        (label, _) if label.starts_with("Command") => ("✓", label.to_string()),
        ("Done", _) => ("✓", "Finished".into()),
        ("Error", _) => ("✕", "Failed".into()),
        (_, AgentStatus::NeedsApproval) => ("!", "Needs approval".into()),
        (_, AgentStatus::NeedsInput) => ("?", "Waiting for you".into()),
        (label, AgentStatus::Error) => ("✕", label.to_string()),
        (label, _) => ("•", label.to_string()),
    };
    Kind { glyph, title, color }
}

pub fn notice_row(ui: &mut Ui, notice: &Notice, now: u64) -> Response {
    let background = ui.painter().add(Shape::Noop);
    let kind = kind(ui, notice);
    let builder = UiBuilder::new().sense(Sense::click()).layout(Layout::left_to_right(Align::Min));
    let response = ui
        .scope_builder(builder, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(9.0);
                badge(ui, &kind, notice.read);
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(8.0);
                ui.set_width(ui.available_width() - 8.0);
                title_line(ui, notice, &kind, now);
                if !notice.title.is_empty() {
                    let place = RichText::new(&notice.title).size(TEXT_CAPTION).color(muted(ui));
                    ui.add(Label::new(place).truncate().selectable(false));
                }
                if !notice.detail.is_empty() {
                    ui.add_space(1.0);
                    ui.add(Label::new(detail(ui, &notice.detail, notice.read)).selectable(false));
                }
                ui.add_space(8.0);
            });
        })
        .response;
    let fill = match (response.hovered(), notice.read) {
        (true, _) => ui.visuals().widgets.hovered.weak_bg_fill,
        (false, false) => selection_fill(ui).gamma_multiply(0.35),
        (false, true) => Color32::TRANSPARENT,
    };
    ui.painter().set(background, Shape::rect_filled(response.rect, CornerRadius::same(RADIUS_ROW), fill));
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// A round badge tinted in the kind's color, its glyph in the color itself.
fn badge(ui: &mut Ui, kind: &Kind, read: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(BADGE, BADGE), Sense::hover());
    let color = if read { kind.color.gamma_multiply(0.6) } else { kind.color };
    ui.painter().circle_filled(rect.center(), BADGE / 2.0, color.gamma_multiply(0.18));
    let font = FontId::proportional(if kind.glyph == "i" { 14.0 } else { 13.0 });
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, kind.glyph, font, color);
}

/// The title in the kind's words, then when, with a dot while unread.
fn title_line(ui: &mut Ui, notice: &Notice, kind: &Kind, now: u64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let width = ui.available_width();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !notice.read {
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, accent(ui));
            }
            ui.label(RichText::new(ago(notice.at, now)).size(TEXT_CAPTION).color(muted(ui)));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.set_max_width(width - 60.0);
                let color =
                    if notice.read { ui.visuals().text_color() } else { ui.visuals().strong_text_color() };
                let mut title = RichText::new(&kind.title).size(TEXT_BODY).color(color);
                if !notice.read {
                    title = title.strong();
                }
                ui.add(Label::new(title).truncate().selectable(false));
            });
        });
    });
}

/// Up to two lines of `text`, cut with "…".
fn detail(ui: &Ui, text: &str, read: bool) -> LayoutJob {
    let color = ui.visuals().text_color().gamma_multiply(if read { 0.65 } else { 0.9 });
    let mut job = LayoutJob::single_section(
        text.split_whitespace().collect::<Vec<_>>().join(" "),
        TextFormat::simple(FontId::proportional(TEXT_SECONDARY), color),
    );
    job.wrap = TextWrapping { max_rows: 2, max_width: ui.available_width(), ..TextWrapping::default() };
    job.wrap.overflow_character = Some('…');
    job
}

/// What the list says when there is nothing in it.
pub fn empty(ui: &mut Ui, unread_only: bool) {
    ui.vertical_centered(|ui| {
        ui.add_space(22.0);
        let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 18.0, design::success(ui).gamma_multiply(0.15));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "✓",
            FontId::proportional(17.0),
            design::success(ui),
        );
        ui.add_space(6.0);
        let title = if unread_only { "No unread notifications" } else { "You're all caught up" };
        ui.label(RichText::new(title).size(TEXT_BODY).strong());
        let about = "Agents' results, failures and messages show up here.";
        ui.label(RichText::new(about).size(TEXT_CAPTION).color(muted(ui)));
        ui.add_space(22.0);
    });
}
