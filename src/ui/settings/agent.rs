//! Settings → Agents: the default agent, and every agent in a list beside what can be set for the
//! one picked in it.

use eframe::egui::{
    Align, ComboBox, CornerRadius, CursorIcon, Frame, Id, Label, Layout, Rect, RichText, Sense, Shape,
    Stroke, Ui, UiBuilder, pos2, vec2,
};

use super::controls::{border, card, card_fill, page_fill, section_label, toggle};
use super::fields::picker_visuals;
use super::{agent_detail, agent_status, index};
use crate::model::Settings;
use crate::new_tab::{AGENTS, NewTab, known_agent};
use crate::ui::design::{self, RADIUS_SURFACE, TEXT_BODY, TEXT_SECONDARY, space};
use crate::ui::program_icon;
use crate::ui::widgets::muted;

const PICKER_WIDTH: f32 = 160.0;
const LIST_WIDTH: f32 = 240.0;
/// Narrower than this, the picked agent goes under the list.
const MIN_BESIDE: f32 = 620.0;
const ROW_HEIGHT: f32 = 58.0;
const ICON_SIZE: f32 = 28.0;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Defaults");
    card(ui, |card| {
        let keys = crate::keymap_hint::hint("tab.new_agent");
        let starts = match keys.as_str() {
            "" => "What agent tabs and new worktrees start.".into(),
            keys => format!("What {keys}, agent tabs and new worktrees start."),
        };
        card.row("Default agent", &starts, |ui| default_picker(ui, settings));
        card.switch(
            "Prompt at the bottom",
            "Keep an agent's prompt box at the pane's bottom edge; Claude's with the Classic renderer.",
            &mut settings.agent_prompt_at_bottom,
        );
    });

    section_label(ui, "Providers");
    let picked = picked(ui, settings);
    let mut next = picked;
    let fill = card_fill(ui);
    Frame::new().fill(fill).corner_radius(CornerRadius::same(RADIUS_SURFACE)).show(ui, |ui| {
        let width = ui.available_width();
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // Its height is the taller column's, known only once both are drawn.
        let behind = ui.painter().add(Shape::Noop);
        let beside = width >= MIN_BESIDE;
        let list_width = if beside { LIST_WIDTH } else { width };
        let area = ui.available_rect_before_wrap();
        let mut left = ui.new_child(
            UiBuilder::new().id_salt("agents").max_rect(area.with_max_x(area.left() + list_width)),
        );
        let ne = if beside { 0 } else { RADIUS_SURFACE };
        let corners = CornerRadius { nw: RADIUS_SURFACE, ne, ..CornerRadius::ZERO };
        list(&mut left, corners, settings, picked, &mut next);
        let list_bottom = left.min_rect().bottom();
        let start =
            if beside { pos2(area.left() + list_width, area.top()) } else { pos2(area.left(), list_bottom) };
        let room = Rect::from_min_max(start, area.max).shrink(space::L);
        let mut right = ui.new_child(UiBuilder::new().id_salt("agent").max_rect(room));
        right.spacing_mut().item_spacing = vec2(space::S, space::XS);
        agent_detail::show(&mut right, settings, picked, &mut next);
        let bottom = list_bottom.max(right.min_rect().bottom() + space::L);
        ui.advance_cursor_after_rect(Rect::from_min_max(area.min, pos2(area.right(), bottom)));

        let list_rect =
            area.with_max_x(area.left() + list_width).with_max_y(if beside { bottom } else { list_bottom });
        let radius = match beside {
            true => CornerRadius { nw: RADIUS_SURFACE, sw: RADIUS_SURFACE, ..CornerRadius::ZERO },
            false => CornerRadius { nw: RADIUS_SURFACE, ne: RADIUS_SURFACE, ..CornerRadius::ZERO },
        };
        let shade = fill.lerp_to_gamma(page_fill(ui.visuals()), 0.6);
        ui.painter().set(behind, Shape::rect_filled(list_rect, radius, shade));
        let line = Stroke::new(1.0, border(ui));
        if beside {
            ui.painter().vline(list_rect.right(), list_rect.y_range(), line);
        } else {
            ui.painter().hline(list_rect.x_range(), list_bottom, line);
        }
    });
    if next != picked {
        ui.data_mut(|d| d.insert_temp(picked_id(), next));
    }
}

