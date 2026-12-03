//! What the overview sheet lists about each agent pane, gathered from the panes, their sessions,
//! git and the turns followed in `app_turns`.

use std::time::Duration;

use uuid::Uuid;

use super::sidebar::{tab_agent, tab_program, tab_title};
use crate::agent_events::AgentStatus;
use crate::agent_health::{self, Facts, Issue, Severity};
use crate::git_watcher::GitWatcher;
use crate::model::{AppState, PaneKind};
use crate::programs::Program;
use crate::session_pool::SessionPool;
use crate::turn_changes::TurnSummary;

/// One agent pane as the overview shows it.
pub struct AgentRow {
    pub repo: Uuid,
    pub tab: Uuid,
    pub pane: Uuid,
    pub program: &'static Program,
    pub title: String,
    /// "repo · branch".
    pub place: String,
    pub status: Option<AgentStatus>,
    pub in_status: Duration,
    pub task: Option<String>,
    pub model: Option<String>,
    pub context: Option<f64>,
    pub issues: Vec<Issue>,
    /// What its last finished turn changed, e.g. "3 files · +40 −12".
    pub last_turn: Option<String>,
    /// Criteria met and in all, when the agent has a task brief.
    pub brief: Option<(usize, usize)>,
    /// Waiting for permission, which the row can answer.
    pub asks_approval: bool,
    /// The pane hasn't been opened since the app started, so nothing runs in it yet.
    pub started: bool,
}

impl AgentRow {
    /// Most pressing first: serious issues, then waiting on the user, working, the rest.
    fn rank(&self) -> u8 {
        let worst = self.issues.first().map(|i| i.severity);
        match (worst, self.status) {
            (Some(Severity::Danger), _) => 0,
            (_, Some(s)) if s.needs_attention() && s != AgentStatus::Done => 1,
            (Some(Severity::Warn), _) => 2,
            (_, Some(AgentStatus::Done)) => 3,
            (_, Some(AgentStatus::Working)) => 4,
            _ => 5,
        }
    }
}

/// Every agent pane: panes started as agents, and terminals where an agent reports its status.
pub fn rows(state: &AppState, pool: &SessionPool, git: &GitWatcher) -> Vec<AgentRow> {
    let mut rows = Vec::new();
    for repo in state.projects.iter().flat_map(|p| &p.repos) {
        let branch = git.status(&repo.path).map(|s| s.branch.clone());
        let place = match &branch {
            Some(branch) => format!("{} · {branch}", repo.name),
            None => repo.name.clone(),
        };
        for tab in &repo.tabs {
            let title = tab_title(tab, pool, tab_agent(tab, pool).label());
            let agents =
                tab.panes.iter().filter(|p| p.kind == PaneKind::Agent || pool.agent_status(p.id).is_some());
            for pane in agents {
                let session = pool.get(pane.id);
                let facts = session.map(|s| Facts::of(s, pane)).unwrap_or_default();
                let line = session.and_then(|s| s.agent_status_line());
                rows.push(AgentRow {
                    repo: repo.id,
                    tab: tab.id,
                    pane: pane.id,
                    program: tab_program(tab, pool),
                    title: title.clone(),
                    place: place.clone(),
                    status: facts.status,
                    in_status: facts.in_status,
                    // While it waits for approval, what it asks to do says more than its task.
                    task: session
                        .and_then(|s| s.approval_request().map(|r| format!("Asks: {r}")))
                        .or_else(|| session.and_then(|s| s.agent_prompt()).map(str::to_string))
                        .or_else(|| {
                            pane.brief.as_ref().map(|b| b.goal.clone()).filter(|g| !g.trim().is_empty())
                        }),
                    model: line.as_ref().and_then(|l| l.model.clone()),
                    context: facts.context,
                    issues: session.map(|_| agent_health::check(&facts)).unwrap_or_default(),
                    started: session.is_some(),
                    last_turn: pane.last_turn.as_ref().map(TurnSummary::short),
                    brief: pane.brief.as_ref().map(crate::task_brief::Brief::progress),
                    asks_approval: session.and_then(|s| s.approval_request()).is_some(),
                });
            }
        }
    }
    rows.sort_by_key(AgentRow::rank);
    rows
}
