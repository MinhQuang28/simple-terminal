//! Git Plus's diff: a header with the path, status letter, change navigation (⌥⌘↑ / ⌥⌘↓) and
//! options; rows with one line-number column, a +/− column and the text in GitHub's colours.
//! Hunk headers carry Stage / Discard / Unstage; clicking line numbers picks lines (⇧ for a
//! range) for the floating bar at the bottom.

use eframe::egui::{
    Align2, Color32, FontId, Id, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2,
};

use super::colors::{self, GitColors, git_colors, spacing};
use super::diff_lines::{self, Kind, Row};
use super::icons::{self, Icon};
use super::line_staging::{self, HunkAction, patch_op, pick_line};
use crate::git_plus::patch;
use crate::git_plus::working_tree::{Area, ChangedFile};
use crate::git_view_store::RepoGit;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::{TEXT_BODY, TEXT_TITLE};

const FONT: f32 = 12.5;
const ROW: f32 = 19.0;

pub fn show(ui: &mut Ui, repo: &Repo, state: &mut RepoGit, actions: &mut Vec<Action>) {
    let Some(file) = state.focused() else {
        let clean = state.tree.as_ref().is_some_and(|t| t.is_empty());
        let (title, line) = if clean {
            ("No Local Changes", "Your working directory is clean.")
        } else {
            ("No File Selected", "Select a changed file to see its diff.")
        };
        empty(ui, clean, title, line);
        return;
    };
    let Some(raw) = state.diff.text.clone() else {
        empty(ui, false, "Loading…", "");
        return;
    };
    let conflicted = file.area == Area::Conflicted;
    let rows = if conflicted { diff_lines::conflict_rows(&raw) } else { diff_lines::parse(&raw) };
    // Staging needs the exact diff; conflicted files have no hunks to stage.
    let stageable = !conflicted && !state.diff.ignore_whitespace;
    let mut ignore = state.diff.ignore_whitespace;
    let panel = ui.available_rect_before_wrap();
    let (clicked, hunk_op) = body(ui, repo.id, &file, &rows, &mut ignore, stageable, &state.lines);
    if ignore != state.diff.ignore_whitespace {
        state.diff.ignore_whitespace = ignore;
        state.diff.text = None;
        state.lines.clear();
    }
    if let Some((id, extend)) = clicked {
        pick_line(state, &rows, id, extend);
    }
    if let Some((hunk, action)) = hunk_op
        && let Some(op) = patch_op(&file, &raw, &patch::hunk_lines(&raw, hunk), action)
    {
        actions.push(Action::Git { repo: repo.id, op });
    }
    if stageable && !state.lines.is_empty() {
        line_staging::floating_bar(ui, panel, repo, state, &file, &raw, actions);
    }
}

fn empty(ui: &mut Ui, clean: bool, title: &str, line: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 60.0).max(0.0));
        if clean {
            icons::show(ui, Icon::Clean, 40.0, colors::secondary(ui));
            ui.add_space(spacing::M);
        }
        ui.label(RichText::new(title).size(TEXT_TITLE).strong().color(colors::secondary(ui)));
        ui.label(RichText::new(line).size(TEXT_BODY).color(colors::secondary(ui)));
    });
}

/// A line-number click (line id, with ⇧) and a hunk button press (hunk header id, action).
pub(super) type BodyEvents = (Option<(usize, bool)>, Option<(usize, HunkAction)>);

/// The header and rows of a diff; returns a line-number click (with ⇧) and a hunk button press.
/// `ignore` is the Ignore Whitespace option, which the header's menu toggles.
pub(super) fn body(
    ui: &mut Ui,
    salt: uuid::Uuid,
    file: &ChangedFile,
    rows: &[Row],
    ignore: &mut bool,
    stageable: bool,
    lines: &std::collections::HashSet<usize>,
) -> BodyEvents {
    let starts = diff_lines::change_starts(rows);
    let jump = super::diff_header::show(ui, salt, file, ignore, &starts);
    let mut clicked = None;
    let mut hunk_op = None;
    if rows.is_empty() {
        let why = if *ignore {
            "Turn off “Ignore Whitespace” to see the changes."
        } else {
            "Binary file or mode change only."
        };
        empty(ui, false, "No Changes to Show", why);
        return (None, None);
    }
    let mut scroll = ScrollArea::both().id_salt(("git-diff", salt, &file.path)).auto_shrink(false);
    if let Some(index) = jump {
        scroll = scroll.vertical_scroll_offset((index as f32 * ROW - ROW * 3.0).max(0.0));
    }
    let colors = git_colors(ui);
    let digits = rows.iter().filter_map(|r| r.new.or(r.old)).max().unwrap_or(1).to_string().len().max(3);
    let gutter = digits as f32 * 7.6 + 8.0;
    scroll.show_rows(ui, ROW, rows.len(), |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for row in &rows[range] {
            match draw_row(ui, row, colors, gutter, lines.contains(&row.id), stageable, file) {
                RowEvent::Line(extend) => clicked = Some((row.id, extend)),
                RowEvent::Hunk(action) => hunk_op = Some((row.id, action)),
                RowEvent::None => {}
            }
        }
    });
    (clicked, hunk_op)
}

