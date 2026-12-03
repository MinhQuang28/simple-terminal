//! A task brief for an agent pane: what the task is for and how to tell it is done. Kept with the
//! pane, sent to the agent as a prompt, ticked off as criteria are met.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brief {
    pub goal: String,
    pub criteria: Vec<Criterion>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Criterion {
    pub text: String,
    pub done: bool,
}

impl Brief {
    pub fn is_empty(&self) -> bool {
        self.goal.trim().is_empty() && self.criteria.iter().all(|c| c.text.trim().is_empty())
    }

    /// Criteria met and in all, e.g. (2, 5).
    pub fn progress(&self) -> (usize, usize) {
        (self.criteria.iter().filter(|c| c.done).count(), self.criteria.len())
    }

    /// The brief as a prompt: the goal, the criteria numbered as `repodeck brief` numbers them,
    /// and how to tick one off, so the agent's progress shows in Repodeck as it goes.
    pub fn prompt(&self) -> String {
        let mut text = String::new();
        if !self.goal.trim().is_empty() {
            text.push_str(&format!("Goal: {}\n", self.goal.trim()));
        }
        if !self.criteria.is_empty() {
            text.push_str("\nAcceptance criteria:\n");
            for (n, criterion) in self.criteria.iter().enumerate() {
                let mark = if criterion.done { "x" } else { " " };
                text.push_str(&format!("{}. [{mark}] {}\n", n + 1, criterion.text.trim()));
            }
            text.push_str(
                "\nAs you meet a criterion, tick it with `repodeck brief --check <number>`. When you \
                 finish, say which are met, with evidence.",
            );
        }
        text.trim_end().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief() -> Brief {
        Brief {
            goal: " Rate-limit the login API ".into(),
            criteria: vec![
                Criterion { text: "429 after 5 tries a minute".into(), done: true },
                Criterion { text: "Tests cover it".into(), done: false },
            ],
        }
    }

    #[test]
    fn prompt_lists_goal_and_criteria() {
        let expected = "Goal: Rate-limit the login API\n\nAcceptance criteria:\n1. [x] 429 after 5 tries a minute\n\
                        2. [ ] Tests cover it\n\nAs you meet a criterion, tick it with `repodeck brief --check \
                        <number>`. When you finish, say which are met, with evidence.";
        assert_eq!(brief().prompt(), expected);
    }

    #[test]
    fn progress_counts_ticks() {
        assert_eq!(brief().progress(), (1, 2));
        assert!(Brief::default().is_empty());
        assert!(!brief().is_empty());
    }
}
