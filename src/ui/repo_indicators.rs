use eframe::egui::{Align2, FontId, Rect, RichText, Sense, Ui, Vec2, vec2};

use super::Action;
use super::agent_status;
use super::chevron;
use super::design::{self, TEXT_CAPTION, space};
use super::sidebar::{tab_busy, tab_status};
use super::spinner::{spinner, spinner_at};
use super::widgets::{GLYPH_BUTTON_SIZE, accent, ago, muted, tag};
use crate::git_status::GitStatus;
use crate::model::{LaunchPreset, PaneKind, Repo};
use crate::pr_status::{CheckState, PullRequest};
use crate::session_pool::SessionPool;

const BUSY_SIZE: f32 = 11.0;

/// What the sidebar rows of one repo show.
pub struct RepoRow<'a> {
    pub repo: &'a Repo,
    pub status: Option<&'a GitStatus>,
    pub pr: Option<&'a PullRequest>,
    pub pool: &'a SessionPool,
    pub now: u64,
    /// Offered in the repo's new-tab menu.
    pub presets: &'a [LaunchPreset],
    /// What a click starts in the repo when nothing runs in it.
    pub opens: PaneKind,
    /// Saved tab layouts, offered in the repo's new-tab menu.
    pub layouts: &'a [crate::layout_preset::LayoutPreset],
    /// The comparison the repo takes part in, for its menu.
    pub comparison: Option<uuid::Uuid>,
}

/// How long ago the repo was active, or a spinner while something runs in it, painted at the right
/// of `rect`.
pub fn recency(ui: &Ui, rect: Rect, row: &RepoRow) {
    if row.repo.tabs.iter().any(|t| tab_busy(t, row.pool)) {
        spinner_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(BUSY_SIZE)));
        return;
    }
    let at = rect.right_center() - vec2(space::XS, 0.0);
    let font = FontId::proportional(TEXT_CAPTION);
    ui.painter().text(at, Align2::RIGHT_CENTER, ago(row.repo.last_active(), row.now), font, muted(ui));
}

/// A repo's activity, right to left: recency, then its [`marks`]. Call inside a right-to-left layout.
pub fn indicators(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(GLYPH_BUTTON_SIZE), Sense::hover());
    recency(ui, rect, row);
    marks(ui, row, actions);
}

/// What there is to know about a repo besides its recency, right to left: pull request, sync state,
/// merged, attention. Call inside a right-to-left layout.
pub fn marks(ui: &mut Ui, row: &RepoRow, actions: &mut Vec<Action>) {
    let RepoRow { repo, status, pr, pool, .. } = *row;
    ui.spacing_mut().item_spacing.x = space::S;
    if let Some(pr) = pr {
        pr_badge(ui, pr, actions);
    }
    if let Some(status) = status {
        if status.ahead > 0 {
            ui.label(RichText::new("⬆").color(accent(ui)).size(TEXT_CAPTION))
                .on_hover_text(format!("{} commits to push", status.ahead));
        }
        if status.behind > 0 {
            ui.label(RichText::new("⬇").color(muted(ui)).size(TEXT_CAPTION))
                .on_hover_text(format!("{} commits to pull", status.behind));
        }
        if status.merged {
            tag(ui, "merged", muted(ui));
        }
    }
    let attention = repo.tabs.iter().filter_map(|t| tab_status(t, pool)).max();
    if let Some(attention) = attention.filter(|s| s.needs_attention()) {
        agent_status::pill(ui, attention);
    }
    ui.add_space(4.0);
}

/// Work-in-progress mark: Herdr's turning arc on every repo or tab with an agent at work.
pub fn busy_mark(ui: &mut Ui) {
    spinner(ui, BUSY_SIZE);
}

/// `›`/`⌄` that shows or hides the repo's worktree rows.
pub fn tabs_chevron(ui: &mut Ui, repo: &Repo, actions: &mut Vec<Action>) {
    let (rect, _) = ui.allocate_exact_size(vec2(chevron::SIZE, chevron::SIZE), Sense::hover());
    // The mark is small; the target around it is not.
    let target = Rect::from_center_size(rect.center(), Vec2::splat(GLYPH_BUTTON_SIZE));
    let response = ui.interact(target, ui.auto_id_with("tabs-chevron"), Sense::click());
    let color = if response.hovered() { ui.visuals().text_color() } else { muted(ui) };
    chevron::paint(ui, rect, !repo.tabs_collapsed, color);
    if response.clicked() {
        actions.push(Action::ToggleRepoTabs(repo.id));
    }
}

/// `#123` tinted by CI state; hovering lists the checks, clicking opens the pull request.
fn pr_badge(ui: &mut Ui, pr: &PullRequest, actions: &mut Vec<Action>) {
    let color = match pr.ci() {
        Some(CheckState::Failing) => design::danger(ui),
        Some(CheckState::Pending) => ui.visuals().warn_fg_color,
        Some(CheckState::Passing) => design::success(ui),
        None => muted(ui),
    };
    let mut hover = format!("#{} {}", pr.number, pr.title);
    if pr.draft {
        hover.push_str(" (draft)");
    }
    for check in &pr.checks {
        let mark = match check.state {
            CheckState::Passing => "✓",
            CheckState::Failing => "✗",
            CheckState::Pending => "…",
        };
        hover.push_str(&format!("\n{mark} {}", check.name));
    }
    if tag(ui, &format!("#{}", pr.number), color).on_hover_text(hover).clicked() {
        actions.push(Action::OpenUrl(pr.url.clone()));
    }
}
