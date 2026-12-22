//! What each known agent runs and whether the new-tab menu offers it. The default agent's commands
//! are `Settings::agent_command` and `agent_resume_command`; the others' are kept by program.

use serde::{Deserialize, Serialize};

use crate::model::Settings;
use crate::new_tab::{AGENTS, KnownAgent, known_agent};

/// Where the default agent's commands are kept, once another is made the default, when they start
/// no agent Repodeck knows.
const OWN: &str = "";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentCommands {
    /// Starts a new session.
    pub start: String,
    /// Picks the last one up after Repodeck restarts.
    pub resume: String,
}

impl AgentCommands {
    pub fn built_in(agent: &KnownAgent) -> Self {
        Self { start: agent.program.into(), resume: agent.resume.unwrap_or(agent.program).into() }
    }
}

impl Settings {
    pub fn is_default_agent(&self, agent: &KnownAgent) -> bool {
        known_agent(&self.agent_command) == Some(agent)
    }

    /// `agent`'s commands as the user left them, blank ones included.
    pub fn typed_commands(&self, agent: &KnownAgent) -> AgentCommands {
        if self.is_default_agent(agent) {
            return self.default_commands();
        }
        self.agent_commands.get(agent.program).cloned().unwrap_or_else(|| AgentCommands::built_in(agent))
    }

    /// What `agent` runs: the built-in command where the user's is blank.
    pub fn commands(&self, agent: &KnownAgent) -> AgentCommands {
        let (typed, built_in) = (self.typed_commands(agent), AgentCommands::built_in(agent));
        let or = |typed: String, built_in| if typed.trim().is_empty() { built_in } else { typed };
        AgentCommands { start: or(typed.start, built_in.start), resume: or(typed.resume, built_in.resume) }
    }

    pub fn default_commands(&self) -> AgentCommands {
        AgentCommands { start: self.agent_command.clone(), resume: self.agent_resume_command.clone() }
    }

    pub fn set_default_commands(&mut self, commands: AgentCommands) {
        self.agent_command = commands.start;
        self.agent_resume_command = commands.resume;
    }

    /// Sets the commands of an agent other than the default one.
    pub fn set_commands(&mut self, agent: &KnownAgent, commands: AgentCommands) {
        if commands == AgentCommands::built_in(agent) {
            self.agent_commands.remove(agent.program);
        } else {
            self.agent_commands.insert(agent.program.into(), commands);
        }
    }

    /// The user's own command that was the default before a known agent became it.
    pub fn own_commands(&self) -> Option<&AgentCommands> {
        self.agent_commands.get(OWN)
    }

    /// Makes `agent` the default, or with `None` the user's own command, keeping the commands of
    /// the one it replaces.
    pub fn make_default(&mut self, agent: Option<&KnownAgent>) {
        let old = known_agent(&self.agent_command);
        if agent == old {
            return;
        }
        let next = match agent {
            Some(agent) => self.commands(agent),
            None => match self.own_commands() {
                Some(own) => own.clone(),
                None => return,
            },
        };
        self.agent_commands.remove(agent.map_or(OWN, |a| a.program));
        let replaced = self.default_commands();
        match old {
            Some(old) => self.set_commands(old, replaced),
            None if replaced.start.trim().is_empty() => {}
            None => {
                self.agent_commands.insert(OWN.into(), replaced);
            }
        }
        self.set_default_commands(next);
        if let Some(agent) = agent {
            self.offer(agent, true);
        }
    }

    /// Whether the new-tab menu offers `agent`; it always does the default one.
    pub fn offers(&self, agent: &KnownAgent) -> bool {
        self.is_default_agent(agent) || !self.hidden_agents.iter().any(|program| program == agent.program)
    }

    pub fn offer(&mut self, agent: &KnownAgent, on: bool) {
        self.hidden_agents.retain(|program| program != agent.program);
        if !on {
            self.hidden_agents.push(agent.program.into());
        }
    }

    /// How to pick up the last session of a pane that was started with `command`, when that is what
    /// an agent is set to run, or its program alone: other flags have no known way back.
    pub fn resume_command(&self, command: &str) -> Option<String> {
        let command = command.trim();
        let with_hooks = || AGENTS.iter().filter(|agent| agent.resume.is_some());
        let set = with_hooks().map(|agent| self.commands(agent)).find(|c| c.start.trim() == command);
        let bare = || with_hooks().find(|agent| agent.program == command).map(AgentCommands::built_in);
        Some(set.or_else(bare)?.resume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(program: &str) -> &'static KnownAgent {
        known_agent(program).unwrap()
    }

    fn typed(start: &str, resume: &str) -> AgentCommands {
        AgentCommands { start: start.into(), resume: resume.into() }
    }

    #[test]
    fn changing_the_default_keeps_everyones_commands() {
        let mut s = Settings { agent_command: "claude --verbose".into(), ..Default::default() };
        s.set_commands(agent("codex"), typed("codex --yolo", "codex resume"));
        s.offer(agent("codex"), false);
        s.make_default(Some(agent("codex")));
        assert_eq!(
            (s.agent_command.as_str(), s.agent_resume_command.as_str()),
            ("codex --yolo", "codex resume")
        );
        assert!(s.offers(agent("codex")) && s.hidden_agents.is_empty());
        assert_eq!(s.commands(agent("claude")).start, "claude --verbose");
        s.make_default(Some(agent("claude")));
        assert_eq!(s.agent_command, "claude --verbose");
        assert_eq!(s.commands(agent("codex")), typed("codex --yolo", "codex resume"));
    }

    #[test]
    fn a_command_of_the_users_own_can_be_gone_back_to() {
        let mut s = Settings::default();
        s.set_default_commands(typed("my-agent --fast", "my-agent -c"));
        s.make_default(Some(agent("claude")));
        assert_eq!(s.agent_command, "claude");
        s.make_default(None);
        assert_eq!(s.default_commands(), typed("my-agent --fast", "my-agent -c"));
        assert!(s.agent_commands.is_empty(), "built-in commands aren't stored");
    }

    #[test]
    fn a_blank_command_runs_the_built_in_one() {
        let mut s = Settings::default();
        s.set_commands(agent("agy"), typed("", "agy -c"));
        assert_eq!(s.typed_commands(agent("agy")).start, "");
        assert_eq!(s.commands(agent("agy")), typed("agy", "agy -c"));
    }

    #[test]
    fn only_known_commands_resume() {
        let mut s = Settings::default();
        assert_eq!(s.resume_command("codex").as_deref(), Some("codex resume --last || codex"));
        assert_eq!(s.resume_command("codex --yolo"), None);
        assert_eq!(s.resume_command("hermes"), None);
        s.set_commands(agent("codex"), typed("codex --yolo", "codex --yolo resume --last"));
        assert_eq!(s.resume_command("codex --yolo").as_deref(), Some("codex --yolo resume --last"));
        // Opened before the flags were added.
        assert_eq!(s.resume_command("codex").as_deref(), Some("codex resume --last || codex"));
    }
}
