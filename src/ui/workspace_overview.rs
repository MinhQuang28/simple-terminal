//! The overview's Repos view: each repo's health on one row — branch and uncommitted changes, its
//! pull request and CI, its agents and their issues, dev servers running, last activity. Repos
//! that need a look come first; a click shows the repo.

use eframe::egui::{Align2, CornerRadius, CursorIcon, FontId, Rect, Response, Sense, Ui, pos2, vec2};
use uuid::Uuid;

use super::Action;
use super::agents_overview_data::AgentRow;
use super::agents_overview_row::{cell, text};
use super::design::{self, TEXT_CAPTION, TEXT_MICRO, TEXT_SECONDARY, selection_fill};
use super::widgets::{ago, muted, tag};
use crate::agent_events::AgentStatus;
use crate::agent_health::Severity;
use crate::git_watcher::GitWatcher;
use crate::model::{AppState, now_secs};
use crate::pr_status::{CheckState, PrWatcher};
use crate::session_pool::SessionPool;

const HEIGHT: f32 = 50.0;
const PAD: f32 = 10.0;
const WIDTHS: [f32; 5] = [220.0, 150.0, 190.0, 0.0, 120.0];
const NAMES: [&str; 6] = ["REPO", "CHANGES", "PULL REQUEST", "AGENTS", "DEV", "ACTIVE"];

pub struct RepoRow {
    pub repo: Uuid,
    pub name: String,
    pub branch: Option<String>,
    pub changed: u32,
    pub ahead: u32,
    pub behind: u32,
    /// "#12 Open", its CI state, and its link.
    pub pr: Option<(String, Option<CheckState>, String)>,
    pub agents: usize,
    pub working: usize,
    pub waiting: usize,
    /// The worst issue among its agents, and how many there are.
    pub issues: Option<(Severity, usize)>,
    pub ports: Vec<u16>,
    pub last_active: u64,
}

impl RepoRow {
    fn rank(&self) -> (u8, std::cmp::Reverse<u64>) {
        let failing = self.pr.as_ref().is_some_and(|(_, ci, _)| *ci == Some(CheckState::Failing));
        let urgency = match self.issues {
            Some((Severity::Danger, _)) => 0,
            _ if self.waiting > 0 => 1,
            _ if failing || self.issues.is_some() => 2,
            _ if self.working > 0 => 3,
            _ => 4,
        };
        (urgency, std::cmp::Reverse(self.last_active))
    }
}

pub fn rows(
    state: &AppState,
    pool: &SessionPool,
    git: &GitWatcher,
    prs: &PrWatcher,
    agents: &[AgentRow],
) -> Vec<RepoRow> {
    let mut rows: Vec<RepoRow> = state
        .projects
        .iter()
        .flat_map(|p| &p.repos)
        .map(|repo| {
            let status = git.status(&repo.path);
            let mine: Vec<&AgentRow> = agents.iter().filter(|a| a.repo == repo.id).collect();
            let count = |f: &dyn Fn(&AgentRow) -> bool| mine.iter().filter(|a| f(a)).count();
            let issues = mine.iter().flat_map(|a| &a.issues).map(|i| i.severity);
            let worst = issues.clone().max().map(|s| (s, issues.count()));
            let pr = prs.pr(&repo.path).flatten().filter(|pr| pr.state == "OPEN").map(|pr| {
                let draft = if pr.draft { "Draft" } else { "Open" };
                (format!("#{} {draft}", pr.number), pr.ci(), pr.url.clone())
            });
            let mut ports: Vec<u16> = repo
                .tabs
                .iter()
                .flat_map(|t| &t.panes)
                .filter_map(|p| pool.get(p.id))
                .flat_map(|s| s.dev_urls().into_iter().map(|(_, port)| *port))
                .collect();
            ports.sort_unstable();
            ports.dedup();
            RepoRow {
                repo: repo.id,
                name: repo.name.clone(),
                branch: status.as_ref().map(|s| s.branch.clone()),
                changed: status.as_ref().map_or(0, |s| s.changed),
                ahead: status.as_ref().map_or(0, |s| s.ahead),
                behind: status.as_ref().map_or(0, |s| s.behind),
                pr,
                agents: mine.len(),
                working: count(&|a| a.status == Some(AgentStatus::Working)),
                waiting: count(&|a| a.status.is_some_and(|s| s.needs_attention() && s != AgentStatus::Done)),
                issues: worst,
                ports,
                last_active: repo.last_active(),
            }
        })
        .collect();
    rows.sort_by_key(RepoRow::rank);
    rows
}

