//! The tab strip's new-tab button: the icon of what it opens under a "+", and beside it a chevron
//! for a popup of everything else a new tab can run, one row each with its icon and keys.

use eframe::egui::{
    CursorIcon, Label, Popup, Rect, RectAlign, Response, RichText, Sense, Stroke, Ui, UiBuilder, Vec2, vec2,
};

use super::Action;
use super::chevron;
use super::design::{self, RADIUS_ROW, TEXT_SECONDARY, divider};
use super::program_icon;
use super::widgets::{ICON_BUTTON_SIZE, icon_button_frame, muted, right_aligned, row_sized};
use crate::model::{AppState, Repo};
use crate::new_tab::NewTab;
use crate::programs::{self, Program};

const WIDTH: f32 = 250.0;
const ROW_HEIGHT: f32 = 34.0;
const ICON_SIZE: f32 = 16.0;
const TEXT: f32 = 14.0;
const RING_SIZE: f32 = 15.0;
/// Half the plus's width.
const PLUS_REACH: f32 = 3.25;
const MORE_WIDTH: f32 = 18.0;

/// The button and, while open, its popup.
pub fn show(ui: &mut Ui, state: &AppState, repo: &Repo, actions: &mut Vec<Action>) {
    let settings = &state.settings;
    let chosen = NewTab::chosen(settings);
    let name = format!("New {} tab", chosen.label(settings));
    let tip = crate::keymap_hint::with_hint(&name, "tab.new");
    if open_button(ui, chosen.icon(settings)).on_hover_text(tip).clicked() {
        actions.push(Action::OpenNewTab { repo: repo.id, what: chosen });
    }
    let button = more_button(ui).on_hover_text("Open something else");
    let before = actions.len();
    design::menu(ui, &button, WIDTH, RectAlign::BOTTOM_START, |ui| {
        for what in NewTab::all(settings) {
            // What the new-tab key opens shows that key; the default agent otherwise has its own.
            let keys = match what {
                _ if what == chosen => "tab.new",
                NewTab::DefaultAgent => "tab.new_agent",
                _ => "",
            };
            if what == NewTab::Terminal {
                divider(ui);
            }
            if row(ui, what.icon(settings), &what.label(settings), keys) {
                actions.push(Action::OpenNewTab { repo: repo.id, what });
            }
        }
        let presets = state.settings.presets.iter().enumerate();
        for (i, (preset, p)) in presets.filter(|(_, p)| !p.command.trim().is_empty()).enumerate() {
            if i == 0 {
                divider(ui);
            }
            let name = if p.name.trim().is_empty() { p.command.trim() } else { p.name.trim() };
            let program = programs::for_command(&p.command).unwrap_or(programs::shell());
            if row(ui, program, name, "") {
                actions.push(Action::RunPreset { repo: repo.id, preset });
            }
        }
        for (index, layout) in state.settings.layouts.iter().enumerate() {
            if index == 0 {
                divider(ui);
            }
            if layout_row(ui, layout) {
                actions.push(Action::OpenLayout { repo: repo.id, index });
            }
        }
        // Picking a row is done with the menu.
        if actions.len() > before {
            ui.close();
        }
    });
}

/// What a click opens, as its icon in a ring with a "+" on its shoulder.
fn open_button(ui: &mut Ui, program: &Program) -> Response {
    let (rect, response, _) = icon_button_frame(ui, false);
    let ring = Rect::from_center_size(rect.center() + vec2(-1.0, 1.0), Vec2::splat(RING_SIZE));
    let painter = ui.painter();
    let outline = Stroke::new(1.0, design::hairline(ui).gamma_multiply(2.5));
    painter.circle(ring.center(), RING_SIZE / 2.0, program.tile, outline);
    program_icon::glyph(painter, ring.shrink(RING_SIZE * 0.2), program);
    // The plus stands clear of the ring it overlaps.
    let plus = ring.right_top() + vec2(-1.0, 1.0);
    let hovered = ui.visuals().widgets.hovered.weak_bg_fill;
    let behind = if response.hovered() { hovered } else { ui.visuals().extreme_bg_color };
    painter.circle_filled(plus, PLUS_REACH + 1.0, behind);
    let stroke = Stroke::new(1.4, ui.visuals().text_color());
    painter.hline(plus.x - PLUS_REACH..=plus.x + PLUS_REACH, plus.y, stroke);
    painter.vline(plus.x, plus.y - PLUS_REACH..=plus.y + PLUS_REACH, stroke);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The chevron that opens the popup, lit while it is open.
fn more_button(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(MORE_WIDTH, ICON_BUTTON_SIZE), Sense::click());
    let lit = response.hovered() || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    if lit {
        ui.painter().rect_filled(rect, RADIUS_ROW, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    design::focus_ring(ui, &response, RADIUS_ROW);
    let color = if lit { ui.visuals().strong_text_color() } else { muted(ui) };
    chevron::paint(ui, rect, true, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A row with its icon, label and the keys of `command`; returns whether it was clicked.
fn row(ui: &mut Ui, program: &Program, label: &str, command: &str) -> bool {
    let (response, ()) = row_sized(ui, false, 6.0, ROW_HEIGHT, |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        program_icon::icon(ui, ICON_SIZE, program);
        ui.add(Label::new(RichText::new(label).size(TEXT)).selectable(false).truncate());
        let keys = crate::keymap_hint::hint(command);
        let rest = ui.available_rect_before_wrap();
        ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| {
            right_aligned(ui, |ui| {
                ui.add_space(6.0);
                ui.add(
                    Label::new(RichText::new(keys).size(TEXT_SECONDARY).color(muted(ui)))
                        .selectable(false)
                        .truncate(),
                );
            });
        });
    });
    response.clicked()
}

/// A saved layout: its shape in small, its name and how many panes it opens.
fn layout_row(ui: &mut Ui, layout: &crate::layout_preset::LayoutPreset) -> bool {
    let (response, ()) = row_sized(ui, false, 6.0, ROW_HEIGHT, |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        super::layout_thumbnail::show(ui, &layout.root, eframe::egui::vec2(ICON_SIZE + 2.0, ICON_SIZE - 2.0));
        ui.add(Label::new(RichText::new(&layout.name).size(TEXT)).selectable(false).truncate());
        let panes = layout.root.panes();
        let rest = ui.available_rect_before_wrap();
        ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| {
            right_aligned(ui, |ui| {
                ui.add_space(6.0);
                let count = RichText::new(format!("{panes} panes")).size(TEXT_SECONDARY).color(muted(ui));
                ui.add(Label::new(count).selectable(false).truncate());
            });
        });
    });
    response.clicked()
}
