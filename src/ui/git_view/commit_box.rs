//! Git Plus's commit box: the summary field with the Conventional Commit prefix menu inside it,
//! a description that grows while used, Amend and Co-author, the summary's length past 50, and
//! "Stage All & Commit" (⌘↩) with Commit & Push (⌘⇧↩) under its chevron.

use eframe::egui::{
    Align2, CornerRadius, FontId, Id, Key, Modifiers, Popup, Rect, Response, RichText, Sense, Ui, vec2,
};

use super::colors::{self, git_colors, spacing};
use super::commit_fields;
use super::icons::{self, Icon};
use crate::git_plus::commit::{self, Draft};
use crate::git_plus::ops::GitOp;
use crate::git_plus::working_tree::WorkingTree;
use crate::git_status::GitStatus;
use crate::git_sync::Sync;
use crate::git_view_store::RepoGit;
use crate::model::Repo;
use crate::ui::Action;
use crate::ui::design::{TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY};

/// The message a new draft starts with: Settings → Git's default summary and description.
pub struct Defaults<'a> {
    pub summary: &'a str,
    pub description: &'a str,
}

pub fn show(
    ui: &mut Ui,
    repo: &Repo,
    state: &mut RepoGit,
    status: &GitStatus,
    defaults: &Defaults,
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.y = spacing::S;
    // Once per message: after a commit the box starts from the defaults again.
    if !state.seeded {
        state.seeded = true;
        if state.draft == Draft::default() {
            (state.draft.summary, state.draft.description) =
                (defaults.summary.into(), defaults.description.into());
        }
    }
    let tree = state.tree.clone().unwrap_or_default();
    // Taken before the fields see them, so ⌘↩ commits instead of adding a line.
    let push_key = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Enter));
    let commit_key = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    commit_fields::summary(ui, repo, &mut state.draft, defaults);
    commit_fields::description(ui, repo, &mut state.draft);
    ui.horizontal(|ui| {
        let draft = &mut state.draft;
        let was = draft.amend;
        ui.checkbox(&mut draft.amend, RichText::new("Amend").size(TEXT_SECONDARY))
            .on_hover_text("Amend the last commit");
        // Amend loads the last message unless the user typed something beyond the defaults.
        let untouched = (draft.summary.is_empty() || draft.summary == defaults.summary)
            && (draft.description.is_empty() || draft.description == defaults.description);
        if draft.amend
            && !was
            && untouched
            && let Some((summary, description)) = commit::last_message(&repo.path)
        {
            (draft.summary, draft.description) = (summary, description);
        }
        commit_fields::co_author_menu(ui, draft, &state.authors);
        let count = draft.summary.chars().count();
        if count > 50 {
            crate::ui::widgets::right_aligned(ui, |ui| {
                let tint = if count > 72 { git_colors(ui).deleted } else { git_colors(ui).modified };
                ui.label(RichText::new(format!("{count}/72")).size(TEXT_CAPTION).color(tint))
                    .on_hover_text("Keep the summary under 50 characters (72 at most)");
            });
        }
    });
    let pushed = state.draft.amend && status.upstream && status.ahead == 0;
    if pushed {
        let text = "⚠ The last commit is already pushed — amending requires a force push.";
        ui.label(RichText::new(text).size(TEXT_CAPTION).color(git_colors(ui).modified));
    }
    let reason = disabled_reason(state, &tree);
    let title = state.busy.clone().unwrap_or_else(|| button_title(&state.draft, &tree));
    let push = push_for(status, pushed);
    let (commit, more) = commit_buttons(ui, repo, &title, reason.is_none());
    let tip = reason.clone().unwrap_or_else(|| format!("Commit to {} (⌘↩)", status.branch));
    let commit = commit.on_hover_text(tip).clicked() || commit_key;
    let mut push_clicked = push_key && push.is_some();
    Popup::menu(&more).show(|ui| {
        let label = match (&push, pushed) {
            (Some(Sync::Publish(_)), _) => "Commit & Publish",
            (_, true) => "Commit & Force Push",
            _ => "Commit & Push",
        };
        let enabled = push.is_some() && reason.is_none();
        push_clicked |=
            ui.add_enabled(enabled, eframe::egui::Button::new(format!("{label}    ⌘⇧↩"))).clicked();
    });
    if reason.is_none() && (commit || push_clicked) {
        let draft = state.draft.clone();
        let push = if push_clicked { push } else { None };
        actions.push(Action::Git { repo: repo.id, op: GitOp::Commit { draft, push } });
    }
}

