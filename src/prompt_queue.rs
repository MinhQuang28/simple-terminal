//! Prompts queued for an agent: the first goes out each time the agent finishes, so the next
//! piece of work starts without the user watching for it. A queue waits while the agent asks
//! for something (approval, input) or reports an error, and moves on once it finishes again.

use crate::agent_events::AgentStatus;
use crate::terminal::TerminalSession;

/// The prompt to send now that the agent reported `status`, taken off the front of `queue`.
pub fn on_status(queue: &mut Vec<String>, status: AgentStatus) -> Option<String> {
    (status == AgentStatus::Done && !queue.is_empty()).then(|| queue.remove(0))
}

/// Whether a prompt can go to an agent in `status` right away instead of waiting its turn:
/// it is idle, done, or not an agent the app knows the state of.
pub fn can_send_now(status: Option<AgentStatus>) -> bool {
    matches!(status, None | Some(AgentStatus::Idle | AgentStatus::Done))
}

/// Whether `queue` is held up by the agent waiting on the user or failing.
pub fn paused(queue: &[String], status: Option<AgentStatus>) -> bool {
    !queue.is_empty() && holds(status)
}

/// Whether an agent in `status` holds its queue: it waits on the user or failed.
pub fn holds(status: Option<AgentStatus>) -> bool {
    matches!(status, Some(AgentStatus::NeedsInput | AgentStatus::NeedsApproval | AgentStatus::Error))
}

/// Types `text` into `session` as a paste and presses Return, as if the user sent it.
pub fn send(session: &mut TerminalSession, text: &str) {
    session.paste(text);
    session.send_input(b"\r".to_vec());
    session.note_prompt_sent();
}

/// What became of a prompt handed to [`submit`].
#[derive(Debug, PartialEq, Eq)]
pub enum Submitted {
    Sent,
    Queued,
}

/// Sends `text` when the agent can take it now and nothing is ahead of it, else queues it.
pub fn submit(
    queue: &mut Vec<String>,
    status: Option<AgentStatus>,
    text: String,
) -> (Submitted, Option<String>) {
    if queue.is_empty() && can_send_now(status) {
        (Submitted::Sent, Some(text))
    } else {
        queue.push(text);
        (Submitted::Queued, None)
    }
}

#[cfg(test)]
#[path = "prompt_queue_tests.rs"]
mod tests;
