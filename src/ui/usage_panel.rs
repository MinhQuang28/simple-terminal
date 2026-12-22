//! Subscription usage: a pill in the top bar with the share left, which opens a card with a dial
//! for one limit, whether it lasts until its reset, and a row per limit to pick from.

use eframe::egui::{Color32, CornerRadius, FontId, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use jiff::{Timestamp, tz::TimeZone};

use super::Action;
use super::claude_icon;
use super::design::{self, TEXT_SECONDARY, hairline, space};
use super::program_icon;
use super::usage_dial::{self, Reading, RowText};
use super::widgets::{ago, glyph_button, icon_button_frame, muted};
use crate::agent_launch::Agent;
use crate::claude_status_line::{StatusLine, Window, duration, now};
use crate::model::AppState;
use crate::programs;
use crate::usage_pace::{Level, left, level, pace};

const WIDTH: f32 = 320.0;
const ICON: f32 = 22.0;
const WEEK: u64 = 7 * 86_400;

/// `limits` are the account-wide usage of `agent`'s subscription; `context` is the active agent
/// pane's.
pub fn gauge(
    ui: &mut Ui,
    state: &AppState,
    agent: Agent,
    limits: Option<&StatusLine>,
    context: Option<f64>,
    actions: &mut Vec<Action>,
) {
    let now = now();
    let windows = limits.map(StatusLine::windows).unwrap_or_default();
    let response = match tightest(&windows, now) {
        Some(window) => pill(ui, &reading(state, window, now)),
        None => gauge_icon(ui),
    };
    let response = response.on_hover_text(format!("{} usage", agent.label()));
    design::popup(ui, &response, WIDTH, |ui| contents(ui, state, agent, limits, context, actions));
}

fn contents(
    ui: &mut Ui,
    state: &AppState,
    agent: Agent,
    limits: Option<&StatusLine>,
    context: Option<f64>,
    actions: &mut Vec<Action>,
) {
    let now = now();
    let updated = limits.map(|limits| {
        format!("Updated {} ago", ago(limits.reported_at, now)).replace("now ago", "just now")
    });
    let icon = |ui: &Ui, rect| match agent {
        Agent::Claude => claude_icon::paint(ui.painter(), rect),
        _ => program_icon::paint(ui.painter(), rect, programs::agent(agent)),
    };
    let subtitle = updated.as_deref().unwrap_or("Subscription limits");
    design::header_beside(ui, ICON, icon, agent.label(), Some(subtitle), |ui| {
        // Only Claude can be asked; the others report as they work.
        if agent == Agent::Claude && glyph_button(ui, "↻").on_hover_text("Ask Claude again").clicked() {
            actions.push(Action::RefreshUsage);
        }
    });
    match limits {
        Some(limits) => windows(ui, state, agent, &limits.windows(), now),
        None => {
            let text = match agent {
                Agent::Claude => "Asking Claude for your limits. They show for Pro and Max plans.",
                _ => "No limits reported yet.",
            };
            ui.label(RichText::new(text).color(muted(ui)).size(TEXT_SECONDARY));
        }
    }
    if let Some(used) = context {
        design::divider(ui);
        let left = (100.0 - used).clamp(0.0, 100.0);
        let reading = Reading { left, color: level_color(state, level(left, None)), expected: None };
        let text = RowText {
            name: "Context window".into(),
            scope: None,
            note: "This pane".into(),
            note_end: format!("{used:.0}% used"),
        };
        usage_dial::row(ui, &reading, &text, None);
    }
}

/// The dial for one limit, the tightest until another is picked, over a row for each.
fn windows(ui: &mut Ui, state: &AppState, agent: Agent, windows: &[Window], now: u64) {
    let picked_id = ui.scope_id().with(("usage-window", agent.label()));
    let picked: Option<String> = ui.data(|d| d.get_temp(picked_id));
    let picked = picked.and_then(|key| windows.iter().find(|w| w.key == key));
    let Some(shown) = picked.or_else(|| tightest(windows, now)) else { return };

    let (name, scope) = names(agent, windows, shown);
    let caption = [Some(name), scope, Some("left".into())].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let dial = reading(state, shown, now);
    usage_dial::dial(ui, &dial, &caption);
    if let Some(pace) = pace(shown, now) {
        let (verdict, outlook) = pace.words();
        usage_dial::verdict(ui, dial.color, (&verdict, &outlook));
    }
    ui.add_space(space::XS);
    ui.spacing_mut().item_spacing.y = space::XS;
    for window in windows {
        let (name, scope) = names(agent, windows, window);
        let (note, note_end) = match window.limit.resets_at.checked_sub(now).filter(|left| *left > 0) {
            Some(left) => (format!("Resets {}", clock(window.limit.resets_at, now)), format!("in {}", duration(left))),
            None => ("Reset since the last report".into(), String::new()),
        };
        let text = RowText { name, scope, note, note_end };
        let selected = window.key == shown.key;
        if usage_dial::row(ui, &reading(state, window, now), &text, Some(selected)).clicked() {
            ui.data_mut(|d| d.insert_temp(picked_id, window.key.clone()));
        }
    }
}

/// The window with the least left.
fn tightest(windows: &[Window], now: u64) -> Option<&Window> {
    windows.iter().min_by(|a, b| left(a, now).total_cmp(&left(b, now)))
}

fn reading(state: &AppState, window: &Window, now: u64) -> Reading {
    let (left, pace) = (left(window, now), pace(window, now));
    let color = level_color(state, level(left, pace));
    Reading { left, color, expected: pace.map(|p| p.expected_left) }
}

/// "Weekly" and what it covers. The general limit says so only beside one for a single model.
fn names(agent: Agent, windows: &[Window], window: &Window) -> (String, Option<String>) {
    let label = window.label();
    if let Some((span, scope)) = label.split_once(" · ") {
        return (span.into(), Some(scope.into()));
    }
    let scoped = windows.iter().any(|w| w.label().split_once(" · ").is_some_and(|(span, _)| span == label));
    // Antigravity counts Gemini and all other models apart.
    let general = if agent == Agent::Antigravity { "Gemini" } else { "All models" };
    (label, scoped.then(|| general.into()))
}

/// The local time of `at`, with the day unless that is today: "8 PM", "Thu 8:30 PM", "Jan 4".
fn clock(at: u64, now: u64) -> String {
    let local = |secs: u64| {
        let time = Timestamp::from_second(i64::try_from(secs).unwrap_or_default()).unwrap_or_default();
        time.to_zoned(TimeZone::system())
    };
    let (at_local, today) = (local(at), local(now).date());
    let time = if at_local.minute() == 0 { "%-I %p" } else { "%-I:%M %p" };
    let format = match at.saturating_sub(now) {
        _ if at_local.date() == today => time.to_string(),
        0..WEEK => format!("%a {time}"),
        _ => "%b %-d".into(),
    };
    at_local.strftime(&format).to_string()
}

fn level_color(state: &AppState, level: Level) -> Color32 {
    let theme = &state.settings.theme;
    match level {
        Level::Good => theme.success(),
        Level::Low => theme.modified(),
        Level::Critical => theme.danger(),
    }
}

/// The share left of the tightest limit, in an outlined pill coloured by whether that will do.
fn pill(ui: &mut Ui, reading: &Reading) -> Response {
    let color = reading.color;
    let text = format!("{:.0}%", reading.left);
    let galley = ui.painter().layout_no_wrap(text, FontId::proportional(TEXT_SECONDARY), color);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), Sense::click());
    let radius = CornerRadius::same(12);
    if response.hovered() {
        ui.painter().rect_filled(rect, radius, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, hairline(ui)), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// A grey speedometer, shown until Claude has reported the limits.
fn gauge_icon(ui: &mut Ui) -> Response {
    let (rect, response, color) = icon_button_frame(ui, false);
    let center = rect.center() + vec2(0.0, 2.5);
    let radius = 6.5;
    let at = |share: f32, radius: f32| {
        let angle = std::f32::consts::PI * (1.0 + share);
        pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin())
    };
    let painter = ui.painter();
    painter
        .add(Shape::line((0..=16).map(|i| at(i as f32 / 16.0, radius)).collect(), Stroke::new(1.6, color)));
    painter.line_segment([center, at(0.15, radius - 1.5)], Stroke::new(1.6, color));
    painter.circle_filled(center, 1.4, color);
    response
}
