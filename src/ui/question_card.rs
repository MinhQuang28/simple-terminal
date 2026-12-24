//! The question an agent out of sight ended its turn with, at the foot of the sidebar: where it
//! was asked, all of it, and short replies to send without leaving what is on screen.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Context, CornerRadius, FontId, Frame, Galley, Id, Label, Layout, Margin, Panel, RichText, Stroke,
    Ui, vec2,
};
use uuid::Uuid;

use super::Action;
use super::buttons::{Tone, button, button_width};
use super::design::{RADIUS_SURFACE, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, hairline, medium, space};
use super::widgets::{ago, avatar, glyph_button, muted, right_aligned, text_button};
use crate::agent_question::{Replies, last_question};
use crate::keymap_hint::with_hint;
use crate::model::now_secs;

/// The most lines a question takes up. Of a longer one only the end shows, and it only opens:
/// what can't be read here is answered where it can.
const MAX_LINES: usize = 6;
/// How long a question has to be up before its buttons work, in seconds, so a click aimed at what
/// was there a moment ago never answers it.
const SETTLE: f64 = 0.6;
const FADE_IN: f64 = 0.18;
const AVATAR: f32 = 28.0;
/// Room between the "×" and the edge of its square.
const INSET: f32 = 6.0;

/// A question waiting in a pane that isn't on screen.
#[derive(Clone)]
pub struct Waiting {
    pub pane: Uuid,
    pub repo: String,
    pub session: String,
    pub question: String,
    /// When it was asked, in Unix seconds.
    pub asked_at: u64,
    /// Short answers, where one would do and nothing else would go out with it.
    pub replies: Option<Replies>,
}

impl Waiting {
    fn is(&self, other: &Self) -> bool {
        (self.pane, self.asked_at) == (other.pane, other.asked_at)
    }
}

/// The question on screen.
#[derive(Clone)]
struct Shown {
    waiting: Waiting,
    since: f64,
    /// The pass it was last drawn in.
    pass: u64,
    /// The yes its button sends, once that takes clicks.
    yes: Option<&'static str>,
}

/// What was clicked in the card.
enum Click {
    Reply(String),
    Open,
    Dismiss,
    /// On to the next question, leaving this one waiting.
    Next,
}

fn id() -> Id {
    Id::unique("question-card")
}

/// The yes on offer in the sidebar right now, with the pane it goes to and when that asked.
pub fn yes_on_offer(ctx: &Context) -> Option<(Uuid, u64, &'static str)> {
    let shown = ctx.data(|d| d.get_temp::<Shown>(id()))?;
    let on_screen = shown.pass + 1 >= ctx.cumulative_pass_nr();
    Some((shown.waiting.pane, shown.waiting.asked_at, shown.yes.filter(|_| on_screen)?))
}

/// Shows one of `questions` above what is already at the foot of `ui`, sliding in and out of view.
pub fn show(ui: &mut Ui, questions: &[Waiting], actions: &mut Vec<Action>) {
    let now = ui.input(|i| i.time);
    let before = ui.data(|d| d.get_temp::<Shown>(id()));
    // The one on screen stays until it is dealt with, so nothing changes under the pointer.
    let same = before.as_ref().and_then(|s| questions.iter().position(|w| w.is(&s.waiting)));
    let current = questions.get(same.unwrap_or(0));
    let since = before.as_ref().filter(|_| same.is_some() || current.is_none()).map_or(now, |s| s.since);
    // The last one is drawn on while it slides out.
    let drawn = current.cloned().or(before.map(|s| s.waiting));
    let live = current.is_some() && now - since >= SETTLE;

    let mut open = current.is_some();
    let margin = Margin { top: space::S as i8, bottom: space::S as i8, ..Margin::ZERO };
    let panel = Panel::bottom("sidebar-question").resizable(false).show_separator_line(false);
    // Called with nothing to show as well, which keeps the ids of what follows it the same.
    let shown = panel.frame(Frame::new().inner_margin(margin)).show_collapsible(ui, &mut open, |ui| {
        ui.multiply_opacity(((now - since) / FADE_IN).clamp(0.0, 1.0) as f32);
        drawn.as_ref().map(|waiting| card(ui, waiting, questions.len().saturating_sub(1)))
    });
    let (Some((yes, clicked)), Some(waiting)) = (shown.and_then(|s| s.inner), drawn) else {
        ui.data_mut(|d| d.remove::<Shown>(id()));
        return;
    };
    if !live {
        ui.ctx().request_repaint();
    }
    let Waiting { pane, asked_at, .. } = waiting;
    let pass = ui.ctx().cumulative_pass_nr();
    let mut shown = Shown { waiting, since, pass, yes: yes.filter(|_| live) };
    match clicked.filter(|_| live) {
        Some(Click::Reply(text)) => actions.push(Action::ReplyToAgent { pane, asked_at, text }),
        Some(Click::Open) => actions.push(Action::GoToPane(pane)),
        Some(Click::Dismiss) => actions.push(Action::DismissQuestion(pane)),
        Some(Click::Next) => {
            let next = questions[(same.unwrap_or(0) + 1) % questions.len()].clone();
            shown = Shown { waiting: next, since: now, pass, yes: None };
        }
        None => {}
    }
    ui.data_mut(|d| d.insert_temp(id(), shown));
}