/// Git Plus's large prominent button with its chevron beside it; dimmed while it can't commit.
fn commit_buttons(ui: &mut Ui, repo: &Repo, title: &str, enabled: bool) -> (Response, Response) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover()).0;
    let main = rect.with_max_x(rect.right() - 32.0 - spacing::XS);
    let more = rect.with_min_x(main.right() + spacing::XS);
    let main_response = ui.interact(main, Id::unique(("git-commit", repo.id)), Sense::click());
    let more_response = ui.interact(more, Id::unique(("git-commit-more", repo.id)), Sense::click());
    // Dimmed accent while it can't commit, as every disabled primary action is.
    let accent = colors::accent(ui);
    let paint = |rect: Rect, hovered: bool| {
        let fill = if enabled { accent } else { accent.gamma_multiply(0.35) };
        let fill =
            if enabled && hovered { fill.lerp_to_gamma(eframe::egui::Color32::WHITE, 0.10) } else { fill };
        ui.painter().rect_filled(rect, CornerRadius::same(16), fill);
    };
    paint(main, main_response.hovered());
    paint(more, more_response.hovered());
    let ink = crate::ui::design::on_color(accent);
    let ink = if enabled { ink } else { ink.gamma_multiply(0.55) };
    let (main_response, more_response) = if enabled {
        let pointer = eframe::egui::CursorIcon::PointingHand;
        (main_response.on_hover_cursor(pointer), more_response.on_hover_cursor(pointer))
    } else {
        (main_response, more_response)
    };
    ui.painter().text(main.center(), Align2::CENTER_CENTER, title, FontId::proportional(TEXT_BODY), ink);
    icons::paint(ui, Rect::from_center_size(more.center(), vec2(14.0, 14.0)), Icon::ChevronDown, ink);
    (main_response, more_response)
}

/// Why the button is greyed out, for its tooltip; `None` when it can commit.
fn disabled_reason(state: &RepoGit, tree: &WorkingTree) -> Option<String> {
    let reason = if state.busy.is_some() {
        "Committing… (running hooks)"
    } else if !tree.conflicted.is_empty() {
        "Resolve conflicts before committing"
    } else if !state.draft.amend && tree.staged.is_empty() && tree.unstaged.is_empty() {
        "No changes to commit"
    } else if state.draft.summary.trim().is_empty() {
        "Enter a summary to commit"
    } else {
        return None;
    };
    Some(reason.into())
}

/// Short enough not to truncate; the branch is in the tooltip.
fn button_title(draft: &Draft, tree: &WorkingTree) -> String {
    match (draft.amend, tree.staged.len()) {
        (true, _) => "Amend Last Commit".into(),
        (false, 0) => "Stage All & Commit".into(),
        (false, 1) => "Commit 1 File".into(),
        (false, n) => format!("Commit {n} Files"),
    }
}

/// How Commit & Push sends the commit: publish a new branch, force push an amended pushed
/// commit, or push. `None` with nowhere to push to.
fn push_for(status: &GitStatus, amended_pushed: bool) -> Option<Sync> {
    match (status.upstream, amended_pushed) {
        (false, _) => status.publish_to.clone().map(Sync::Publish),
        (true, true) => Some(Sync::ForcePush),
        (true, false) => Some(Sync::Push),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn replaces_a_conventional_prefix() {
        assert_eq!(super::super::commit_fields::with_prefix("fix(ui)!: tidy", "feat"), "feat: tidy");
        assert_eq!(super::super::commit_fields::with_prefix("note: keep", "docs"), "docs: note: keep");
        assert_eq!(super::super::commit_fields::with_prefix("", "chore"), "chore: ");
    }
}
