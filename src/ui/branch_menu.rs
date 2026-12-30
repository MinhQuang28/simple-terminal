//! The status bar's branch menu: lists the repo's local branches to switch to, with a field to
//! start a new one.

use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::{
    Align, Button, Color32, Key, Layout, Popup, PopupCloseBehavior, Rect, RectAlign, Response, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, pos2, vec2,
};

use super::Action;
use super::background_read;
use super::design::{MENU_PADDING, TEXT_BODY, TEXT_SECONDARY, empty_state, section_label, surface_frame};
use super::sidebar::tab_status;
use super::spinner::loading_spinner;
use crate::agent_events::AgentStatus;
use crate::git_branch;
use crate::model::Repo;
use crate::session_pool::SessionPool;

const POPUP_WIDTH: f32 = 260.0;
const MAX_HEIGHT: f32 = 320.0;

/// The switch menu, opened by clicking `button` and placed against it by `align`.
pub fn switch_menu(
    ui: &Ui,
    button: &Response,
    align: RectAlign,
    repo: &Repo,
    branch: &str,
    pool: &SessionPool,
    actions: &mut Vec<Action>,
) {
    let response = button;
    let popup_id = Popup::default_response_id(response);
    let list_id = popup_id.with(("branches", repo.id));
    let new_name = popup_id.with("new");
    // Read afresh each time the menu opens.
    if !Popup::is_id_open(ui.ctx(), popup_id) {
        background_read::closed(ui, list_id);
        ui.data_mut(|d| d.remove::<String>(new_name));
    }
    Popup::from_toggle_button_response(response)
        .align(align)
        .gap(6.0)
        .layout(Layout::top_down_justified(Align::Min))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(surface_frame(ui.visuals(), MENU_PADDING))
        .width(POPUP_WIDTH)
        .show(|ui| {
            section_label(ui, "Switch branch");
            let working = working_agents(repo, pool);
            if working > 0 {
                let who = if working == 1 { "An agent is" } else { "Agents are" };
                let text = format!("{who} working here; switching changes the files under it.");
                let warn = ui.visuals().warn_fg_color;
                ui.label(RichText::new(text).size(TEXT_SECONDARY).color(warn));
            }
            let path = repo.path.clone();
            let branches = background_read::latest(ui, list_id, move || git_branch::local(&path));
            match branches.as_deref() {
                None => {
                    ui.vertical_centered(|ui| loading_spinner(ui, TEXT_BODY));
                }
                Some(Err(err)) => empty_state(ui, err),
                Some(Ok(list)) if list.is_empty() => empty_state(ui, "No local branches"),
                Some(Ok(list)) => {
                    ScrollArea::vertical().max_height(MAX_HEIGHT).show(ui, |ui| {
                        for name in list {
                            let current = name == branch;
                            let text = RichText::new(name).size(TEXT_BODY);
                            if ui.add(Button::selectable(current, text)).clicked() && !current {
                                let branch = name.clone();
                                actions.push(Action::SwitchBranch { repo: repo.id, branch, create: false });
                                ui.close();
                            }
                        }
                    });
                }
            }
            ui.separator();
            let mut name = ui.data_mut(|d| d.get_temp::<String>(new_name)).unwrap_or_default();
            let field = ui.add(TextEdit::singleline(&mut name).hint_text("New branch from here…"));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if entered && !name.trim().is_empty() {
                let branch = name.trim().to_string();
                actions.push(Action::SwitchBranch { repo: repo.id, branch, create: true });
                name.clear();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(new_name, name));
        });
}

/// Agent tabs in `repo` mid-turn: working, or stopped on a permission prompt.
fn working_agents(repo: &Repo, pool: &SessionPool) -> usize {
    let mid_turn = |s| matches!(s, AgentStatus::Working | AgentStatus::NeedsApproval);
    repo.tabs.iter().filter(|t| tab_status(t, pool).is_some_and(mid_turn)).count()
}

/// Lucide's git-branch in a 12-point square: a trunk, two nodes, and a branch curving off it.
pub fn branch_glyph(ui: &Ui, r: Rect, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let p = |x: f32, y: f32| pos2(r.left() + x, r.top() + y);
    let painter = ui.painter();
    painter.line_segment([p(3.0, 1.0), p(3.0, 7.5)], stroke);
    painter.circle_stroke(p(9.0, 3.0), 1.6, stroke);
    painter.circle_stroke(p(3.0, 9.0), 1.6, stroke);
    let curve = [p(9.0, 4.6), p(9.0, 7.0), p(7.0, 9.0), p(4.6, 9.0)];
    painter.add(CubicBezierShape::from_points_stroke(curve, false, Color32::TRANSPARENT, stroke));
}

/// The glyph inline at 12 points, for a row of labels.
pub fn inline_glyph(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    branch_glyph(ui, rect, color);
}
