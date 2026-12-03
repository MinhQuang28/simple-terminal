//! A saved layout drawn small: its panes as rounded blocks in their split proportions, agents in
//! the accent, panes that run a command in green, plain shells in grey.

use eframe::egui::{CornerRadius, Rect, Response, Sense, Ui, pos2, vec2};

use super::design::success;
use super::widgets::accent;
use crate::layout_preset::Cell;
use crate::model::SplitDir;

const GAP: f32 = 1.5;

/// Allocates `size` and draws `cell` in it.
pub fn show(ui: &mut Ui, cell: &Cell, size: eframe::egui::Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    paint(ui, rect, cell);
    response
}

pub fn paint(ui: &Ui, rect: Rect, cell: &Cell) {
    match cell {
        Cell::Pane { agent, command } => {
            let color = if *agent {
                accent(ui).gamma_multiply(0.75)
            } else if !command.trim().is_empty() {
                success(ui).gamma_multiply(0.6)
            } else {
                ui.visuals().text_color().gamma_multiply(0.22)
            };
            ui.painter().rect_filled(rect, CornerRadius::same(2), color);
        }
        Cell::Split { dir, sizes, children } => {
            let total: f32 = sizes.iter().sum::<f32>().max(f32::EPSILON);
            let length = match dir {
                SplitDir::Right => rect.width(),
                SplitDir::Down => rect.height(),
            } - GAP * children.len().saturating_sub(1) as f32;
            let mut at = 0.0;
            for (index, child) in children.iter().enumerate() {
                let share = sizes.get(index).copied().unwrap_or(1.0 / children.len() as f32) / total;
                let span = length * share;
                let part = match dir {
                    SplitDir::Right => {
                        Rect::from_min_size(pos2(rect.left() + at, rect.top()), vec2(span, rect.height()))
                    }
                    SplitDir::Down => {
                        Rect::from_min_size(pos2(rect.left(), rect.top() + at), vec2(rect.width(), span))
                    }
                };
                paint(ui, part, child);
                at += span + GAP;
            }
        }
    }
}
