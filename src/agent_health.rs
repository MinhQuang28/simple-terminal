//! What may be wrong with an agent pane, from what Repodeck already knows of it: stuck working
//! with no output, waiting on the user for long, a context window nearly full, a failed turn, a
//! process that exited, prompts held up in its queue.

use std::time::Duration;

use crate::agent_events::AgentStatus;
use crate::model::Pane;
use crate::terminal::TerminalSession;

/// Working this long without printing anything looks stuck.
const STUCK_AFTER: Duration = Duration::from_secs(10 * 60);
/// Waiting on an answer this long is worth a reminder.
const WAITING_AFTER: Duration = Duration::from_secs(5 * 60);
const CONTEXT_WARN: f64 = 80.0;
const CONTEXT_DANGER: f64 = 90.0;
/// The label of a failed turn, which the sidebar already marks with its status.
pub const FAILED: &str = "Failed";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warn,
    Danger,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    /// A few words for a chip, e.g. "Context 92%".
    pub label: String,
    /// What it means and what to do, for its tooltip.
    pub detail: String,
}

/// What the checks look at, gathered from a pane and its session.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub status: Option<AgentStatus>,
    /// How long it has been in `status`.
    pub in_status: Duration,
    /// How long since the pane last printed anything.
    pub quiet: Duration,
    pub context: Option<f64>,
    pub exited: bool,
    pub queued: usize,
}

impl Facts {
    pub fn of(session: &TerminalSession, pane: &Pane) -> Self {
        Self {
            status: session.agent_status(),
            in_status: session.agent_status_age(),
            quiet: session.last_output.elapsed(),
            context: session.agent_status_line().and_then(|s| s.context_percent),
            exited: session.exited,
            queued: pane.queue.len(),
        }
    }
}

/// The issues `facts` show, most serious first.
pub fn check(facts: &Facts) -> Vec<Issue> {
    let issue = |severity, label: String, detail: &str| Issue { severity, label, detail: detail.to_string() };
    let mut issues = Vec::new();
    if facts.exited {
        issues.push(issue(
            Severity::Danger,
            "Exited".into(),
            "The agent's process ended. Restart the pane to go on.",
        ));
    }
    match facts.status {
        Some(AgentStatus::Error) => {
            issues.push(issue(Severity::Danger, FAILED.into(), "The last turn ended with an error."));
        }
        Some(AgentStatus::Working) if facts.quiet >= STUCK_AFTER => {
            let label = format!("Quiet {}", duration(facts.quiet));
            issues.push(issue(
                Severity::Warn,
                label,
                "Working, but nothing printed for a while — it may be stuck.",
            ));
        }
        Some(status @ (AgentStatus::NeedsApproval | AgentStatus::NeedsInput))
            if facts.in_status >= WAITING_AFTER =>
        {
            let what = if status == AgentStatus::NeedsApproval { "approval" } else { "an answer" };
            let label = format!("Waiting {}", duration(facts.in_status));
            issues.push(issue(Severity::Warn, label, &format!("Has been waiting for {what}.")));
        }
        _ => {}
    }
    if let Some(context) = facts.context.filter(|c| *c >= CONTEXT_WARN) {
        let severity = if context >= CONTEXT_DANGER { Severity::Danger } else { Severity::Warn };
        let label = format!("Context {context:.0}%");
        issues.push(issue(
            severity,
            label,
            "The context window is nearly full; /compact or start fresh soon.",
        ));
    }
    if facts.queued > 0 && crate::prompt_queue::holds(facts.status) {
        let label = format!("{} queued, paused", facts.queued);
        issues.push(issue(Severity::Warn, label, "Queued prompts wait until the agent is answered."));
    }
    issues.sort_by_key(|i| std::cmp::Reverse(i.severity));
    issues
}

/// "45s", "12m", "1h 5m".
pub fn duration(d: Duration) -> String {
    let secs = d.as_secs();
    match secs {
        0..60 => format!("{secs}s"),
        60..3_600 => format!("{}m", secs / 60),
        _ if secs % 3_600 < 60 => format!("{}h", secs / 3_600),
        _ => format!("{}h {}m", secs / 3_600, secs % 3_600 / 60),
    }
}

#[cfg(test)]
#[path = "agent_health_tests.rs"]
mod tests;