enum RowEvent {
    None,
    /// A line number was clicked; `true` with ⇧.
    Line(bool),
    Hunk(HunkAction),
}

fn draw_row(
    ui: &mut Ui,
    row: &Row,
    colors: &GitColors,
    gutter: f32,
    selected: bool,
    stageable: bool,
    file: &ChangedFile,
) -> RowEvent {
    let width = ui.available_width().max(600.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let painter = ui.painter();
    let mono = FontId::monospace(FONT);
    let secondary = super::colors::secondary(ui);
    if row.kind == Kind::Hunk {
        painter.rect_filled(rect, 0.0, colors.hunk_line);
        let text_x = rect.left() + gutter + 8.0 + 20.0;
        painter.text(pos2(text_x, rect.center().y), Align2::LEFT_CENTER, &row.text, mono, secondary);
        return if stageable { hunk_buttons(ui, rect, file) } else { RowEvent::None };
    }
    let (fill, gutter_fill) = match row.kind {
        Kind::Added => (colors.added_line, colors.added_gutter),
        Kind::Removed => (colors.removed_line, colors.removed_gutter),
        _ => (super::colors::context_line(ui), super::colors::gutter(ui)),
    };
    painter.rect_filled(rect, 0.0, fill);
    let number_rect = Rect::from_min_size(rect.min, vec2(gutter + 8.0, ROW));
    painter.rect_filled(number_rect, 0.0, gutter_fill);
    if let Some(n) = row.new.or(row.old) {
        painter.text(
            pos2(number_rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            mono.clone(),
            secondary,
        );
    }
    let marker = match row.kind {
        Kind::Added => "+",
        Kind::Removed => "−",
        _ => "",
    };
    let marker_x = number_rect.right() + 10.0;
    painter.text(
        pos2(marker_x, rect.center().y),
        Align2::CENTER_CENTER,
        marker,
        mono.clone(),
        ui.visuals().text_color(),
    );
    let color = if row.kind == Kind::Meta { secondary } else { ui.visuals().text_color() };
    let text = row.text.replace('\t', "    ");
    painter.text(pos2(number_rect.right() + 20.0, rect.center().y), Align2::LEFT_CENTER, text, mono, color);
    if selected {
        let accent = super::colors::accent(ui);
        painter.rect_filled(rect, 0.0, accent.gamma_multiply(0.16));
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, ROW)), 0.0, accent);
    }
    if stageable && matches!(row.kind, Kind::Added | Kind::Removed) {
        let hit = number_rect.with_max_x(number_rect.right() + 20.0);
        let response = ui.interact(hit, Id::unique(("git-diff-line", row.id)), Sense::click());
        let response = response.on_hover_text("Click to select line · ⇧-click to select a range");
        if response.clicked() {
            return RowEvent::Line(ui.input(|i| i.modifiers.shift));
        }
    }
    RowEvent::None
}

/// Small glass buttons at the hunk header's right: Stage Hunk and Discard, or Unstage Hunk.
fn hunk_buttons(ui: &mut Ui, rect: Rect, file: &ChangedFile) -> RowEvent {
    // Anchored to the visible right edge, not the row's, which runs on under horizontal scroll.
    let right = rect.right().min(ui.clip_rect().right());
    let area = Rect::from_min_max(pos2(right - 300.0, rect.top()), pos2(right, rect.bottom()))
        .shrink2(vec2(8.0, 1.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(area)
            .layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = spacing::XS;
    let deleted = git_colors(&child).deleted;
    let mut event = RowEvent::None;
    let mut button = |ui: &mut Ui, icon: Icon, label: &str, tint: Option<Color32>, action: HunkAction| {
        if super::hunk_button(ui, icon, label, tint).clicked() {
            event = RowEvent::Hunk(action);
        }
    };
    match file.area {
        Area::Staged => button(&mut child, Icon::Minus, "Unstage Hunk", None, HunkAction::Unstage),
        _ => {
            button(&mut child, Icon::Plus, "Stage Hunk", None, HunkAction::Stage);
            if file.status != '?' {
                button(&mut child, Icon::Close, "Discard", Some(deleted), HunkAction::Discard);
            }
        }
    }
    event
}
