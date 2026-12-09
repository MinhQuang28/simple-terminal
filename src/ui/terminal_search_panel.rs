//! Search all terminals: one query over every running pane's output, matches grouped by pane
//! with the matched text lit. ↑↓ pick a match, Enter (or a click) shows it in its pane.

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Context, CornerRadius, FontId, Id, Key, Label, Modal, Modifiers, RichText, ScrollArea, Sense, TextFormat,
    Ui, vec2,
};
use regex::Regex;
use uuid::Uuid;

use super::design::{self, TEXT_CAPTION, TEXT_SECONDARY, empty_state, selection_fill};
use super::widgets::{accent, muted};
use crate::find_box::{self, FindOptions};
use crate::terminal_search::{self, PaneHits, PaneText};

const WIDTH: f32 = 680.0;
const LIST_HEIGHT: f32 = 420.0;
/// Characters kept before a match on a long line.
const LEAD: usize = 40;

pub struct TerminalSearch {
    pub query: String,
    pub options: FindOptions,
    snapshot: Vec<PaneText>,
    /// Panes that hadn't started, so have no output to search.
    not_started: usize,
    results: Vec<PaneHits>,
    searched: Option<(String, FindOptions)>,
    error: Option<String>,
    selected: usize,
}

impl TerminalSearch {
    pub fn new(snapshot: Vec<PaneText>, not_started: usize) -> Self {
        Self {
            query: String::new(),
            options: FindOptions::default(),
            snapshot,
            not_started,
            results: Vec::new(),
            searched: None,
            error: None,
            selected: 0,
        }
    }

    fn refresh(&mut self) {
        let key = (self.query.clone(), self.options);
        if self.searched.as_ref() == Some(&key) {
            return;
        }
        self.searched = Some(key);
        self.selected = 0;
        self.results.clear();
        self.error = None;
        if self.query.is_empty() {
            return;
        }
        match Regex::new(&find_box::pattern(&self.query, self.options)) {
            Ok(regex) => self.results = terminal_search::search(&self.snapshot, &regex),
            Err(err) => self.error = Some(err.to_string().lines().last().unwrap_or_default().to_string()),
        }
    }

    fn count(&self) -> usize {
        self.results.iter().map(|p| p.hits.len()).sum()
    }

    /// The pane and line of the `index`th match in list order.
    fn nth(&self, index: usize) -> Option<(Uuid, i32)> {
        let mut flat = self.results.iter().flat_map(|p| p.hits.iter().map(move |h| (p.pane, h.line)));
        flat.nth(index)
    }
}

#[derive(Default)]
pub struct SearchOutcome {
    pub close: bool,
    /// The match to show: its pane and line.
    pub open: Option<(Uuid, i32)>,
}

pub fn show(ctx: &Context, search: &mut TerminalSearch) -> SearchOutcome {
    let mut outcome = SearchOutcome::default();
    let frame = design::surface_frame(&ctx.global_style().visuals, design::DIALOG_PADDING);
    let modal = Modal::new(Id::unique("terminal-search")).frame(frame).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = design::space::S;
        design::header(ui, "Search all terminals", None, |_| {});
        let count = search.count();
        let status = match (&search.error, count) {
            (Some(_), _) => "Invalid pattern".to_string(),
            _ if search.query.is_empty() => String::new(),
            (None, 0) => "No results".into(),
            (None, 1) => "1 result".into(),
            (None, n) => format!("{n} results"),
        };
        // ↑↓ move through the list; the box's own Enter opens the pick.
        let (up, down) = ui.input_mut(|i| {
            (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown))
        });
        let found =
            ui.horizontal(|ui| find_box::show(ui, &mut search.query, &mut search.options, &status)).inner;
        if ui.memory(|m| m.focused().is_none()) {
            found.edit.request_focus();
        }
        search.refresh();
        if down && search.selected + 1 < count {
            search.selected += 1;
        }
        if up {
            search.selected = search.selected.saturating_sub(1);
        }
        outcome.close = found.close;
        if found.step != 0 {
            outcome.open = search.nth(search.selected);
        }
        if let Some(clicked) = results(ui, search, up || down) {
            outcome.open = search.nth(clicked);
        }
        if search.not_started > 0 {
            let text = format!("{} panes not started yet are left out", search.not_started);
            ui.label(RichText::new(text).size(TEXT_CAPTION).color(muted(ui)));
        }
    });
    outcome.close |= modal.should_close();
    outcome
}

/// The matches under their pane's name; returns the index of a clicked one.
fn results(ui: &mut Ui, search: &TerminalSearch, moved: bool) -> Option<usize> {
    if search.query.is_empty() {
        empty_state(ui, "Type to search the output of every open terminal and agent");
        return None;
    }
    if let Some(error) = &search.error {
        ui.label(RichText::new(error).size(TEXT_SECONDARY).color(design::danger(ui)));
        return None;
    }
    if search.results.is_empty() {
        return None;
    }
    let mut clicked = None;
    ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        let mut index = 0;
        for pane in &search.results {
            let more = if pane.more { "+" } else { "" };
            design::section_label(ui, &format!("{} · {}{more}", pane.place, pane.hits.len()));
            for hit in &pane.hits {
                let selected = index == search.selected;
                let row = hit_row(ui, &hit.text, &hit.ranges, selected);
                if selected && moved {
                    row.scroll_to_me(None);
                }
                if row.clicked() {
                    clicked = Some(index);
                }
                index += 1;
            }
        }
    });
    clicked
}

/// One matching line, cut to show its first match, with the matches lit in the accent.
fn hit_row(
    ui: &mut Ui,
    text: &str,
    ranges: &[std::ops::Range<usize>],
    selected: bool,
) -> eframe::egui::Response {
    let start = ranges.first().map_or(0, |r| r.start);
    let mut cut = text[..start].char_indices().rev().nth(LEAD).map_or(0, |(i, _)| i);
    while !text.is_char_boundary(cut) {
        cut += 1;
    }
    let font = FontId::monospace(12.5);
    let plain = TextFormat::simple(font.clone(), ui.visuals().text_color());
    let lit = TextFormat {
        color: ui.visuals().strong_text_color(),
        background: accent(ui).gamma_multiply(0.35),
        ..plain.clone()
    };
    let mut job = LayoutJob::default();
    if cut > 0 {
        job.append("…", 0.0, plain.clone());
    }
    let mut at = cut;
    for range in ranges.iter().filter(|r| r.start >= cut) {
        job.append(&text[at..range.start], 0.0, plain.clone());
        job.append(&text[range.clone()], 0.0, lit.clone());
        at = range.end;
    }
    job.append(&text[at..], 0.0, plain);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click());
    if selected || response.hovered() {
        let fill = if selected { selection_fill(ui) } else { ui.visuals().widgets.hovered.weak_bg_fill };
        ui.painter().rect_filled(rect, CornerRadius::same(design::RADIUS_ROW), fill);
    }
    let mut inner = ui.new_child(eframe::egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 3.0))));
    inner.add(Label::new(job).truncate().selectable(false));
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}
