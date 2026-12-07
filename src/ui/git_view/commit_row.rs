//! Git Plus's `CommitListRow`: the graph lanes, then the subject with branch and tag badges over
//! an initials avatar, the author and how long ago; HEAD marked.

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2,
};

use super::colors::{self, git_colors};
use super::file_row::truncated;
use crate::git_plus::graph::GraphRow;
use crate::git_plus::history::Commit;

pub const HEIGHT: f32 = 44.0;
const LANE: f32 = 12.0;

/// GitHub-like lane colours, as Git Plus picks them by lane index.
const LANES: [u32; 6] = [0x58a6ff, 0xbc8cff, 0x3fb950, 0xf0883e, 0xf778ba, 0x39c5cf];

fn lane_color(index: usize) -> Color32 {
    let v = LANES[index % LANES.len()];
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn show(
    ui: &mut Ui,
    commit: &Commit,
    graph: Option<(&GraphRow, usize)>,
    selected: bool,
    head: bool,
    refs: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(6), crate::ui::design::selection_fill(ui));
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(6), colors::row_hover(ui));
    }
    let mut left = rect.left() + 10.0;
    if let Some((row, lanes)) = graph {
        let cell =
            Rect::from_min_size(pos2(rect.left() + 6.0, rect.top()), vec2(lanes as f32 * LANE + 4.0, HEIGHT));
        draw_graph(ui, cell, row);
        left = cell.right() + 4.0;
    }
    let right = rect.right() - 8.0;
    let secondary = colors::secondary(ui);
    // Badges at the subject's right: tags, and branches when listing every branch.
    let mut badge_x = right;
    let badges = commit
        .refs
        .iter()
        .filter(|r| r.starts_with("tag: ") || (refs && !r.ends_with("/HEAD") && *r != "HEAD"));
    for name in badges.take(3).collect::<Vec<_>>().into_iter().rev() {
        let tag = name.starts_with("tag: ");
        let tint = if tag { git_colors(ui).modified } else { colors::accent(ui) };
        let text = truncated(ui, name.trim_start_matches("tag: "), 11.0, tint, 120.0);
        let badge = Rect::from_min_size(
            pos2(badge_x - text.size().x - 12.0, rect.top() + 6.0),
            vec2(text.size().x + 12.0, 16.0),
        );
        painter.rect_filled(badge, CornerRadius::same(8), tint.gamma_multiply(0.17));
        painter.galley(badge.left_center() + vec2(6.0, -text.size().y / 2.0), text, tint);
        badge_x = badge.left() - 4.0;
    }
    let subject = truncated(
        ui,
        &commit.subject,
        13.0,
        ui.visuals().strong_text_color(),
        (badge_x - left - 4.0).max(10.0),
    );
    painter.galley(pos2(left, rect.top() + 6.0), subject, Color32::PLACEHOLDER);
    let line = rect.top() + 6.0 + 22.0;
    avatar(ui, pos2(left + 7.0, line), &commit.author, &commit.email);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let meta = format!("{} • {}", commit.author, crate::ui::widgets::ago(commit.time.max(0) as u64, now));
    let mut x = left + 18.0;
    if head {
        let accent = colors::accent(ui);
        let pill = Rect::from_min_size(pos2(x, line - 7.0), vec2(34.0, 14.0));
        painter.rect_stroke(
            pill,
            CornerRadius::same(7),
            Stroke::new(1.0, accent.gamma_multiply(0.6)),
            eframe::egui::StrokeKind::Inside,
        );
        painter.text(pill.center(), Align2::CENTER_CENTER, "HEAD", FontId::proportional(9.5), accent);
        x = pill.right() + 5.0;
    }
    let meta = truncated(ui, &meta, 11.5, secondary, (right - x).max(10.0));
    painter.galley(pos2(x, line - meta.size().y / 2.0), meta, secondary);
    let date = chrono_like(commit.time);
    response.on_hover_text(format!(
        "{} — {}\n{} <{}>\n{date}",
        commit.short, commit.subject, commit.author, commit.email
    ))
}

/// "2026-12-07 14:05" in UTC, without a date library.
fn chrono_like(time: i64) -> String {
    let days = time.div_euclid(86_400);
    let secs = time.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02} UTC", secs / 3600, secs % 3600 / 60)
}

/// A circle with the author's initials, its hue fixed by the email; nothing leaves the machine.
fn avatar(ui: &Ui, center: Pos2, name: &str, email: &str) {
    let hash =
        email.to_lowercase().bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(u32::from(b)));
    let color = eframe::egui::ecolor::Hsva::new((hash % 360) as f32 / 360.0, 0.55, 0.42, 1.0);
    ui.painter().circle_filled(center, 7.0, Color32::from(color));
    let initials: String = name
        .split([' ', '.', '\\'])
        .filter_map(|p| p.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    let initials = if initials.is_empty() { "?".into() } else { initials };
    ui.painter().text(center, Align2::CENTER_CENTER, initials, FontId::proportional(6.5), Color32::WHITE);
}

fn draw_graph(ui: &Ui, cell: Rect, row: &GraphRow) {
    let x = |lane: usize| cell.left() + 2.0 + lane as f32 * LANE + LANE / 2.0;
    let (top, mid, bottom) = (cell.top(), cell.center().y, cell.bottom());
    let painter = ui.painter();
    let line = |from: Pos2, to: Pos2, lane: usize| {
        if (from.x - to.x).abs() < 0.5 {
            painter.line_segment([from, to], Stroke::new(1.6, lane_color(lane)));
        } else {
            let bend = Shape::CubicBezier(eframe::egui::epaint::CubicBezierShape::from_points_stroke(
                [from, pos2(from.x, (from.y + to.y) / 2.0), pos2(to.x, (from.y + to.y) / 2.0), to],
                false,
                Color32::TRANSPARENT,
                Stroke::new(1.6, lane_color(lane)),
            ));
            painter.add(bend);
        }
    };
    for s in &row.top {
        line(pos2(x(s.from), top), pos2(x(s.to), mid), s.from);
    }
    for s in &row.bottom {
        // A branch leaving the node takes its new lane's colour; a joining lane keeps its own.
        let lane = if s.from == row.node { s.to } else { s.from };
        line(pos2(x(s.from), mid), pos2(x(s.to), bottom), lane);
    }
    let node = pos2(x(row.node), mid);
    let color = lane_color(row.node);
    if row.merge {
        painter.circle(node, 4.0, colors::panel_background(ui), Stroke::new(2.0, color));
    } else {
        painter.circle_filled(node, 4.0, color);
    }
}
