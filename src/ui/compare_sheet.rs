//! The two results of a comparison side by side: each agent's state and totals, the files either
//! changed, and both diffs of the selected one. The better side is kept from here.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{Align, Context, Id, Label, Layout, Modal, RichText, ScrollArea, Ui, vec2};
use uuid::Uuid;

use super::agent_status;
use super::design::{self, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, empty_state, space};
use super::dialog_kit::{Tone, button};
use super::diff_view;
use super::widgets::{glyph_button, muted, right_aligned, row_sized};
use crate::agent_events::AgentStatus;
use crate::comparison::Side;
use crate::diff::DiffCache;
use crate::git_status::GitStatus;
use crate::model::Settings;
use crate::turn_changes::{FileChange, totals_text};

const MAX_SIZE: eframe::egui::Vec2 = vec2(1400.0, 900.0);
/// Kept clear around the sheet.
const MARGIN: f32 = 96.0;
const FILE_ROW: f32 = 26.0;
const FILES_SHOWN: f32 = 5.5;
const COUNTS_WIDTH: f32 = 110.0;

/// What one side changed, counted again whenever its checkout moves on.
#[derive(Default)]
pub struct Changes {
    /// Git status generation the files were counted, or are being counted, for.
    asked: Option<u64>,
    files: Option<Vec<FileChange>>,
}

impl Changes {
    /// Whether the files must be counted for `generation`; says so once.
    pub fn wants(&mut self, generation: u64) -> bool {
        self.asked.replace(generation) != Some(generation)
    }

    pub fn loaded(&mut self, generation: u64, files: Vec<FileChange>) {
        // A slower count for an older state mustn't replace a newer one.
        if self.asked == Some(generation) {
            self.files = Some(files);
        }
    }
}

pub struct CompareSheet {
    pub id: Uuid,
    pub sides: [Changes; 2],
    selected: Option<String>,
    diffs: DiffCache,
    /// The side about to be kept, while its deletion of the other is being confirmed.
    keeping: Option<usize>,
}

impl CompareSheet {
    pub fn new(id: Uuid, ctx: Context) -> Self {
        Self { id, sides: Default::default(), selected: None, diffs: DiffCache::new(ctx), keeping: None }
    }
}

pub struct SideView<'a> {
    pub side: &'a Side,
    pub path: PathBuf,
    pub branch: String,
    pub git: Option<Arc<GitStatus>>,
    pub agent: Option<AgentStatus>,
}

pub struct Outcome {
    pub open: bool,
    /// Pane to show.
    pub go_to: Option<Uuid>,
    /// Side to keep, deleting the other.
    pub keep: Option<usize>,
}

pub fn show(
    ctx: &Context,
    sheet: &mut CompareSheet,
    prompt: &str,
    views: &[SideView<'_>; 2],
    settings: &Settings,
) -> Outcome {
    let mut outcome = Outcome { open: true, go_to: None, keep: None };
    let frame = design::surface_frame(&ctx.global_style().visuals, design::DIALOG_PADDING);
    let size = (ctx.content_rect().size() - vec2(MARGIN, MARGIN)).min(MAX_SIZE);
    let modal = Modal::new(Id::unique("comparison")).frame(frame).show(ctx, |ui| {
        ui.set_width(size.x);
        ui.set_height(size.y);
        ui.spacing_mut().item_spacing.y = space::S;
        design::header(ui, "Comparison", Some(prompt), |ui| {
            if glyph_button(ui, "×").on_hover_text("Close").clicked() {
                outcome.open = false;
            }
        });
        if let Some(index) = sheet.keeping {
            confirm(ui, sheet, views, index, &mut outcome);
        } else {
            halves(ui, |columns| {
                for (index, ui) in columns.iter_mut().enumerate() {
                    side_header(ui, sheet, views, index, &mut outcome);
                }
            });
        }
        design::divider(ui);
        files(ui, sheet);
        design::divider(ui);
        diffs(ui, sheet, views, settings);
    });
    outcome.open &= !modal.should_close();
    outcome
}

/// A column for each side, set well apart.
fn halves(ui: &mut Ui, add_contents: impl FnOnce(&mut [Ui])) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0 * space::M;
        ui.columns(2, add_contents);
    });
}

