//! Answering an agent from outside its pane: the question its turn ended with, and whether its
//! prompt may hold a draft, which would go out together with the answer.

use super::session::TerminalSession;
use crate::agent_events::AgentStatus;
use crate::agent_question::Question;

impl TerminalSession {
    /// The question the agent in the pane waits on an answer to.
    pub fn question(&self) -> Option<&Question> {
        self.agent.as_ref().filter(|agent| !agent.ended() && !self.exited)?.question()
    }

    /// Stops bringing up the question, which stays in the pane.
    pub fn dismiss_question(&mut self) {
        if let Some(agent) = &mut self.agent {
            agent.dismiss_question();
        }
    }

    /// Whether something was typed or pasted here since a prompt was last sent.
    pub fn has_draft(&self) -> bool {
        self.draft
    }

    /// Takes note of input on its way to the pane.
    pub(super) fn note_draft(&mut self, bytes: &[u8]) {
        // Whatever is pressed over a permission prompt picks an answer there.
        if self.agent_status() == Some(AgentStatus::NeedsApproval) {
            return;
        }
        self.draft = match bytes {
            // Enter sends the prompt and ⌃C clears it.
            b"\r" | b"\x03" => false,
            bytes => self.draft || writes_text(bytes),
        };
    }
}

/// Whether typed `bytes` may leave something in a prompt. Not the keys that only steer an agent:
/// Escape, ⇧Tab and Control with a letter. Tab takes a suggestion and arrows recall old prompts.
fn writes_text(bytes: &[u8]) -> bool {
    !matches!(bytes, b"\x1b" | b"\x1b[Z" | [0x00..=0x08] | [0x0a..=0x1f])
}

#[cfg(test)]
mod tests {
    use super::writes_text;

    #[test]
    fn keys_that_only_steer_the_agent_leave_no_draft() {
        for steering in [&b"\x1b"[..], b"\x1b[Z", b"\x0f", b"\x14"] {
            assert!(!writes_text(steering), "{steering:?}");
        }
        for writing in [&b"a"[..], "có".as_bytes(), b"\t", b"\x1b[A", b"\x1b\r", b"\x1b[200~x\x1b[201~"] {
            assert!(writes_text(writing), "{writing:?}");
        }
    }
}
