use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    Align, Align2, Color32, FontId, Layout, Rect, Response, ScrollArea, Sense, Ui, pos2, vec2,
};
use uuid::Uuid;

use super::Action;
use super::agent_status;
use super::claude_icon::ICON_SIZE;
use super::context_menu::{Item, divider};
use super::design::{RADIUS_ROW, TEXT_BODY, focus_ring};
use super::file_icon;
use super::history_menu;
use super::icons::Icon;
use super::new_tab_menu;
use super::program_icon;
use super::sidebar::{tab_busy, tab_menu, tab_program, tab_status, tab_title};
use super::spinner::spinner_at;
use super::tab_chip::{self, Chip};
use super::widgets::{accent, muted, right_aligned};
use crate::agent_events::AgentStatus;
use crate::claude_history::ClaudeHistory;
use crate::editor::Buffers;
use crate::file_icons;
use crate::model::{AppState, Repo, Tab};
use crate::programs::Program;
use crate::session_pool::SessionPool;

pub const TAB_HEIGHT: f32 = 38.0;
/// Room kept at the right of the tabs for the new-tab and history buttons.
const CONTROLS_WIDTH: f32 = 108.0;
/// How far around the "×" a click still closes the tab.
const CLOSE_REACH: f32 = 4.0;
const MAX_TITLE_CHARS: usize = 28;

/// Per-tab state that changes how a tab is drawn.
struct TabState {
    active: bool,
    dirty: bool,
    busy: bool,
    attention: Option<AgentStatus>,
    program: &'static Program,
    chips: Vec<Chip>,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    state: &AppState,
    repo: &Repo,
    branch: Option<&str>,
    pool: &SessionPool,
    buffers: &Buffers,
    history: &ClaudeHistory,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.set_height(TAB_HEIGHT);
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.add_space(10.0);
        let mut centers = Vec::new();
        let mut dragging = None;
        // Bring the current tab into view when it changes, not while the user scrolls the strip.
        let revealed_id = ui.scope_id().with("revealed-tab");
        let reveal = ui.data(|d| d.get_temp::<Option<Uuid>>(revealed_id)) != Some(repo.active_tab);
        ui.data_mut(|d| d.insert_temp(revealed_id, repo.active_tab));
        // More tabs than fit scroll sideways, under the wheel, instead of running under the buttons.
        ui.style_mut().always_scroll_the_only_direction = true;
        let room = (ui.available_width() - CONTROLS_WIDTH).max(0.0);
        let strip = ScrollArea::horizontal()
            .id_salt("tab-strip")
            .max_width(room)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
        // Top-aligned: centred, the strip would start a text line high and grow down past the bar.
        ui.allocate_ui_with_layout(vec2(room, TAB_HEIGHT), Layout::left_to_right(Align::Min), |ui| {
            strip.show(ui, |ui| {
                for (index, tab) in repo.tabs.iter().enumerate() {
                    let fallback = branch.unwrap_or(&repo.name);
                    let title = truncate(&tab_title(tab, pool, fallback), MAX_TITLE_CHARS);
                    let tab_state = TabState {
                        active: repo.active_tab == Some(tab.id),
                        dirty: tab.file.as_deref().is_some_and(|p| buffers.is_dirty(p)),
                        busy: tab_busy(tab, pool),
                        attention: tab_status(tab, pool).filter(|s| s.needs_attention()),
                        program: tab_program(tab, pool),
                        chips: tab_chip::for_tab(ui, tab, pool),
                    };
                    let (response, close, chip) = tab_item(ui, index + 1, tab, &title, &tab_state);
                    let url = chip.and_then(|i| tab_state.chips.get(i)).and_then(|c| c.url.clone());
                    if reveal && tab_state.active {
                        response.scroll_to_me(None);
                    }
                    centers.push(response.rect.center().x);
                    if response.dragged()
                        && let Some(pos) = response.interact_pointer_pos()
                    {
                        dragging = Some((index, tab.id, pos.x));
                    }
                    if close || response.middle_clicked() {
                        actions.push(Action::CloseTab { repo: repo.id, tab: tab.id });
                    } else if let Some(url) = url.filter(|_| response.clicked()) {
                        actions.push(Action::OpenUrl(url));
                    } else if response.clicked() {
                        actions.push(Action::SelectTab { repo: repo.id, tab: tab.id });
                    }
                    response.context_menu(|ui| match tab.file.as_ref() {
                        Some(path) => file_menu(ui, repo, tab, path, actions),
                        None => tab_menu(ui, state, repo.id, tab.id, actions),
                    });
                }
            });
        });
        // Dragging a tab past a neighbour's centre moves it there.
        if let Some((index, tab, x)) = dragging {
            let to = centers.iter().enumerate().filter(|(i, c)| *i != index && **c < x).count();
            if to != index {
                actions.push(Action::MoveTab { repo: repo.id, tab, to });
            }
        }
        ui.add_space(6.0);
        new_tab_menu::show(ui, state, repo, actions);
        right_aligned(ui, |ui| {
            ui.add_space(8.0);
            history_menu::show(ui, repo, history, pool, actions);
        });
    });
}