/// Draws the card, with `more` questions behind this one; returns the yes it offers and what was
/// clicked.
fn card(ui: &mut Ui, waiting: &Waiting, more: usize) -> (Option<&'static str>, Option<Click>) {
    let padding = space::M as i8;
    // The "×" sits in a square with room around it, so its side of the card keeps less.
    let inner = Margin { right: padding - INSET as i8, ..Margin::same(padding) };
    let frame = Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(Stroke::new(1.0, hairline(ui)))
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(inner);
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(space::S, space::M);
        let moved = header(ui, waiting, more);
        let width = ui.available_width() - INSET;
        let mut text = question_text(ui, waiting.question.clone(), width);
        let whole = !text.elided;
        if !whole {
            // What a long one comes down to, rather than how it starts.
            text = question_text(ui, format!("… {}", last_question(&waiting.question)), width);
        }
        ui.add(Label::new(text).selectable(false));
        let replies = waiting.replies.as_ref().filter(|_| whole);
        let answered = answers(ui, width, replies);
        (replies.map(|r| r.yes), moved.or(answered))
    });
    shown.inner
}

fn question_text(ui: &Ui, text: String, width: f32) -> Arc<Galley> {
    let font = FontId::proportional(TEXT_SECONDARY);
    let mut job = LayoutJob::simple(text, font, ui.visuals().text_color(), width);
    job.wrap.max_rows = MAX_LINES;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The repo over how long ago its agent asked and in which session, with the ways past it.
fn header(ui: &mut Ui, waiting: &Waiting, more: usize) -> Option<Click> {
    let row = vec2(ui.available_width(), AVATAR);
    let shown = ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        avatar(ui, &waiting.repo, AVATAR);
        let mut clicked = None;
        right_aligned(ui, |ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            if glyph_button(ui, "×").on_hover_text("Dismiss; the session stays as it is").clicked() {
                clicked = Some(Click::Dismiss);
            }
            if more > 0 {
                let next = text_button(ui, &format!("+{more}"), TEXT_CAPTION);
                if next.on_hover_text("Show the next question; this one keeps waiting").clicked() {
                    clicked = Some(Click::Next);
                }
                ui.add_space(space::XS);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let name = RichText::new(&waiting.repo).font(medium(TEXT_BODY));
                ui.add(Label::new(name).truncate().selectable(false));
                let caption = format!("{} · {}", ago(waiting.asked_at, now_secs()), waiting.session);
                let caption = RichText::new(caption).size(TEXT_CAPTION).color(muted(ui));
                ui.add(Label::new(caption).truncate().selectable(false));
            });
        });
        clicked
    });
    shown.inner
}

/// The replies that can be sent from here, and the way to the session for any other, within
/// `width`.
fn answers(ui: &mut Ui, width: f32, replies: Option<&Replies>) -> Option<Click> {
    ui.set_max_width(width);
    ui.spacing_mut().item_spacing.y = space::S;
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(yes) = replies.map(|r| r.yes)
            && button(ui, yes, Tone::Primary).on_hover_text(with_hint("Send", "agent.reply_yes")).clicked()
        {
            clicked = Some(Click::Reply(yes.into()));
        }
        let open = if replies.is_some() { Tone::Secondary } else { Tone::Primary };
        if button(ui, "Open", open).clicked() {
            clicked = Some(Click::Open);
        }
        let Some(push) = replies.and_then(|r| r.push.as_ref()) else { return };
        let named = button_width(ui, &push.named) <= width;
        let text = if named { &push.named } else { &push.short };
        let mut response = button(ui, text, Tone::Secondary);
        if !named {
            response = response.on_hover_text(format!("The branch is {}", push.branch));
        }
        if response.clicked() {
            clicked = Some(Click::Reply(text.clone()));
        }
    });
    clicked
}

#[cfg(test)]
#[path = "question_card_tests.rs"]
mod tests;
