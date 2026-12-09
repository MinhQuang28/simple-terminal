//! The terminal panel under a file tab's editor (⌘J), as in VS Code: a strip of the repo's
//! terminal tabs, then the chosen tab's panes. The editor and the terminals share the card,
//! split by a bar that drags.

use eframe::egui::{
    Align, CornerRadius, CursorIcon, FontId, Id, Layout, Rect, Response, RichText, Sense, Stroke, Ui,
    UiBuilder, pos2, vec2,
};

use super::Action;
use super::design::{RADIUS_ROW, TEXT_CAPTION, TEXT_SECONDARY, hairline};
use super::program_icon;
use super::sidebar::{tab_program, tab_title};
use super::widgets::{accent, glyph_button, muted};
use super::workspace::{self, Workspace};
use crate::model::Repo;

const HEADER: f32 = 30.0;
const BAR: f32 = 6.0;
/// The least either side keeps, in points.
const MIN_SIDE: f32 = 110.0;
pub const DEFAULT_SHARE: f32 = 0.35;
pub const SHARE_RANGE: std::ops::RangeInclusive<f32> = 0.12..=0.85;

/// Lays out the editor (drawn by `editor`) over the panel, which takes `share` of the height.
pub fn split(
    ui: &mut Ui,
    ws: &mut Workspace<'_>,
    repo: &Repo,
    share: f32,
    editor: impl FnOnce(&mut Ui, &mut Workspace<'_>),
) {
    let area = ui.available_rect_before_wrap();
    let panel_height = (area.height() * share).clamp(MIN_SIDE, (area.height() - MIN_SIDE).max(MIN_SIDE));
    let bar = Rect::from_min_max(
        pos2(area.left(), area.bottom() - panel_height - BAR),
        pos2(area.right(), area.bottom() - panel_height),
    );
    let mut top = ui.new_child(
        UiBuilder::new().max_rect(area.with_max_y(bar.top())).layout(Layout::top_down(Align::Min)),
    );
    editor(&mut top, ws);
    resize_bar(ui, repo, bar, area, ws.actions);
    let mut bottom = ui.new_child(
        UiBuilder::new().max_rect(area.with_min_y(bar.bottom())).layout(Layout::top_down(Align::Min)),
    );
    panel(&mut bottom, ws, repo);
    ui.advance_cursor_after_rect(area);
}

/// The bar between editor and panel: a hairline that lights and drags.
fn resize_bar(ui: &mut Ui, repo: &Repo, bar: Rect, area: Rect, actions: &mut Vec<Action>) {
    let response = ui
        .interact(bar, Id::unique(("dock-bar", repo.id)), Sense::drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    let lit = response.hovered() || response.dragged();
    let color = if lit { accent(ui) } else { hairline(ui) };
    ui.painter().hline(bar.x_range(), bar.center().y, Stroke::new(if lit { 2.0 } else { 1.0 }, color));
    if response.dragged()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let share =
            ((area.bottom() - pointer.y) / area.height()).clamp(*SHARE_RANGE.start(), *SHARE_RANGE.end());
        actions.push(Action::ResizeDock { repo: repo.id, share });
    }
}

/// The tab strip and the chosen terminal tab's panes.
fn panel(ui: &mut Ui, ws: &mut Workspace<'_>, repo: &Repo) {
    let shown = repo.parked_tab.and_then(|id| repo.tabs.iter().find(|t| t.id == id && !t.is_document()));
    header(ui, ws, repo, shown.map(|t| t.id));
    let below = ui.available_rect_before_wrap();
    ui.painter().hline(below.x_range(), below.top(), Stroke::new(1.0, hairline(ui)));
    ui.add_space(4.0);
    match shown {
        Some(tab) => workspace::panes(ui, ws, repo, tab),
        None => {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                ui.label(RichText::new("No terminal in this repo yet").size(TEXT_SECONDARY).color(muted(ui)));
                ui.add_space(super::design::space::M);
                if super::buttons::button(ui, "New terminal", super::buttons::Tone::Primary).clicked() {
                    ws.actions.push(Action::DockNewTerminal(repo.id));
                }
            });
        }
    }
}

fn header(ui: &mut Ui, ws: &mut Workspace<'_>, repo: &Repo, shown: Option<uuid::Uuid>) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::hover()).0;
    let mut strip = ui.new_child(
        UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 3.0))).layout(Layout::left_to_right(Align::Center)),
    );
    strip.spacing_mut().item_spacing.x = 4.0;
    strip.label(RichText::new("TERMINAL").size(TEXT_CAPTION).strong().color(muted(&strip)));
    strip.add_space(6.0);
    for tab in repo.tabs.iter().filter(|t| !t.is_document()) {
        let title = tab_title(tab, ws.pool, &repo.name);
        if tab_pill(&mut strip, tab_program(tab, ws.pool), &title, shown == Some(tab.id)).clicked() {
            ws.actions.push(Action::DockTab { repo: repo.id, tab: tab.id });
        }
    }
    if glyph_button(&mut strip, "+").on_hover_text("New terminal").clicked() {
        ws.actions.push(Action::DockNewTerminal(repo.id));
    }
    strip.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let close = crate::keymap_hint::with_hint("Hide the panel", "view.dock");
        if glyph_button(ui, "×").on_hover_text(close).clicked() {
            ws.actions.push(Action::ToggleDock);
        }
        if let Some(tab) = shown
            && glyph_button(ui, "⤢").on_hover_text("Open as a tab").clicked()
        {
            ws.actions.push(Action::SelectTab { repo: repo.id, tab });
        }
    });
}

/// A terminal tab in the strip: its program's icon and title, filled while shown.
fn tab_pill(
    ui: &mut Ui,
    program: &'static crate::programs::Program,
    title: &str,
    selected: bool,
) -> Response {
    let text = if title.chars().count() > 24 {
        format!("{}…", title.chars().take(23).collect::<String>())
    } else {
        title.to_string()
    };
    let color = if selected { ui.visuals().strong_text_color() } else { muted(ui) };
    let galley = ui.painter().layout_no_wrap(text, FontId::proportional(TEXT_SECONDARY), color);
    let size = vec2(10.0 + 14.0 + 6.0 + galley.size().x + 10.0, HEADER - 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if selected || response.hovered() {
        let fill = if selected {
            ui.visuals().widgets.inactive.weak_bg_fill
        } else {
            ui.visuals().widgets.hovered.weak_bg_fill
        };
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_ROW), fill);
    }
    let icon = Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(14.0, 14.0));
    program_icon::paint(ui.painter(), icon, program);
    ui.painter().galley(pos2(icon.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
