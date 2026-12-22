//! What a click on a system notification does: its body shows the pane it came from, and Allow or
//! Deny answers the permission request it was posted for, and no other.

use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::attention::{self, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Open,
    Allow,
    Deny,
}

impl RepodeckApp {
    pub(crate) fn notification_reply(&mut self, target: Target, reply: Reply) {
        let allow = match reply {
            Reply::Open => {
                self.focus_pane(target.pane);
                return;
            }
            Reply::Allow => true,
            Reply::Deny => false,
        };
        let session = self.pool.get_mut(target.pane);
        match session.filter(|s| target.ticket.is_some() && s.approval_ticket() == target.ticket) {
            Some(session) => session.answer_approval(allow),
            // The user is in another app, so this has to reach them there.
            None => attention::notify(
                "That request is no longer waiting",
                "Nothing was answered. Click to see what the agent is doing.",
                false,
                Some(Target { pane: target.pane, ticket: None }),
            ),
        }
        self.withdraw_answered();
    }

    /// Remembers that `pane`'s request `ticket` can be answered from a notification.
    pub(crate) fn note_asked(&mut self, pane: Uuid, ticket: Uuid) {
        self.asked.push(Target { pane, ticket: Some(ticket) });
    }

    /// Takes back the notifications whose request was answered or dropped meanwhile.
    pub(crate) fn withdraw_answered(&mut self) {
        let pool = &self.pool;
        self.asked.retain(|target| {
            let waiting = pool.get(target.pane).is_some_and(|s| s.approval_ticket() == target.ticket);
            if !waiting {
                attention::withdraw(target);
            }
            waiting
        });
    }
}
