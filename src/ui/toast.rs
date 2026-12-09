//! A short message that floats above the status bar for a few seconds, for things that
//! finished quietly (a commit, a branch switch). Failures also go to the inbox, with details.
//!
//! Its mark says what kind of news it is, so a failure never wears a success check, and it eases
//! in and out rather than popping on and off.

use std::time::Duration;

use eframe::egui::{Align2, Area, Color32, Context, FontId, Id, Margin, Order, RichText, Sense, Ui, vec2};

use super::design::{self, TEXT_BODY, danger, space, surface_frame};
use super::widgets::accent;

/// How long a toast stays readable: failures longer, as they need reading.
const SHOWN_FOR: f64 = 3.0;
const ERROR_SHOWN_FOR: f64 = 5.0;
const FADE_IN: f64 = 0.18;
const FADE_OUT: f64 = 0.28;
/// How far it rises into place as it appears, and sinks as it goes.
const SLIDE: f32 = 8.0;
/// Distance from the window's bottom edge, clear of the status bar.
const BOTTOM_OFFSET: f32 = 44.0;

/// What kind of news a toast carries, which picks its mark.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Something finished as asked: a green check.
    Success,
    /// Neutral news, or work just started: an accent dot.
    Info,
    /// Something failed or was refused: a red mark.
    Error,
}

#[derive(Clone)]
struct Toast {
    text: String,
    kind: Kind,
    shown_at: f64,
    until: f64,
}

fn id() -> Id {
    Id::unique("repodeck-toast")
}

/// Reports something that finished as asked.
pub fn success(ctx: &Context, text: impl Into<String>) {
    post(ctx, Kind::Success, text.into());
}

/// Reports neutral news, or work that just started.
pub fn info(ctx: &Context, text: impl Into<String>) {
    post(ctx, Kind::Info, text.into());
}

/// Reports a failure or refusal.
pub fn error(ctx: &Context, text: impl Into<String>) {
    post(ctx, Kind::Error, text.into());
}

/// Shows `text`, replacing any toast still up. A toast already on screen is swapped in place
/// instead of fading in again, so a quick follow-up doesn't flicker.
fn post(ctx: &Context, kind: Kind, text: String) {
    let now = ctx.input(|i| i.time);
    let visible = ctx.data(|d| d.get_temp::<Toast>(id())).is_some_and(|t| now < t.until);
    let shown_at = if visible { now - FADE_IN } else { now };
    let until = now + if kind == Kind::Error { ERROR_SHOWN_FOR } else { SHOWN_FOR };
    ctx.data_mut(|d| d.insert_temp(id(), Toast { text, kind, shown_at, until }));
    ctx.request_repaint();
}

/// How visible the toast is at `now`, 0 to 1, eased at both ends.
fn presence(toast: &Toast, now: f64) -> f32 {
    let entering = ((now - toast.shown_at) / FADE_IN).clamp(0.0, 1.0);
    let leaving = ((toast.until - now) / FADE_OUT).clamp(0.0, 1.0);
    ease_out(entering.min(leaving) as f32)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Draws the current toast, if any; call once a frame.
pub fn show(ctx: &Context) {
    let Some(toast) = ctx.data(|d| d.get_temp::<Toast>(id())) else { return };
    let now = ctx.input(|i| i.time);
    if now >= toast.until {
        ctx.data_mut(|d| d.remove::<Toast>(id()));
        return;
    }
    let presence = presence(&toast, now);
    let lift = SLIDE * (1.0 - presence);
    Area::new(id())
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -BOTTOM_OFFSET + lift))
        .interactable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(presence);
            // One line: as roomy as a popup at its ends, a button's height overall.
            let margin = Margin::symmetric(space::M as i8, space::S as i8);
            surface_frame(ui.visuals(), 0).inner_margin(margin).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    mark(ui, toast.kind);
                    ui.label(RichText::new(&toast.text).size(TEXT_BODY));
                });
            });
        });
    // Every frame while it moves; otherwise not until it starts to leave.
    let settled = now - toast.shown_at >= FADE_IN && toast.until - now > FADE_OUT;
    if settled {
        ctx.request_repaint_after(Duration::from_secs_f64(toast.until - now - FADE_OUT));
    } else {
        ctx.request_repaint();
    }
}

/// The kind's mark: its glyph on a tinted disc.
fn mark(ui: &mut Ui, kind: Kind) {
    let (color, glyph): (Color32, &str) = match kind {
        Kind::Success => (design::success(ui), "✓"),
        Kind::Info => (accent(ui), "i"),
        Kind::Error => (danger(ui), "!"),
    };
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 10.0, color.gamma_multiply(0.18));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(12.0), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast(shown_at: f64, until: f64) -> Toast {
        Toast { text: String::new(), kind: Kind::Info, shown_at, until }
    }

    #[test]
    fn eases_in_holds_and_eases_out() {
        let t = toast(10.0, 13.0);
        assert_eq!(presence(&t, 10.0), 0.0);
        assert!(presence(&t, 10.0 + FADE_IN / 2.0) > 0.5);
        assert_eq!(presence(&t, 11.5), 1.0);
        assert!(presence(&t, 13.0 - FADE_OUT / 2.0) < 1.0);
        assert_eq!(presence(&t, 13.0), 0.0);
    }

    #[test]
    fn a_follow_up_swaps_in_place_and_a_failure_stays_longer() {
        let ctx = Context::default();
        info(&ctx, "Cloning");
        error(&ctx, "Couldn't clone");
        let shown = ctx.data(|d| d.get_temp::<Toast>(id())).unwrap();
        assert_eq!(shown.kind, Kind::Error);
        assert_eq!(presence(&shown, ctx.input(|i| i.time)), 1.0);
        assert!(shown.until - shown.shown_at > SHOWN_FOR);
    }
}