fn picked_id() -> Id {
    Id::unique("settings-agent-picked")
}

/// The agent whose settings show: the one clicked last, or the one a search result is about.
fn picked(ui: &Ui, settings: &Settings) -> NewTab {
    let claude = || known_agent("claude").map_or(NewTab::DefaultAgent, |a| NewTab::of(a, settings));
    // Drawn for the search, the page shows Claude, which has every row the others do.
    if !ui.is_visible() {
        return claude();
    }
    let wanted = index::wanted(ui.ctx());
    let kept = ui.data(|d| d.get_temp(picked_id()));
    let picked = match wanted.as_deref() {
        Some(title) if agent_detail::CLAUDE_ONLY.contains(&title) => claude(),
        Some(title) => AGENTS
            .iter()
            .find(|a| a.name == title)
            .map(|a| NewTab::of(a, settings))
            .or(kept)
            .unwrap_or(NewTab::DefaultAgent),
        None => kept.unwrap_or(NewTab::DefaultAgent),
    };
    if kept != Some(picked) {
        ui.data_mut(|d| d.insert_temp(picked_id(), picked));
    }
    // The default may have changed since.
    match picked {
        NewTab::Agent(agent) => NewTab::of(agent, settings),
        other => other,
    }
}

fn default_picker(ui: &mut Ui, settings: &mut Settings) {
    let current = known_agent(&settings.agent_command);
    let own = match current {
        None => Some(settings.agent_command.clone()),
        Some(_) => settings.own_commands().map(|own| own.start.clone()),
    };
    picker_visuals(ui);
    ComboBox::from_id_salt("default-agent")
        .selected_text(NewTab::DefaultAgent.label(settings))
        .width(PICKER_WIDTH)
        .show_ui(ui, |ui| {
            // One without hooks has nothing to report or resume by.
            for agent in AGENTS.iter().filter(|agent| agent.resume.is_some()) {
                if ui.selectable_label(current == Some(agent), agent.name).clicked() {
                    settings.make_default(Some(agent));
                }
            }
            if let Some(own) = own.filter(|own| !own.trim().is_empty())
                && ui.selectable_label(current.is_none(), own.trim()).clicked()
            {
                settings.make_default(None);
            }
        });
}

/// Every agent in a row; `corners` rounds the first one as the card is.
fn list(ui: &mut Ui, corners: CornerRadius, settings: &mut Settings, picked: NewTab, next: &mut NewTab) {
    for (i, what) in NewTab::agents(settings).into_iter().enumerate() {
        let name = what.label(settings);
        index::row(ui, &name);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
        let ink = ui.visuals().text_color();
        let fill = if what == picked {
            0.09
        } else if response.hovered() {
            0.04
        } else {
            0.0
        };
        let radius = if i == 0 { corners } else { CornerRadius::ZERO };
        ui.painter().rect_filled(rect, radius, ink.gamma_multiply(fill));
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, border(ui)));
        design::focus_ring(ui, &response, 0);

        let inner = rect.shrink2(vec2(space::M, 0.0));
        let mut row =
            ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::right_to_left(Align::Center)));
        if let NewTab::Agent(agent) = what {
            let mut on = settings.offers(agent);
            let tip = if on { "Leave out of the new-tab menu" } else { "Show in the new-tab menu" };
            if toggle(&mut row, &mut on).on_hover_text(tip).changed() {
                settings.offer(agent, on);
            }
            row.add_space(space::S);
        }
        row.with_layout(Layout::left_to_right(Align::Center), |ui| {
            program_icon::icon(ui, ICON_SIZE, what.icon(settings));
            ui.add_space(space::M);
            // Two lines, centred together.
            let text = ui.available_rect_before_wrap();
            let text = Rect::from_center_size(text.center(), vec2(text.width(), 36.0));
            let mut text = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
            text.spacing_mut().item_spacing.y = 2.0;
            let color = ui.visuals().strong_text_color();
            let title = RichText::new(&name).font(design::medium(TEXT_BODY)).color(color);
            text.add(Label::new(title).selectable(false).truncate());
            let status = agent_status::of(ui, settings, what);
            let color = if status.trouble() { design::danger(ui) } else { muted(ui) };
            let status = RichText::new(status.label()).size(TEXT_SECONDARY).color(color);
            text.add(Label::new(status).selectable(false).truncate());
        });
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *next = what;
        }
    }
}
