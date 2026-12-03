//! Following agents' turns to summarise what each one changed (`turn_changes`): a turn starts when
//! an agent goes to work from rest and ends when it is done or fails; git runs off the UI thread.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use uuid::Uuid;

use crate::agent_events::AgentStatus;
use crate::app::RepodeckApp;
use crate::model::now_secs;
use crate::turn_changes::{self, Base};

#[derive(Default)]
pub struct TurnTracker {
    last: HashMap<Uuid, AgentStatus>,
    bases: HashMap<Uuid, Base>,
    /// Panes whose finished turn is still being compared, for `wait` to hold on for.
    finishing: HashSet<Uuid>,
}

impl TurnTracker {
    /// Whether `pane`'s turn just ended and its summary is still being made.
    pub fn finishing(&self, pane: Uuid) -> bool {
        self.finishing.contains(&pane)
    }
}

/// An agent pane as seen this frame.
pub struct Seen {
    pub pane: Uuid,
    pub status: AgentStatus,
    pub cwd: PathBuf,
    pub prompt: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// Whether going from `before` to `now` starts or ends a turn. Waiting on the user mid-turn is
/// still the same turn.
pub fn edge(before: Option<AgentStatus>, now: AgentStatus) -> Option<Edge> {
    use AgentStatus::*;
    let busy = |s: AgentStatus| matches!(s, Working | NeedsApproval | NeedsInput);
    match (before, now) {
        (before, Working) if !before.is_some_and(busy) => Some(Edge::Start),
        (Some(before), Done | Error) if busy(before) => Some(Edge::End),
        _ => None,
    }
}

impl RepodeckApp {
    pub(crate) fn observe_turns(&mut self, seen: Vec<Seen>) {
        for Seen { pane, status, cwd, prompt } in seen {
            let before = self.turns.last.insert(pane, status);
            match edge(before, status) {
                Some(Edge::Start) => self.spawn_job("turn-start", move || {
                    let base = turn_changes::start(&cwd);
                    Box::new(move |app: &mut RepodeckApp| match base {
                        Some(base) => _ = app.turns.bases.insert(pane, base),
                        None => _ = app.turns.bases.remove(&pane),
                    })
                }),
                Some(Edge::End) => {
                    let Some(base) = self.turns.bases.remove(&pane) else { continue };
                    self.turns.finishing.insert(pane);
                    self.spawn_job("turn-end", move || {
                        let summary = turn_changes::finish(&base, prompt, now_secs());
                        Box::new(move |app: &mut RepodeckApp| {
                            app.turns.finishing.remove(&pane);
                            if let Some(pane) = app.state.pane_mut(pane) {
                                pane.last_turn = Some(summary);
                                app.dirty = true;
                            }
                        })
                    });
                }
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AgentStatus::*;

    #[test]
    fn a_turn_runs_from_work_to_done() {
        assert_eq!(edge(None, Working), Some(Edge::Start));
        assert_eq!(edge(Some(Idle), Working), Some(Edge::Start));
        assert_eq!(edge(Some(Done), Working), Some(Edge::Start));
        assert_eq!(edge(Some(Working), Done), Some(Edge::End));
        assert_eq!(edge(Some(Working), Error), Some(Edge::End));
    }

    #[test]
    fn waiting_on_the_user_stays_in_the_turn() {
        assert_eq!(edge(Some(Working), NeedsApproval), None);
        assert_eq!(edge(Some(NeedsApproval), Working), None);
        assert_eq!(edge(Some(NeedsInput), Done), Some(Edge::End));
        assert_eq!(edge(Some(Idle), Done), None, "a Done seen without its turn isn't summarised");
    }
}
