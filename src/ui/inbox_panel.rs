use eframe::egui::{Align2, FontId, Id, Response, ScrollArea, Shape, Stroke, Ui, pos2, vec2};

use super::Action;
use super::buttons::{Tone, button};
use super::design::{self, TEXT_BADGE, TEXT_SECONDARY};
use super::inbox_approvals::{self, Approval};
use super::inbox_rows;
use super::widgets::{AGENT, accent, icon_button_frame, right_aligned, text_button};
use crate::inbox::{Inbox, Notice};
use crate::model::AppState;
use crate::model::now_secs;
use crate::session_pool::SessionPool;

const WIDTH: f32 = 400.0;
const MAX_HEIGHT: f32 = 420.0;

fn open_request_id() -> Id {
    Id::unique("inbox-open-request")
}

/// Opens the notifications from the keyboard, the next time the bell is drawn.
pub fn request_open(ctx: &eframe::egui::Context) {
    ctx.data_mut(|d| d.insert_temp(open_request_id(), true));
    ctx.request_repaint();
}

/// Bell with the unread count; clicking it opens the list of notices.
pub fn bell(ui: &mut Ui, state: &AppState, inbox: &Inbox, pool: &SessionPool, actions: &mut Vec<Action>) {
    let approvals = inbox_approvals::pending(state, pool);
    let hint = crate::keymap_hint::with_hint("Notifications", "inbox.open");
    let response = bell_icon(ui, inbox.unread() + approvals.len(), !approvals.is_empty()).on_hover_text(hint);
    if ui.data_mut(|d| d.remove_temp::<bool>(open_request_id())).is_some() {
        eframe::egui::Popup::open_id(ui.ctx(), eframe::egui::Popup::default_response_id(&response));
    }
    let filter = Id::unique("inbox-unread-only");
    design::popup(ui, &response, WIDTH, |ui| contents(ui, inbox, &approvals, filter, actions));
}

/// "3 new · 1 waiting for approval", or that nothing is.
fn subtitle(unread: usize, waiting: usize) -> String {
    let mut parts = Vec::new();
    if unread > 0 {
        parts.push(format!("{unread} new"));
    }
    if waiting > 0 {
        parts.push(format!("{waiting} waiting for approval"));
    }
    if parts.is_empty() { "You're all caught up".into() } else { parts.join(" · ") }
}

fn contents(ui: &mut Ui, inbox: &Inbox, approvals: &[Approval], filter: Id, actions: &mut Vec<Action>) {
    let mut unread_only = ui.data(|d| d.get_temp(filter)).unwrap_or(false);
    let unread = inbox.unread();
    design::header(ui, "Notifications", Some(&subtitle(unread, approvals.len())), |ui| {
        if unread > 0 && button(ui, "Mark all read", Tone::Secondary).clicked() {
            actions.push(Action::MarkNoticesRead);
        }
    });
    inbox_approvals::section(ui, approvals, actions);
    let total = inbox.notices().len();
    if total > 0 {
        let options = [("All", Some(total)), ("Unread", Some(unread))];
        if let Some(picked) = design::segmented(ui, &options, usize::from(unread_only)) {
            unread_only = picked == 1;
            ui.data_mut(|d| d.insert_temp(filter, unread_only));
        }
    }
    let notices: Vec<&Notice> = inbox.notices().iter().rev().filter(|n| !unread_only || !n.read).collect();
    if notices.is_empty() {
        inbox_rows::empty(ui, unread_only);
    } else {
        let now = now_secs();
        ScrollArea::vertical().max_height(MAX_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for notice in notices {
                if ui.push_id(notice.id, |ui| inbox_rows::notice_row(ui, notice, now)).inner.clicked() {
                    actions.push(Action::OpenNotice(notice.id));
                    ui.close();
                }
            }
        });
    }
    if inbox.notices().is_empty() {
        return;
    }
    design::divider(ui);
    ui.horizontal(|ui| {
        right_aligned(ui, |ui| {
            if text_button(ui, "Clear all", TEXT_SECONDARY).clicked() {
                actions.push(Action::ClearNotices);
            }
        });
    });
}

/// Outlined bell, with a badge showing `unread` when non-zero; orange while an approval waits.
fn bell_icon(ui: &mut Ui, unread: usize, urgent: bool) -> Response {
    let (rect, response, color) = icon_button_frame(ui, false);
    let stroke = Stroke::new(1.3, color);
    let c = rect.center();
    // Dome on straight shoulders that flare into the rim; the clapper hangs below.
    let (radius, dome_y, shoulder_y, rim_y) = (4.2, c.y - 1.5, c.y + 3.0, c.y + 4.5);
    let mut outline = vec![pos2(c.x - 6.0, rim_y), pos2(c.x - 4.6, shoulder_y)];
    outline.extend((0..=10).map(|i| {
        let angle = std::f32::consts::PI * (1.0 + i as f32 / 10.0);
        pos2(c.x + radius * angle.cos(), dome_y + radius * angle.sin())
    }));
    outline.extend([pos2(c.x + 4.6, shoulder_y), pos2(c.x + 6.0, rim_y)]);
    let painter = ui.painter();
    painter.add(Shape::closed_line(outline, stroke));
    painter.line_segment([pos2(c.x - 1.5, rim_y + 2.2), pos2(c.x + 1.5, rim_y + 2.2)], stroke);
    if unread > 0 {
        let badge = rect.right_top() + vec2(-7.0, 7.0);
        let fill = if urgent { AGENT } else { accent(ui) };
        painter.circle_filled(badge, 5.5, fill);
        let count = if unread > 9 { "9+".to_string() } else { unread.to_string() };
        painter.text(
            badge,
            Align2::CENTER_CENTER,
            count,
            FontId::proportional(TEXT_BADGE),
            design::on_color(fill),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use eframe::egui::{CentralPanel, Context, RawInput};
    use uuid::Uuid;

    use super::*;
    use crate::agent_events::AgentStatus;
    use crate::inbox::Source;

    #[test]
    fn lists_notices_and_honours_the_unread_filter() {
        let mut inbox = Inbox::default();
        let source = Source { repo: Uuid::nil(), tab: Uuid::nil(), pane: Uuid::nil() };
        inbox.push(source, AgentStatus::Done, "Done", "repo · tab".into(), String::new());
        inbox.push(
            source,
            AgentStatus::Error,
            "Command failed in 20s",
            "repo · tab".into(),
            "cargo test".into(),
        );
        inbox.mark_read(1);
        let ctx = Context::default();
        let filter = Id::unique("test-unread-only");
        let rows = |unread_only: bool| {
            ctx.data_mut(|d| d.insert_temp(filter, unread_only));
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                CentralPanel::default().show(ui, |ui| contents(ui, &inbox, &[], filter, &mut actions));
            });
            output.textures_delta.clear();
            output.shapes.len()
        };
        assert!(rows(false) > rows(true));
    }
}