/// A numbered tab with an accent underline when active; returns its response, whether × was
/// clicked, and the chip under the pointer.
fn tab_item(
    ui: &mut Ui,
    number: usize,
    tab: &Tab,
    title: &str,
    state: &TabState,
) -> (Response, bool, Option<usize>) {
    let TabState { active, dirty, busy, attention, program, ref chips } = *state;
    let attention_color = attention.map(|s| agent_status::color(ui, s));
    let text_color = if active { ui.visuals().text_color() } else { muted(ui) };
    // Files and diffs show their file type's icon; terminals what runs in them.
    let icon_width = ICON_SIZE;
    let font = FontId::proportional(TEXT_BODY);
    let layout = |text: String, color: Color32| ui.painter().layout_no_wrap(text, font.clone(), color);
    let number_galley = layout(number.to_string(), muted(ui));
    let title_galley = layout(title.to_string(), text_color);
    let icon_gap = if icon_width > 0.0 { 6.0 } else { 0.0 };

    let close_size = 16.0;
    let width = 12.0
        + number_galley.size().x
        + 8.0
        + icon_width
        + icon_gap
        + title_galley.size().x
        + if chips.is_empty() { 0.0 } else { tab_chip::GAP + tab_chip::width(ui, chips) - tab_chip::GAP }
        + 8.0
        + close_size
        + 8.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, TAB_HEIGHT), Sense::click_and_drag());
    let painter = ui.painter();
    if response.hovered() && !active {
        painter.rect_filled(rect.shrink2(vec2(0.0, 5.0)), 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    focus_ring(ui, &response, RADIUS_ROW);

    let mut x = rect.left() + 12.0;
    let y = rect.center().y;
    let number_width = number_galley.size().x;
    painter.galley(pos2(x, y - number_galley.size().y / 2.0), number_galley, text_color);
    x += number_width + 8.0;
    if icon_width > 0.0 {
        let icon = Rect::from_min_size(pos2(x, y - ICON_SIZE / 2.0), vec2(icon_width, ICON_SIZE));
        match tab.file.as_deref().or(tab.diff.as_deref()).and_then(std::path::Path::file_name) {
            Some(name) => file_icon::paint(painter, icon, file_icons::for_file(&name.to_string_lossy())),
            None => program_icon::paint(painter, icon, program),
        }
        x += icon_width + icon_gap;
    }
    let title_width = title_galley.size().x;
    painter.galley(pos2(x, y - title_galley.size().y / 2.0), title_galley, text_color);
    let chip_rects = tab_chip::paint(ui, x + title_width + tab_chip::GAP, y, chips);
    let painter = ui.painter();

    let close_rect =
        Rect::from_center_size(pos2(rect.right() - 8.0 - close_size / 2.0, y), vec2(close_size, close_size));
    let pointer = response.hover_pos();
    let over_close = pointer.is_some_and(|p| close_rect.expand(CLOSE_REACH).contains(p));
    if dirty && !over_close {
        painter.circle_filled(close_rect.center(), 3.5, text_color);
    } else if let Some(color) = attention_color.filter(|_| !over_close) {
        painter.circle_filled(close_rect.center(), 3.5, color);
    } else if busy && !response.hovered() {
        spinner_at(ui, close_rect.shrink(2.0));
    } else if response.hovered() || active {
        if over_close {
            let lit = close_rect.expand(CLOSE_REACH / 2.0);
            painter.rect_filled(lit, 4.0, ui.visuals().widgets.active.weak_bg_fill);
        }
        painter.text(
            close_rect.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(TEXT_BODY),
            muted(ui),
        );
    }
    if active {
        let underline = Rect::from_min_max(
            pos2(rect.left() + 6.0, rect.bottom() - 2.0),
            pos2(rect.right() - 6.0, rect.bottom()),
        );
        painter.rect_filled(underline, 1.0, accent(ui));
    }
    let close = response.clicked() && over_close;
    let over_chip = chip_rects.iter().position(|r| pointer.is_some_and(|p| r.contains(p)));
    if let Some(chip) = over_chip.and_then(|i| chips.get(i)) {
        let response = response.on_hover_text(&chip.tip);
        let response = if chip.url.is_some() {
            response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
        } else {
            response
        };
        return (response, close, over_chip);
    }
    let response = match (tab.file.as_ref().or(tab.diff.as_ref()), attention) {
        (Some(path), _) => response.on_hover_text(path.display().to_string()),
        (None, Some(status)) => response.on_hover_text(status.label()),
        (None, None) => response,
    };
    (response, close, None)
}

/// A file tab's menu: close it, or take its file elsewhere.
fn file_menu(ui: &mut Ui, repo: &Repo, tab: &Tab, path: &std::path::Path, actions: &mut Vec<Action>) {
    if Item::new(Icon::External, "Open in external editor").clicked(ui) {
        actions.push(Action::OpenExternally { path: path.to_path_buf(), line: 1, col: 1 });
    }
    if Item::new(Icon::Diff, "Show diff").clicked(ui) {
        actions.push(Action::OpenDiff { repo: repo.id, path: path.to_path_buf() });
    }
    if Item::new(Icon::FolderOpen, "Reveal in Finder").clicked(ui) {
        actions.push(Action::RevealPath(path.to_path_buf()));
    }
    divider(ui);
    if Item::new(Icon::Close, "Close tab").command("tab.close").danger().clicked(ui) {
        actions.push(Action::CloseTab { repo: repo.id, tab: tab.id });
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}
