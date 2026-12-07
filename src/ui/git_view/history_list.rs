//! Git Plus's History list: the search capsule (`author:`, `path:`, a SHA), the All and Graph
//! chips, and the commits a page at a time, the next page loading as the end scrolls in.

use eframe::egui::{CornerRadius, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2};

use super::colors::{self, spacing};
use super::commit_menu;
use super::commit_row;
use super::icons::{self, Icon};
use crate::git_view_history::History;
use crate::model::Repo;
use crate::ui::Action;

pub fn show(ui: &mut Ui, repo: &Repo, h: &mut History, actions: &mut Vec<Action>) {
    search(ui, h);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        chip(ui, "All", &mut h.all).on_hover_text("Show commits from all branches");
        chip(ui, "Graph", &mut h.show_graph).on_hover_text("Show the commit graph");
    });
    ui.add_space(spacing::XS);
    if h.commits.is_empty() {
        let text = match (h.loading, h.query.is_empty()) {
            (true, _) => "Loading…".to_string(),
            (false, true) => "No commits".to_string(),
            (false, false) => format!("No commits match “{}”", h.query),
        };
        ui.add_space(spacing::L);
        ui.vertical_centered(|ui| ui.label(RichText::new(text).color(colors::secondary(ui))));
        return;
    }
    // Lanes only make sense for the whole history, not a search's scattered hits.
    let graph = h.show_graph
        && crate::git_plus::history::Query::parse(&h.query).is_empty()
        && h.graph.len() == h.commits.len();
    let lanes = if graph { h.graph.iter().map(|r| r.width).max().unwrap_or(1).min(8) } else { 0 };
    let count = h.commits.len();
    let mut clicked = None;
    ScrollArea::vertical().id_salt(("git-history", repo.id)).auto_shrink(false).show_rows(
        ui,
        commit_row::HEIGHT,
        count,
        |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if range.end + 20 >= count && h.has_more {
                h.want_more = true;
            }
            for index in range {
                let commit = &h.commits[index];
                let row = graph.then(|| (&h.graph[index], lanes));
                let head = h.head.as_deref() == Some(&commit.hash);
                let selected = h.selected.as_deref() == Some(&commit.hash);
                let response = commit_row::show(ui, commit, row, selected, head, h.all || graph);
                if response.clicked() {
                    clicked = Some(commit.hash.clone());
                }
                response.context_menu(|ui| {
                    commit_menu::show(ui, repo, commit, head, &h.branches, &mut h.prompt, actions)
                });
            }
        },
    );
    if let Some(hash) = clicked {
        h.selected = Some(hash);
    }
}

fn search(ui: &mut Ui, h: &mut History) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover()).0;
    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        colors::header_background(ui),
        Stroke::new(1.0, colors::separator(ui)),
        StrokeKind::Inside,
    );
    let secondary = colors::secondary(ui);
    icons::paint(
        ui,
        Rect::from_center_size(rect.left_center() + vec2(16.0, 0.0), vec2(13.0, 13.0)),
        Icon::Search,
        secondary,
    );
    let field = TextEdit::singleline(&mut h.query)
        .hint_text("Search  ·  author:name  path:dir/")
        .frame(eframe::egui::Frame::NONE)
        .desired_width(rect.width() - 60.0);
    ui.put(Rect::from_min_max(rect.min + vec2(28.0, 5.0), rect.max - vec2(28.0, 5.0)), field).on_hover_text(
        "Searches commit messages and authors (or a SHA). Add author:… or path:… to narrow it down.",
    );
    if !h.query.is_empty() {
        let clear = Rect::from_center_size(rect.right_center() - vec2(15.0, 0.0), vec2(22.0, 22.0));
        let mut child = ui.new_child(eframe::egui::UiBuilder::new().max_rect(clear));
        if icons::button(&mut child, Icon::Close, "Clear").clicked() {
            h.query.clear();
        }
    }
}

/// Git Plus's `OptionChip`: a capsule toggle, tinted while on.
fn chip(ui: &mut Ui, title: &str, on: &mut bool) -> eframe::egui::Response {
    let accent = colors::accent(ui);
    let ink = if *on { accent } else { ui.visuals().text_color() };
    let text = ui.painter().layout_no_wrap(title.to_string(), eframe::egui::FontId::proportional(12.0), ink);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 20.0, 24.0), Sense::click());
    let fill = if *on {
        accent.gamma_multiply(0.16)
    } else if response.hovered() {
        colors::bar_hover(ui)
    } else {
        colors::header_background(ui)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(1.0, colors::separator(ui)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.center() - text.size() / 2.0, text, ink);
    if response.clicked() {
        *on = !*on;
    }
    response
}
