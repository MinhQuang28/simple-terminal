//! Questions agents ended their turn with while the user was elsewhere: which ones the sidebar
//! brings up, and answering them from there.

use uuid::Uuid;

use crate::agent_question::replies;
use crate::app::RepodeckApp;
use crate::prompt_queue;
use crate::ui::question_card::{self, Waiting};
use crate::ui::sidebar::{tab_agent, tab_title};
use crate::ui::toast;

impl RepodeckApp {
    /// The questions waiting in panes that aren't on screen, the longest waiting first.
    pub(crate) fn waiting_questions(&self) -> Vec<Waiting> {
        if !self.state.settings.quick_replies {
            return Vec::new();
        }
        let visible = self.visible_panes();
        let mut waiting = Vec::new();
        for repo in self.state.projects.iter().flat_map(|p| &p.repos) {
            for (tab, pane) in repo.tabs.iter().flat_map(|t| t.panes.iter().map(move |p| (t, p))) {
                let session = self.pool.get(pane.id).filter(|_| !visible.contains(&pane.id));
                let Some((session, question)) = session.and_then(|s| Some((s, s.question()?))) else {
                    continue;
                };
                // A sub-agent's question is for the agent that started it.
                if self.reports_to(pane.id).is_some() {
                    continue;
                }
                if let Some(wait) = question.returns_in() {
                    self.ctx.request_repaint_after(wait);
                    continue;
                }
                // The branch to push is the one where the agent works, which needn't be this repo:
                // the shell may have moved to another before starting it.
                let started_in = session.cwd().or(pane.cwd.as_deref()).unwrap_or(&repo.path);
                let git = self.git.status_around(question.cwd.as_deref().unwrap_or(started_in));
                // An answer would go out along with a draft.
                let replies = replies(&question.text, git.as_deref()).filter(|_| !session.has_draft());
                waiting.push(Waiting {
                    pane: pane.id,
                    repo: repo.name.clone(),
                    session: tab_title(tab, &self.pool, tab_agent(tab, &self.pool).label()),
                    question: question.text.clone(),
                    asked_at: question.asked_at,
                    replies,
                });
            }
        }
        waiting.sort_by_key(|w| w.asked_at);
        waiting
    }

    /// Sends `text` to the agent in `pane` as the answer to what it asked at `asked_at`, as long
    /// as that is still what it waits for.
    pub(crate) fn reply_to_question(&mut self, pane: Uuid, asked_at: u64, text: &str) {
        let repo = self.state.find_pane(pane).map(|(repo, _, _)| repo.name.clone()).unwrap_or_default();
        let asking = self
            .pool
            .get_mut(pane)
            .filter(|s| !s.has_draft() && s.question().is_some_and(|q| q.asked_at == asked_at));
        match asking {
            // Straight to the prompt it sits at: the queue would hold it back from an agent that
            // reports waiting for the user.
            Some(session) => {
                prompt_queue::send(session, text);
                self.inbox.mark_pane_read(pane);
                toast::success(&self.ctx, format!("Replied “{text}” to {repo}"));
            }
            None => toast::info(&self.ctx, "Nothing sent: that question is no longer waiting"),
        }
        self.keep_typing();
    }

    /// Says yes to the question in the sidebar, as its button does.
    pub(crate) fn reply_yes(&mut self) {
        match question_card::yes_on_offer(&self.ctx) {
            Some((pane, asked_at, yes)) => self.reply_to_question(pane, asked_at, yes),
            None => toast::info(&self.ctx, "No question in the sidebar to say yes to"),
        }
    }

    pub(crate) fn dismiss_question(&mut self, pane: Uuid) {
        if let Some(session) = self.pool.get_mut(pane) {
            session.dismiss_question();
        }
        self.keep_typing();
    }

    /// Hands the keyboard back to the active pane after a click in the sidebar took it away.
    pub(crate) fn keep_typing(&mut self) {
        if self.ctx.memory(|m| m.focused().is_none()) {
            self.focus_active_pane();
        }
    }
}
