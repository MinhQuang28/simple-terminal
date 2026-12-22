//! Saved tab layouts on the Presets & layouts page: each with its shape, name and what it opens.

use eframe::egui::{Align, Layout, RichText, Ui, vec2};

use super::controls::{card, section_label};
use crate::model::Settings;
use crate::ui::design::{TEXT_BODY, TEXT_SECONDARY};
use crate::ui::layout_thumbnail;
use crate::ui::widgets::{glyph_button, muted};

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Layouts");
    card(ui, |card| {
        if settings.layouts.is_empty() {
            card.block(|ui| {
                let text = "Save a tab's splits and what each pane runs with “Save layout…” in its \
                            menu, then open it from any repo's + menu or start a repo with it.";
                ui.label(RichText::new(text).size(TEXT_SECONDARY).color(muted(ui)));
            });
            return;
        }
        let mut remove = None;
        for (index, layout) in settings.layouts.iter().enumerate() {
            card.block(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    layout_thumbnail::show(ui, &layout.root, vec2(46.0, 30.0));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let name = RichText::new(&layout.name)
                            .size(TEXT_BODY)
                            .color(ui.visuals().strong_text_color());
                        ui.label(name);
                        ui.label(RichText::new(summary(&layout.root)).size(TEXT_SECONDARY).color(muted(ui)));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glyph_button(ui, "×").on_hover_text("Delete this layout").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            });
        }
        if let Some(index) = remove {
            settings.layouts.remove(index);
        }
    });
}

/// "3 panes · 1 agent · npm run dev".
fn summary(root: &crate::layout_preset::Cell) -> String {
    let (panes, agents) = (root.panes(), root.agents());
    let mut parts = vec![if panes == 1 { "1 pane".to_string() } else { format!("{panes} panes") }];
    if agents > 0 {
        parts.push(if agents == 1 { "1 agent".to_string() } else { format!("{agents} agents") });
    }
    parts.extend(commands(root));
    parts.join(" · ")
}

fn commands(cell: &crate::layout_preset::Cell) -> Vec<String> {
    use crate::layout_preset::Cell;
    match cell {
        Cell::Pane { command, .. } if !command.trim().is_empty() => vec![command.trim().to_string()],
        Cell::Pane { .. } => Vec::new(),
        Cell::Split { children, .. } => children.iter().flat_map(commands).collect(),
    }
}
