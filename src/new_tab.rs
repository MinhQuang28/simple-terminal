//! What a new tab can open: a terminal, the default agent, or another agent Repodeck knows.

use crate::model::{PaneKind, Settings};
use crate::programs::{self, Program};

/// An agent offered by name.
#[derive(Debug, PartialEq, Eq)]
pub struct KnownAgent {
    pub name: &'static str,
    /// Starts a new session. The program alone, which is what a session's agent is told by.
    pub program: &'static str,
    /// Picks the last session up again. `None` for an agent without hooks, which runs as a plain
    /// program in a terminal.
    pub resume: Option<&'static str>,
}

pub const AGENTS: &[KnownAgent] = &[
    KnownAgent { name: "Claude Code", program: "claude", resume: Some("claude --continue || claude") },
    KnownAgent { name: "Codex", program: "codex", resume: Some("codex resume --last || codex") },
    KnownAgent { name: "Antigravity", program: "agy", resume: Some("agy --continue || agy") },
    // With no session to continue OpenCode opens a new one itself.
    KnownAgent { name: "OpenCode", program: "opencode", resume: Some("opencode --continue") },
    KnownAgent { name: "Hermes", program: "hermes", resume: None },
];

/// The known agent `command` starts, by its first word.
pub fn known_agent(command: &str) -> Option<&'static KnownAgent> {
    let program = first_word(command).rsplit('/').next()?;
    AGENTS.iter().find(|agent| agent.program == program)
}

fn first_word(command: &str) -> &str {
    command.split_whitespace().next().unwrap_or_default()
}

/// One thing a new tab can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewTab {
    Terminal,
    /// The agent set in Settings → Agent, with the commands given there.
    DefaultAgent,
    /// An agent other than the default one.
    Agent(&'static KnownAgent),
}

impl NewTab {
    /// Everything on offer: the agents, then a terminal.
    pub fn all(settings: &Settings) -> Vec<Self> {
        let offered = |what: &Self| !matches!(what, Self::Agent(agent) if !settings.offers(agent));
        Self::agents(settings).into_iter().filter(offered).chain([Self::Terminal]).collect()
    }

    /// Every agent, those left out of the menu too.
    pub fn agents(settings: &Settings) -> Vec<Self> {
        let default = known_agent(&settings.agent_command);
        // A command of the user's own isn't among the known agents, so it gets an entry itself.
        let own = default.is_none().then_some(Self::DefaultAgent);
        let agents = AGENTS.iter().map(|agent| Self::of(agent, settings));
        own.into_iter().chain(agents).collect()
    }

    pub fn of(agent: &'static KnownAgent, settings: &Settings) -> Self {
        if settings.is_default_agent(agent) { Self::DefaultAgent } else { Self::Agent(agent) }
    }

    /// What the "+" button and the new-tab key open.
    pub fn chosen(settings: &Settings) -> Self {
        if settings.new_tab == PaneKind::Shell {
            return Self::Terminal;
        }
        let agent = settings.new_tab_agent.as_deref().and_then(known_agent);
        let agent = agent.filter(|agent| settings.offers(agent));
        agent.map_or(Self::DefaultAgent, |agent| Self::of(agent, settings))
    }

    /// Makes this what the "+" button and the new-tab key open.
    pub fn choose(self, settings: &mut Settings) {
        let agent = match self {
            Self::Terminal => None,
            Self::DefaultAgent => known_agent(&settings.agent_command),
            Self::Agent(agent) => Some(agent),
        };
        settings.new_tab = if self == Self::Terminal { PaneKind::Shell } else { PaneKind::Agent };
        settings.new_tab_agent = agent.map(|agent| agent.program.to_string());
    }

    pub fn label(self, settings: &Settings) -> String {
        match self {
            Self::Terminal => "Terminal".into(),
            Self::Agent(agent) => agent.name.into(),
            Self::DefaultAgent => match known_agent(&settings.agent_command) {
                Some(agent) => agent.name.into(),
                None => match first_word(&settings.agent_command) {
                    "" => "Agent".into(),
                    program => program.into(),
                },
            },
        }
    }

    pub fn icon(self, settings: &Settings) -> &'static Program {
        let command = match self {
            Self::Terminal => return programs::shell(),
            Self::Agent(agent) => agent.program,
            Self::DefaultAgent => &settings.agent_command,
        };
        programs::for_command(command).or_else(|| programs::get("agent")).unwrap_or(programs::shell())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_is_offered_once_with_its_own_icon() {
        let mut settings = Settings::default();
        let labels = |s: &Settings| NewTab::all(s).iter().map(|n| n.label(s)).collect::<Vec<_>>();
        let known = ["Claude Code", "Codex", "Antigravity", "OpenCode", "Hermes", "Terminal"];
        assert_eq!(labels(&settings), known);
        let icons: Vec<_> = NewTab::all(&settings).iter().map(|n| n.icon(&settings).name.clone()).collect();
        assert_eq!(icons[1..5], ["Codex", "Antigravity", "OpenCode", "Hermes"]);

        settings.agent_command = "codex --yolo".into();
        assert_eq!(labels(&settings), known);
        assert_eq!(NewTab::all(&settings)[1], NewTab::DefaultAgent, "runs with the user's flags");
        settings.agent_command = "my-agent --fast".into();
        assert_eq!(labels(&settings)[..2], ["my-agent", "Claude Code"]);
    }

    #[test]
    fn a_choice_is_kept_when_the_default_agent_changes() {
        let mut settings = Settings::default();
        assert_eq!(NewTab::chosen(&settings), NewTab::Terminal);
        for what in NewTab::all(&settings) {
            what.choose(&mut settings);
            assert_eq!(NewTab::chosen(&settings), what);
        }
        NewTab::DefaultAgent.choose(&mut settings);
        settings.agent_command = "codex".into();
        assert_eq!(NewTab::chosen(&settings).label(&settings), "Claude Code");
        // Saved before agents could be chosen: whatever the default agent is.
        settings.new_tab_agent = None;
        assert_eq!(NewTab::chosen(&settings), NewTab::DefaultAgent);
    }

    #[test]
    fn a_hidden_agent_is_neither_offered_nor_opened() {
        let mut settings = Settings::default();
        let codex = known_agent("codex").unwrap();
        NewTab::Agent(codex).choose(&mut settings);
        settings.offer(codex, false);
        assert!(!NewTab::all(&settings).contains(&NewTab::Agent(codex)));
        assert!(NewTab::agents(&settings).contains(&NewTab::Agent(codex)));
        assert_eq!(NewTab::chosen(&settings), NewTab::DefaultAgent);
    }

    #[test]
    fn an_agent_is_known_by_its_program() {
        assert_eq!(known_agent("/opt/bin/agy -c").map(|a| a.name), Some("Antigravity"));
        assert_eq!(known_agent("my-agent"), None);
    }
}
