//! How an agent stands, as Settings → Agents puts it in a line under its name.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use eframe::egui::{Id, Ui};

use crate::model::Settings;
use crate::new_tab::NewTab;
use crate::shell_env;

/// How long a look for a program on the PATH holds, in seconds.
const LOOK_AGAIN: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Default,
    DefaultMissing,
    Hidden,
    Missing,
    /// Runs as a plain program, without hooks to report by.
    TerminalOnly,
    Ready,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default agent",
            Self::DefaultMissing => "Default agent · Not found",
            Self::Hidden => "Not in the new-tab menu",
            Self::Missing => "Not found on your PATH",
            Self::TerminalOnly => "Terminal only",
            Self::Ready => "Ready",
        }
    }

    /// Only the default agent missing is worth a warning; nobody has every agent installed.
    pub fn trouble(self) -> bool {
        self == Self::DefaultMissing
    }
}

pub fn of(ui: &Ui, settings: &Settings, what: NewTab) -> Status {
    let (start, agent) = match what {
        NewTab::Agent(agent) => (settings.commands(agent).start, Some(agent)),
        _ => (settings.agent_command.clone(), None),
    };
    let missing = is_missing(ui, settings, &start);
    match agent {
        None if missing => Status::DefaultMissing,
        None => Status::Default,
        Some(agent) if !settings.offers(agent) => Status::Hidden,
        Some(_) if missing => Status::Missing,
        Some(agent) if agent.resume.is_none() => Status::TerminalOnly,
        Some(_) => Status::Ready,
    }
}

/// Whether the program `command` starts is known not to be on the login shell's PATH.
fn is_missing(ui: &Ui, settings: &Settings, command: &str) -> bool {
    // Before the environment is captured nothing can be said.
    let env = shell_env::get(&shell_env::program(&settings.shell));
    let Some(path) = env.and_then(|env| env.get("PATH")) else { return false };
    let now = ui.input(|i| i.time);
    let id = Id::unique(("settings-agent-missing", command));
    if let Some((at, missing)) = ui.data(|d| d.get_temp::<(f64, bool)>(id))
        && now - at < LOOK_AGAIN
    {
        return missing;
    }
    let missing = !on_path(command, path);
    ui.data_mut(|d| d.insert_temp(id, (now, missing)));
    missing
}

/// Whether `command`'s first word is a program on `path`; also when only a shell could tell.
fn on_path(command: &str, path: &str) -> bool {
    let word = command.split_whitespace().next().unwrap_or_default();
    if word.is_empty() || word.contains(['/', '=', '~', '$', '"', '\'', '(']) {
        return true;
    }
    path.split(':').any(|dir| is_program(&Path::new(dir).join(word)))
}

fn is_program(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_on_the_path() {
        let path = "/nowhere:/usr/bin:/bin";
        assert!(on_path("ls -la", path));
        assert!(!on_path("no-such-agent --fast", path));
        assert!(!on_path("ls", "/nowhere"));
        // Nothing the PATH alone settles.
        assert!(on_path("FOO=1 no-such-agent", path) && on_path("~/bin/agent", path));
    }
}
