//! Small rounded labels after a tab's title for what runs in it: queued prompts, a dev server's
//! port. The tab stays one click target; a chip only explains itself on hover.

use eframe::egui::{Color32, CornerRadius, FontId, Galley, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;

use super::agent_status;
use super::design::{RADIUS_CHIP, TEXT_MICRO, success};
use super::widgets::muted;
use crate::agent_events::AgentStatus;
use crate::model::Tab;
use crate::prompt_queue;
use crate::session_pool::SessionPool;

/// Space around a chip's text, and between chips.
const PADDING_X: f32 = 6.0;
const HEIGHT: f32 = 17.0;
pub const GAP: f32 = 6.0;

pub struct Chip {
    pub text: String,
    pub color: Color32,
    pub tip: String,
    /// Drawn filled, for a state that wants the user (a paused queue).
    pub strong: bool,
    /// Clicking the chip opens this address instead of selecting the tab.
    pub url: Option<String>,
}

fn galley(ui: &Ui, chip: &Chip) -> Arc<Galley> {
    let color = if chip.strong { super::design::on_color(chip.color) } else { chip.color };
    ui.painter().layout_no_wrap(chip.text.clone(), FontId::proportional(TEXT_MICRO), color)
}

/// The room `chips` take after a title, gaps included.
pub fn width(ui: &Ui, chips: &[Chip]) -> f32 {
    chips.iter().map(|chip| galley(ui, chip).size().x + 2.0 * PADDING_X + GAP).sum()
}

/// Paints `chips` from `left`, centred on `y`; returns each chip's rect for hover tips.
pub fn paint(ui: &Ui, left: f32, y: f32, chips: &[Chip]) -> Vec<Rect> {
    let mut x = left;
    chips
        .iter()
        .map(|chip| {
            let text = galley(ui, chip);
            let rect =
                Rect::from_min_size(pos2(x, y - HEIGHT / 2.0), vec2(text.size().x + 2.0 * PADDING_X, HEIGHT));
            let radius = CornerRadius::same(RADIUS_CHIP);
            let (fill, stroke) = if chip.strong {
                (chip.color, Stroke::NONE)
            } else {
                (chip.color.gamma_multiply(0.12), Stroke::new(1.0, chip.color.gamma_multiply(0.45)))
            };
            ui.painter().rect(rect, radius, fill, stroke, StrokeKind::Inside);
            let color = text.job.sections.first().map(|s| s.format.color).unwrap_or(chip.color);
            ui.painter().galley(rect.center() - text.size() / 2.0, text, color);
            x = rect.right() + GAP;
            rect
        })
        .collect()
}

/// What runs in `tab` worth a glance: prompts queued for its agent.
pub fn for_tab(ui: &Ui, tab: &Tab, pool: &SessionPool) -> Vec<Chip> {
    let mut chips = Vec::new();
    let queued: usize = tab.panes.iter().map(|p| p.queue.len()).sum();
    if queued > 0 {
        let paused = tab.panes.iter().any(|p| prompt_queue::paused(&p.queue, pool.agent_status(p.id)));
        let keys = crate::keymap_hint::hint("agent.queue_prompt");
        let (text, color, tip) = if paused {
            let tip = format!("{queued} queued, waiting until the agent finishes what it asks you about");
            (format!("Paused · {queued}"), agent_status::color(ui, AgentStatus::NeedsInput), tip)
        } else {
            (
                format!("{queued} queued"),
                muted(ui),
                format!("{queued} prompts sent one by one as the agent finishes"),
            )
        };
        let tip = if keys.is_empty() { tip } else { format!("{tip} · {keys} to edit") };
        chips.push(Chip { text, color, tip, strong: paused, url: None });
    }
    // Dev servers the tab started, while they are up: a click opens them.
    for (url, port) in tab.panes.iter().filter_map(|p| pool.get(p.id)).flat_map(|s| s.dev_urls()) {
        if !chips.iter().any(|c| c.url.as_deref() == Some(url.as_str())) {
            let tip = format!("{url} is up · click to open it");
            chips.push(Chip {
                text: format!(":{port}"),
                color: success(ui),
                tip,
                strong: false,
                url: Some(url.clone()),
            });
        }
    }
    chips
}