/// Agent, state, branch and totals of a side, with what can be done with it.
fn side_header(
    ui: &mut Ui,
    sheet: &mut CompareSheet,
    views: &[SideView<'_>; 2],
    index: usize,
    outcome: &mut Outcome,
) {
    let view = &views[index];
    ui.spacing_mut().item_spacing.y = space::XS;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), super::buttons::BUTTON_HEIGHT),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            if button(ui, "Keep this one", Tone::Secondary).clicked() {
                sheet.keeping = Some(index);
            }
            if button(ui, "Go to", Tone::Secondary).on_hover_text("Show this agent").clicked() {
                outcome.go_to = Some(view.side.pane);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let name = format!("{} · {}", ["A", "B"][index], view.side.agent);
                ui.add(Label::new(RichText::new(name).size(TEXT_BODY).strong()).truncate().selectable(false));
                if let Some(status) = view.agent.filter(|s| *s != AgentStatus::Idle) {
                    agent_status::pill(ui, status);
                }
            });
        },
    );
    let totals = sheet.sides[index].files.as_ref().map_or("Counting changes…".into(), |f| totals_text(f));
    let line = RichText::new(format!("{} · {totals}", view.branch)).size(TEXT_CAPTION).color(muted(ui));
    ui.add(Label::new(line).truncate());
}

/// Spells out what keeping side `index` deletes; only a click on the red button does it.
fn confirm(
    ui: &mut Ui,
    sheet: &mut CompareSheet,
    views: &[SideView<'_>; 2],
    index: usize,
    outcome: &mut Outcome,
) {
    let (name, other) = (["A", "B"][index], &views[1 - index]);
    let changes = match &sheet.sides[1 - index].files {
        Some(files) if files.is_empty() => "It changed nothing".to_string(),
        Some(files) => format!("Its changes ({}) are lost", totals_text(files)),
        None => "Its changes are lost".to_string(),
    };
    let busy = if other.agent == Some(AgentStatus::Working) { " Its agent is still working." } else { "" };
    // Only the branch made for the comparison goes with its worktree.
    let branch = if other.branch == other.side.branch {
        format!("its branch {} and its tabs", other.branch)
    } else {
        format!("and its tabs; branch {} stays", other.branch)
    };
    let text = format!(
        "Keep {name} and delete {}: its worktree {}, {branch}. {changes}.{busy}",
        ["B", "A"][index],
        other.path.file_name().unwrap_or_default().to_string_lossy(),
    );
    ui.label(RichText::new(text).size(TEXT_BODY).color(design::danger(ui)));
    let row = vec2(ui.available_width(), super::buttons::BUTTON_HEIGHT);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        let delete = format!("Keep {name}, delete {}", ["B", "A"][index]);
        if button(ui, &delete, Tone::Destructive).clicked() {
            outcome.keep = Some(index);
        }
        if button(ui, "Cancel", Tone::Secondary).clicked() {
            sheet.keeping = None;
        }
    });
}

/// Every file either side changed, with each side's counts.
fn merged(sides: &[Changes; 2]) -> BTreeMap<&str, [Option<&FileChange>; 2]> {
    let mut files: BTreeMap<&str, [Option<&FileChange>; 2]> = BTreeMap::new();
    for (index, side) in sides.iter().enumerate() {
        for file in side.files.iter().flatten() {
            files.entry(&file.path).or_default()[index] = Some(file);
        }
    }
    files
}