/// The table; returns whether a click asks to close the sheet.
pub fn show(ui: &mut Ui, rows: &[RepoRow], actions: &mut Vec<Action>) -> bool {
    let mut close = false;
    header(ui);
    let now = now_secs();
    for row in rows {
        let (response, url) = ui.push_id(row.repo, |ui| repo_row(ui, row, now)).inner;
        if let Some(url) = url {
            actions.push(Action::OpenUrl(url));
        } else if response.clicked() {
            actions.push(Action::SelectRepo(row.repo));
            close = true;
        }
    }
    close
}

fn columns(rect: Rect) -> [Rect; 6] {
    let inner = rect.shrink2(vec2(PAD, 0.0));
    let fixed: f32 = WIDTHS.iter().sum::<f32>() + 60.0;
    let agents = (inner.width() - fixed).max(120.0);
    let mut x = inner.left();
    [WIDTHS[0], WIDTHS[1], WIDTHS[2], agents, WIDTHS[4], 60.0].map(|width| {
        let cell = Rect::from_min_max(pos2(x, inner.top()), pos2(x + width - 8.0, inner.bottom()));
        x += width;
        cell
    })
}

fn header(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    for (cell, name) in columns(rect).into_iter().zip(NAMES) {
        let font = FontId::proportional(TEXT_MICRO);
        ui.painter().text(cell.left_center(), Align2::LEFT_CENTER, name, font, muted(ui));
    }
}

/// One repo; also returns a dev server link that was clicked.
fn repo_row(ui: &mut Ui, row: &RepoRow, now: u64) -> (Response, Option<String>) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(design::RADIUS_ROW),
            selection_fill(ui).gamma_multiply(0.6),
        );
    }
    let mut url = None;
    let [repo, changes, pr, agents, dev, active] = columns(rect);
    cell(ui, repo, |ui| {
        text(ui, &row.name, TEXT_SECONDARY, ui.visuals().strong_text_color());
        text(ui, row.branch.as_deref().unwrap_or("not a git repo"), TEXT_CAPTION, muted(ui));
    });
    cell(ui, changes, |ui| {
        if row.branch.is_none() {
            return text(ui, "—", TEXT_SECONDARY, muted(ui));
        }
        let color = if row.changed > 0 { ui.visuals().warn_fg_color } else { muted(ui) };
        let changed = if row.changed == 0 { "Clean".to_string() } else { format!("{} changed", row.changed) };
        text(ui, &changed, TEXT_SECONDARY, color);
        if row.ahead > 0 || row.behind > 0 {
            text(ui, &format!("↑{} ↓{}", row.ahead, row.behind), TEXT_CAPTION, muted(ui));
        }
    });
    cell(ui, pr, |ui| match &row.pr {
        Some((label, ci, _)) => {
            text(ui, label, TEXT_SECONDARY, ui.visuals().text_color());
            let (word, color) = match ci {
                Some(CheckState::Failing) => ("Checks failing", design::danger(ui)),
                Some(CheckState::Pending) => ("Checks running", ui.visuals().warn_fg_color),
                Some(CheckState::Passing) => ("Checks passing", design::success(ui)),
                None => ("No checks", muted(ui)),
            };
            text(ui, word, TEXT_CAPTION, color);
        }
        None => text(ui, "—", TEXT_SECONDARY, muted(ui)),
    });
    cell(ui, agents, |ui| agents_cell(ui, row));
    cell(ui, dev, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
            for port in &row.ports {
                let link = format!("http://localhost:{port}");
                if tag(ui, &format!(":{port}"), design::success(ui)).on_hover_text(&link).clicked() {
                    url = Some(link);
                }
            }
            if row.ports.is_empty() {
                text(ui, "—", TEXT_SECONDARY, muted(ui));
            }
        });
    });
    cell(ui, active, |ui| text(ui, &ago(row.last_active, now), TEXT_CAPTION, muted(ui)));
    (response.on_hover_cursor(CursorIcon::PointingHand), url)
}

fn agents_cell(ui: &mut Ui, row: &RepoRow) {
    if row.agents == 0 {
        text(ui, "—", TEXT_SECONDARY, muted(ui));
        return;
    }
    let mut parts = vec![format!("{} {}", row.agents, if row.agents == 1 { "agent" } else { "agents" })];
    if row.working > 0 {
        parts.push(format!("{} working", row.working));
    }
    text(ui, &parts.join(" · "), TEXT_SECONDARY, ui.visuals().text_color());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if row.waiting > 0 {
            tag(ui, &format!("{} need you", row.waiting), super::spinner::blocked_color(ui));
        }
        if let Some((severity, count)) = row.issues {
            let color =
                if severity == Severity::Danger { design::danger(ui) } else { ui.visuals().warn_fg_color };
            tag(ui, &if count == 1 { "1 issue".to_string() } else { format!("{count} issues") }, color);
        }
    });
}
