//! The agents button at the foot of the sidebar: how many agents run and whether one works or
//! waits on the user, opening the list of them all, so the sidebar's height stays with the repos.

use eframe::egui::{
    Align, CornerRadius, CursorIcon, FontId, Id, Layout, Margin, Popup, PopupCloseBehavior, Rect, RectAlign,
    Response, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::Action;
use super::agent_status;
use super::agents_list::{self, Summary};
use super::context_menu::{Item, caption};
use super::design::{self, MENU_PADDING, RADIUS_ROW, TEXT_SECONDARY, space};
use super::icons::{self, Icon};
use super::spinner::{dot_at, spinner_at};
use super::widgets::{glyph_button, menu_icon, muted};
use crate::model::{AgentsSort, AppState};
use crate::session_pool::SessionPool;

const BUTTON_HEIGHT: f32 = 30.0;
const WIDTH: f32 = 340.0;
const MAX_HEIGHT: f32 = 460.0;

/// The button, across the width left in `ui`; nothing while no agent runs.
pub fn show(ui: &mut Ui, state: &AppState, pool: &SessionPool, actions: &mut Vec<Action>) {
    let summary = agents_list::summary(state, pool);
    if summary.count == 0 {
        return;
    }
    let open_id = Id::unique("agents-popup-open");
    let mut open = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    let response = button(ui, &summary, open);
    if response.clicked() {
        open = !open;
    }
    if open {
        open = popup(ui, &response, state, pool, actions);
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
}

/// Shows the list over `button`; false once it should close.
///
/// egui remembers one open popup at a time, and a row's right-click menu is one: this one keeps
/// its own state, so the menu opens over it instead of replacing it.
fn popup(
    ui: &Ui,
    button: &Response,
    state: &AppState,
    pool: &SessionPool,
    actions: &mut Vec<Action>,
) -> bool {
    let menu_open = Popup::is_any_open(ui.ctx());
    let before = actions.len();
    let shown = Popup::from_response(button)
        .open(true)
        .align(RectAlign::TOP_START)
        .gap(space::S)
        .layout(Layout::top_down(Align::Min))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(design::surface_frame(ui.visuals(), MENU_PADDING))
        .width(WIDTH)
        .show(|ui| {
            ui.set_width(WIDTH - 2.0 * f32::from(MENU_PADDING));
            ui.spacing_mut().item_spacing.y = 0.0;
            contents(ui, state, pool, actions);
        });
    // A click while a row's menu is open belongs to that menu.
    let dismissed = !menu_open && shown.is_some_and(|s| s.response.should_close());
    !dismissed && actions[before..].iter().all(stays_open)
}

/// Whether `action` only changes the list; the others lead elsewhere, out from under it.
fn stays_open(action: &Action) -> bool {
    matches!(
        action,
        Action::SetAgentsSort(_)
            | Action::TogglePinTab { .. }
            | Action::ToggleSettleTab { .. }
            | Action::CloseTab { .. }
    )
}

fn contents(ui: &mut Ui, state: &AppState, pool: &SessionPool, actions: &mut Vec<Action>) {
    let inset = Margin { left: 6, right: 2, top: 2, bottom: 0 };
    eframe::egui::Frame::new().inner_margin(inset).show(ui, |ui| {
        design::header(ui, "Agents", None, |ui| {
            menu_icon(ui, "≡", true, |ui| sort_menu(ui, state.agents_sort, actions))
                .on_hover_text("Sort agents");
            let overview = crate::keymap_hint::with_hint("Agents overview", "agent.overview");
            if glyph_button(ui, "⊞").on_hover_text(overview).clicked() {
                actions.push(Action::OpenAgentsOverview);
            }
        });
    });
    let tallest = MAX_HEIGHT.min(ui.ctx().content_rect().height() * 0.7);
    // As tall as the list up to `tallest`, rather than the height the popup had a frame ago.
    let list = ScrollArea::vertical().max_height(tallest).min_scrolled_height(tallest);
    list.auto_shrink([false, true]).show(ui, |ui| {
        agents_list::show(ui, state, pool, actions);
    });
}

fn sort_menu(ui: &mut Ui, current: AgentsSort, actions: &mut Vec<Action>) {
    caption(ui, "Sort agents");
    for (sort, label) in [(AgentsSort::Priority, "Priority"), (AgentsSort::ByRepo, "Grouped by repo")] {
        if Item::option(sort == current, label).clicked(ui) {
            actions.push(Action::SetAgentsSort(sort));
        }
    }
}

/// Icon, "Agents" and their number; at the right a dot in the color of the most pressing status,
/// or a spinner while one works.
fn button(ui: &mut Ui, summary: &Summary, open: bool) -> Response {
    let size = vec2(ui.available_width(), BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let radius = CornerRadius::same(RADIUS_ROW);
    let lit = open || response.hovered();
    if lit {
        ui.painter().rect_filled(rect, radius, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let outline = Stroke::new(1.0, design::hairline(ui));
    ui.painter().rect_stroke(rect, radius, outline, StrokeKind::Inside);
    design::focus_ring(ui, &response, RADIUS_ROW);

    let ink = ui.visuals().text_color();
    let icon = Rect::from_center_size(rect.left_center() + vec2(space::S + 8.0, 0.0), vec2(16.0, 16.0));
    icons::paint(ui, icon, Icon::Agent, if lit { ink } else { muted(ui) });
    let mut x = icon.right() + space::S;
    for (text, color) in [("Agents".to_string(), ink), (summary.count.to_string(), muted(ui))] {
        let galley = ui.painter().layout_no_wrap(text, FontId::proportional(TEXT_SECONDARY), color);
        let at = pos2(x, rect.center().y - galley.size().y / 2.0);
        x += galley.size().x + 6.0;
        ui.painter().galley(at, galley, color);
    }

    let mark = rect.right_center() - vec2(space::S + 6.0, 0.0);
    let tip = if let Some(status) = summary.needs {
        dot_at(ui, mark, 8.0, agent_status::color(ui, status));
        status.label()
    } else if summary.busy {
        spinner_at(ui, Rect::from_center_size(mark, vec2(11.0, 11.0)));
        "Working"
    } else {
        "All idle"
    };
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}
