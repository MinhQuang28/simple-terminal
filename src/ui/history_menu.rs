use eframe::egui::{
    Align, CornerRadius, Label, Layout, Popup, RectAlign, Response, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder,
    pos2, vec2,
};

use super::Action;
use super::claude_icon;
use super::design::{self, RADIUS_ROW, TEXT_BODY, TEXT_SECONDARY};
use super::spinner::loading_spinner;
use super::widgets::{AGENT, ago, icon_button_frame, muted};
use crate::claude_history::{ClaudeHistory, Session};
use crate::model::{Repo, now_secs};
use crate::session_pool::SessionPool;

const POPUP_WIDTH: f32 = 400.0;
const ROW_HEIGHT: f32 = 40.0;
/// Rows shown before the list scrolls.
const MAX_ROWS: usize = 16;
/// Transcript sizes at which one more activity dot lights up.
const DOT_STEPS: [u64; 7] = [16 << 10, 64 << 10, 256 << 10, 1 << 20, 4 << 20, 16 << 20, 64 << 20];

/// Clock button that lists the repo's past Claude conversations; picking one resumes it in a tab.
pub fn show(
    ui: &mut Ui,
    repo: &Repo,
    history: &ClaudeHistory,
    pool: &SessionPool,
    actions: &mut Vec<Action>,
) {
    let button = clock_button(ui).on_hover_text("Claude conversation history");
    design::menu(ui, &button, POPUP_WIDTH, RectAlign::BOTTOM_END, |ui| {
        design::section_label(ui, "Recent conversations");
        match history.sessions(&repo.path) {
            None => {
                ui.horizontal(|ui| {
                    loading_spinner(ui, 12.0);
                    ui.label(RichText::new("Loading conversations…").size(TEXT_SECONDARY).color(muted(ui)));
                });
            }
            Some(sessions) if sessions.is_empty() => design::empty_state(ui, "No conversation history"),
            Some(sessions) => {
                let now = now_secs();
                // As tall as the window allows, up to MAX_ROWS rows. The popup's area is
                // sized from its first (invisible) pass, where the scroll area sees no room;
                // `min_scrolled_height` makes it claim the height anyway once there is more
                // content than fits.
                let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - 24.0;
                let max_height = room.clamp(ROW_HEIGHT * 4.0, ROW_HEIGHT * MAX_ROWS as f32);
                ScrollArea::vertical().max_height(max_height).min_scrolled_height(max_height).show(
                    ui,
                    |ui| {
                        for session in sessions.iter() {
                            if session_row(ui, session, open_in(repo, pool, &session.id), now).clicked() {
                                actions.push(Action::ResumeSession {
                                    repo: repo.id,
                                    session: session.id.clone(),
                                    title: session.title.clone(),
                                });
                                ui.close();
                            }
                        }
                    },
                );
            }
        }
    });
}

/// Where a conversation is already showing, so picking it isn't a click that seems to do nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    No,
    /// In a tab of the repo that isn't the one on screen.
    Tab,
    /// In the tab on screen.
    Here,
}

fn open_in(repo: &Repo, pool: &SessionPool, session: &str) -> Open {
    let holds = |tab: &&crate::model::Tab| tab.panes.iter().any(|p| pool.holds_conversation(p, session));
    match repo.tabs.iter().find(holds) {
        Some(tab) if repo.active_tab == Some(tab.id) => Open::Here,
        Some(_) => Open::Tab,
        None => Open::No,
    }
}

/// Claude mark in a ring, the title, when it was last active (or where it is open), and dots for
/// how long it ran.
fn session_row(ui: &mut Ui, session: &Session, open: Open, now: u64) -> Response {
    // Already on screen: nothing to switch to, so the row is plain text rather than a dead button.
    let sense = if open == Open::Here { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), sense);
    if open != Open::Here && response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(RADIUS_ROW),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    let ring = pos2(rect.left() + 20.0, rect.center().y);
    ui.painter().circle_stroke(ring, 11.0, Stroke::new(1.2, AGENT));
    claude_icon::paint(ui.painter(), eframe::egui::Rect::from_center_size(ring, vec2(11.0, 11.0)));

    let text_rect = rect.with_min_x(rect.left() + 40.0).with_max_x(rect.right() - 10.0);
    let mut child =
        ui.new_child(UiBuilder::new().max_rect(text_rect).layout(Layout::right_to_left(Align::Center)));
    child.spacing_mut().item_spacing.x = 10.0;
    activity_dots(&mut child, session.size);
    let when = match (open, ago(session.modified, now).as_str()) {
        (Open::Here, _) => "open here".into(),
        (Open::Tab, _) => "go to tab".into(),
        (Open::No, "") => String::new(),
        (Open::No, "now") => "just now".into(),
        (Open::No, when) => format!("{when} ago"),
    };
    // Only the jump to another tab reads as a link; the others are status.
    let color = if open == Open::Tab { child.visuals().hyperlink_color } else { muted(&child) };
    child.add(Label::new(RichText::new(when).size(TEXT_SECONDARY).color(color)).selectable(false));
    // The title takes what's left, from the left edge, truncated with an ellipsis.
    child.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add(Label::new(RichText::new(&session.title).size(TEXT_BODY)).truncate().selectable(false));
    });
    response
}

/// Eight dots, lit from the left by the transcript's size on a log scale.
fn activity_dots(ui: &mut Ui, size: u64) {
    let lit = 1 + DOT_STEPS.iter().filter(|&&step| size >= step).count();
    let (rect, response) = ui.allocate_exact_size(vec2(8.0 * 5.0, 10.0), Sense::hover());
    let text = ui.visuals().text_color();
    for i in 0..8 {
        let center = pos2(rect.left() + 2.5 + i as f32 * 5.0, rect.center().y);
        let color = if i < lit { text.gamma_multiply(0.7) } else { text.gamma_multiply(0.18) };
        ui.painter().circle_filled(center, 1.5, color);
    }
    response.on_hover_text(format!("{} transcript", human_size(size)));
}

fn human_size(bytes: u64) -> String {
    match bytes {
        0..1_024 => format!("{bytes} B"),
        1_024..1_048_576 => format!("{:.0} KB", bytes as f64 / 1_024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

fn clock_button(ui: &mut Ui) -> Response {
    // The popup is keyed by the button's response id, which is the next auto id.
    let popup_id = ui.next_auto_id().with("popup");
    let open = Popup::is_id_open(ui.ctx(), popup_id);
    let (rect, response, color) = icon_button_frame(ui, open);
    debug_assert_eq!(Popup::default_response_id(&response), popup_id);
    let stroke = Stroke::new(1.4, color);
    let center = rect.center();
    let painter = ui.painter();
    painter.circle_stroke(center, 7.0, stroke);
    painter.line_segment([center, pos2(center.x, center.y - 4.0)], stroke);
    painter.line_segment([center, pos2(center.x + 3.0, center.y + 1.5)], stroke);
    response
}