fn files(ui: &mut Ui, sheet: &mut CompareSheet) {
    let files = merged(&sheet.sides);
    if files.is_empty() {
        let counting = sheet.sides.iter().any(|s| s.files.is_none());
        empty_state(ui, if counting { "Counting changes…" } else { "Neither agent has changed a file yet" });
        return;
    }
    let mut selected = sheet.selected.clone().filter(|s| files.contains_key(s.as_str()));
    if selected.is_none() {
        // One both changed says the most about how they differ.
        let both = files.iter().find(|(_, sides)| sides.iter().all(Option::is_some));
        selected = both.or(files.iter().next()).map(|(path, _)| path.to_string());
    }
    ScrollArea::vertical()
        .id_salt("comparison-files")
        .max_height(FILE_ROW * FILES_SHOWN)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (path, sides) in &files {
                let current = selected.as_deref() == Some(*path);
                let (response, ()) = row_sized(ui, current, space::S, FILE_ROW, |ui| {
                    right_aligned(ui, |ui| {
                        for (index, file) in sides.iter().enumerate().rev() {
                            counts(ui, ["A", "B"][index], *file);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let name = RichText::new(*path).size(TEXT_SECONDARY);
                            ui.add(Label::new(name).truncate().selectable(false));
                        });
                    });
                });
                if response.clicked() {
                    selected = Some(path.to_string());
                }
            }
        });
    sheet.selected = selected;
}

/// "A +12 −3", or a dash for a file the side left alone, in a column of its own.
fn counts(ui: &mut Ui, side: &str, file: Option<&FileChange>) {
    ui.allocate_ui_with_layout(vec2(COUNTS_WIDTH, FILE_ROW), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(COUNTS_WIDTH);
        ui.spacing_mut().item_spacing.x = space::XS;
        let text = |text: String| RichText::new(text).size(TEXT_CAPTION);
        ui.label(text(side.into()).color(muted(ui)));
        match file.map(|f| (f.added, f.removed)) {
            Some((Some(added), Some(removed))) => {
                ui.label(text(format!("+{added}")).color(design::success(ui)));
                ui.label(text(format!("−{removed}")).color(design::danger(ui)));
            }
            Some(_) => _ = ui.label(text("binary".into()).color(muted(ui))),
            None => _ = ui.label(text("–".into()).color(muted(ui))),
        }
    });
}

fn diffs(ui: &mut Ui, sheet: &mut CompareSheet, views: &[SideView<'_>; 2], settings: &Settings) {
    let Some(selected) = sheet.selected.clone() else { return };
    let CompareSheet { sides, diffs, .. } = sheet;
    halves(ui, |columns| {
        for (index, ui) in columns.iter_mut().enumerate() {
            let view = &views[index];
            let changed = sides[index].files.iter().flatten().any(|f| f.path == selected);
            if !changed {
                let text = if sides[index].files.is_none() { "Counting changes…" } else { "Not changed here" };
                empty_state(ui, text);
                continue;
            }
            let file = view.path.join(&selected);
            let text = diffs.get(&view.path, &file, &view.side.base, view.git.as_ref());
            let (laid, _) = diffs.view_slots(&file);
            ui.push_id(index, |ui| diff_view::read_only(ui, &file, text.as_ref(), laid, settings));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(path: &str) -> FileChange {
        FileChange { path: path.into(), added: Some(1), removed: Some(0) }
    }

    #[test]
    fn lists_files_of_both_sides_once() {
        let mut sides: [Changes; 2] = Default::default();
        assert!(sides[0].wants(1) && sides[1].wants(4));
        sides[0].loaded(1, vec![change("b"), change("a")]);
        sides[1].loaded(4, vec![change("b"), change("c")]);
        let both: Vec<_> = merged(&sides).into_iter().map(|(p, s)| (p, s.map(|f| f.is_some()))).collect();
        assert_eq!(both, [("a", [true, false]), ("b", [true, true]), ("c", [false, true])]);
    }

    #[test]
    fn counts_once_per_state_and_ignores_a_late_older_count() {
        let mut changes = Changes::default();
        assert!(changes.wants(1));
        assert!(!changes.wants(1));
        assert!(changes.wants(2));
        changes.loaded(1, vec![change("old")]);
        assert!(changes.files.is_none());
        changes.loaded(2, vec![change("new")]);
        assert_eq!(changes.files.as_ref().map(Vec::len), Some(1));
    }
}
