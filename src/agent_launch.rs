//! Starts agent CLIs so their lifecycle events reach the pane's event file, whichever agent the
//! command names: Claude Code takes inline settings, Codex session hooks (through
//! `repodeck run-codex`, which pre-trusts them), OpenCode a plugin named in inline config.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::agent_events::{EVENTS_VAR, HOOKS_VAR};

/// The `repodeck` verb that starts Codex with trusted hooks.
pub const CODEX_VERB: &str = "run-codex";
/// OpenCode's terminal UI reads inline JSON config from this variable, laid over its `cli.json`.
pub const OPENCODE_CONFIG_VAR: &str = "OPENCODE_CLI_CONFIG_CONTENT";
const OPENCODE_PLUGIN: &str = include_str!("opencode_plugin.js");
/// The plugin's directory under the data dir. OpenCode loads the file named `tui` in it into the
/// terminal UI, which is the pane's own process; the server is shared by every OpenCode running.
const OPENCODE_PLUGIN_DIR: &str = "opencode-plugin";
const OPENCODE_PLUGIN_FILE: &str = "tui.js";
/// Codex hook events Repodeck listens to, with the tool matcher one of them needs.
const CODEX_HOOKS: &[(&str, Option<&str>)] = &[
    ("SessionStart", None),
    ("UserPromptSubmit", None),
    ("PermissionRequest", None),
    ("PreToolUse", Some("^request_user_input$")),
    ("Stop", None),
    ("Interrupt", None),
    ("SessionEnd", None),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    OpenCode,
    Antigravity,
}

impl Agent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::OpenCode => "OpenCode",
            Self::Antigravity => "Antigravity",
        }
    }

    /// The agent a command token names, by its file name.
    pub fn of(token: &str) -> Option<Self> {
        match Path::new(token).file_name()?.to_str()? {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "opencode" => Some(Self::OpenCode),
            "agy" => Some(Self::Antigravity),
            _ => None,
        }
    }
}

/// The first agent `command` starts, if any.
pub fn agent_of(command: &str) -> Option<Agent> {
    // `repodeck run-codex codex`, as `with_hooks` writes it, starts the agent named after the verb.
    let mut after_verb = false;
    command_tokens(command).find_map(|(start, token)| {
        let named = start || std::mem::replace(&mut after_verb, token == CODEX_VERB);
        Agent::of(token).filter(|_| named)
    })
}

/// Rewrites each agent invocation in a shell command line so its hooks are loaded.
pub fn with_hooks(command: &str) -> String {
    let out: Vec<String> = command_tokens(command)
        .map(|(start, token)| match Agent::of(token).filter(|_| start) {
            Some(Agent::Claude) => format!("{token} --settings \"${HOOKS_VAR}\""),
            Some(Agent::Codex) => format!("repodeck {CODEX_VERB} {token}"),
            Some(Agent::Antigravity) => {
                format!("{token} --settings \"${}\"", crate::antigravity_hooks::SETTINGS_VAR)
            }
            _ => token.to_string(),
        })
        .collect();
    out.join(" ")
}

/// `command` with `task` as the agent's first prompt: Claude Code and Codex take it as an
/// argument, OpenCode as `--prompt`, Antigravity as `--prompt-interactive`.
pub fn with_first_prompt(command: &str, task: &str) -> String {
    // A prompt starting with "-" would read as a flag; a leading space keeps it a prompt.
    let task = if task.starts_with('-') { format!(" {task}") } else { task.to_string() };
    let word = shell_word(&task);
    match agent_of(command) {
        Some(Agent::OpenCode) => format!("{command} --prompt {word}"),
        Some(Agent::Antigravity) => format!("{command} --prompt-interactive {word}"),
        _ => format!("{command} {word}"),
    }
}

/// `text` as one word for POSIX shells and fish alike: single-quoted, with quotes and
/// backslashes (which fish reads as escapes even inside single quotes) put outside the quotes.
fn shell_word(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\'' => out.push_str(r"'\''"),
            '\\' => out.push_str(r"'\\'"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// The command line's words, each flagged when it begins a command.
fn command_tokens(command: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut start = true;
    command.split_whitespace().map(move |token| {
        let at_start = start;
        start = matches!(token, "||" | "&&" | ";" | "|") || token.ends_with(';');
        (at_start, token)
    })
}

/// `-c` overrides registering Repodeck's hooks with Codex, in its TOML syntax. Each appends the
/// hook's JSON payload, newline-terminated, to the file named by `EVENTS_VAR`.
pub fn codex_hook_flags() -> Vec<String> {
    let command = format!("(cat; echo) >> \\\"${EVENTS_VAR}\\\"");
    CODEX_HOOKS
        .iter()
        .flat_map(|(event, matcher)| {
            let matcher = matcher.map(|m| format!("matcher=\"{m}\",")).unwrap_or_default();
            let hook =
                format!("hooks.{event}=[{{{matcher}hooks=[{{type=\"command\",command=\"{command}\"}}]}}]");
            ["-c".to_string(), hook]
        })
        .collect()
}

/// Inline OpenCode config for a pane started with `env`, loading Repodeck's event plugin on top
/// of what the pane's OpenCode is configured with already. None when the plugin can't be written
/// under `data_dir`.
pub fn opencode_config(data_dir: &Path, env: &HashMap<String, String>) -> Option<String> {
    let dir = data_dir.join(OPENCODE_PLUGIN_DIR);
    let file = dir.join(OPENCODE_PLUGIN_FILE);
    if std::fs::read_to_string(&file).ok().as_deref() != Some(OPENCODE_PLUGIN) {
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::write(&file, OPENCODE_PLUGIN).ok()?;
    }
    let var = |name: &str| crate::shell_env::var(env, name);
    let user = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&var("HOME")?).join(".config")))
        .and_then(|config| std::fs::read_to_string(config.join("opencode/cli.json")).ok());
    Some(with_opencode_plugin(&dir, var(OPENCODE_CONFIG_VAR).as_deref(), user.as_deref()))
}

/// The inline config `existing` with the plugin in `dir` added. An inline plugin list replaces
/// the one in the user's own `cli.json` (`user`, read when it is plain JSON), so theirs are
/// carried over.
fn with_opencode_plugin(dir: &Path, existing: Option<&str>, user: Option<&str>) -> String {
    let object =
        |text: Option<&str>| text.and_then(|t| serde_json::from_str::<Value>(t).ok()).filter(Value::is_object);
    let mut config = object(existing).unwrap_or_else(|| json!({}));
    let listed = |config: &Value| config["plugins"].as_array().cloned();
    let mut plugins = listed(&config).or_else(|| listed(&object(user)?)).unwrap_or_default();
    let own = json!(dir.to_string_lossy());
    if !plugins.contains(&own) {
        plugins.push(own);
    }
    config["plugins"] = Value::Array(plugins);
    config.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_prompt_is_one_shell_word() {
        let run = |command: &str| {
            let out =
                std::process::Command::new("sh").args(["-c", &format!("printf '%s|' {command}")]).output();
            String::from_utf8(out.unwrap().stdout).unwrap()
        };
        let line = with_first_prompt("", r"it's a \ test; rm -rf x $(id)");
        assert_eq!(run(&line), r"it's a \ test; rm -rf x $(id)|");
        assert_eq!(run(&with_first_prompt("", "-p print")), " -p print|", "kept from reading as a flag");
        assert_eq!(with_first_prompt("opencode", "hi"), "opencode --prompt 'hi'");
        assert_eq!(with_first_prompt("agy", "hi"), "agy --prompt-interactive 'hi'");
    }

    #[test]
    fn hooks_only_the_first_word_of_each_command() {
        assert_eq!(
            with_hooks("claude --continue || claude"),
            "claude --settings \"$REPODECK_AGENT_HOOKS\" --continue || claude --settings \"$REPODECK_AGENT_HOOKS\""
        );
        assert_eq!(with_hooks("echo claude"), "echo claude");
        assert_eq!(
            with_hooks("/opt/bin/claude --model opus"),
            "/opt/bin/claude --settings \"$REPODECK_AGENT_HOOKS\" --model opus"
        );
        assert_eq!(with_hooks("claude-foo"), "claude-foo");
        assert_eq!(
            with_hooks("codex resume --last || codex"),
            "repodeck run-codex codex resume --last || repodeck run-codex codex"
        );
        assert_eq!(with_hooks("opencode -m gpt"), "opencode -m gpt");
        assert_eq!(agent_of("repodeck run-codex codex resume --last || codex"), Some(Agent::Codex));
        assert_eq!(agent_of(&with_hooks("codex")), Some(Agent::Codex));
        assert_eq!(agent_of(&with_hooks("agy -c || agy")), Some(Agent::Antigravity));
        assert_eq!(agent_of("echo hi"), None);
    }

    #[test]
    fn codex_flags_register_each_hook_as_toml() {
        let flags = codex_hook_flags();
        assert_eq!(flags.len(), CODEX_HOOKS.len() * 2);
        assert!(flags.iter().step_by(2).all(|f| f == "-c"));
        let stop = flags.iter().find(|f| f.starts_with("hooks.Stop=")).unwrap();
        assert_eq!(
            stop,
            "hooks.Stop=[{hooks=[{type=\"command\",command=\"(cat; echo) >> \\\"$REPODECK_AGENT_EVENTS\\\"\"}]}]"
        );
        let input = flags.iter().find(|f| f.starts_with("hooks.PreToolUse=")).unwrap();
        assert!(input.contains("matcher=\"^request_user_input$\","));
    }

    #[test]
    fn opencode_config_adds_the_plugin_to_what_is_configured_already() {
        let root = std::env::temp_dir().join(format!("repodeck-opencode-{}", uuid::Uuid::new_v4()));
        let plugin = root.join(OPENCODE_PLUGIN_DIR);
        let plugins = |existing: Option<&str>, user: Option<&str>| {
            let config: Value = serde_json::from_str(&with_opencode_plugin(&plugin, existing, user)).unwrap();
            (config["plugins"].as_array().unwrap().clone(), config)
        };
        let own = json!(plugin.to_string_lossy());
        let (list, config) = plugins(Some(r#"{"theme":"x","plugins":["other"]}"#), Some(r#"{"plugins":["theirs"]}"#));
        assert_eq!(config["theme"], "x");
        assert_eq!(list, [json!("other"), own.clone()], "an inline list is the one that counts");
        let (list, _) = plugins(None, Some(r#"{"plugins":["theirs",{"package":"p","options":{}}]}"#));
        assert_eq!(list, [json!("theirs"), json!({"package":"p","options":{}}), own.clone()]);
        assert_eq!(plugins(Some("not json"), Some("// commented")).0.as_slice(), std::slice::from_ref(&own));
        let again = with_opencode_plugin(&plugin, Some(&json!({"plugins":[own]}).to_string()), None);
        assert_eq!(serde_json::from_str::<Value>(&again).unwrap()["plugins"].as_array().unwrap().len(), 1);

        // The pane's own config directory is where the user's list is read from.
        std::fs::create_dir_all(root.join("xdg/opencode")).unwrap();
        std::fs::write(root.join("xdg/opencode/cli.json"), r#"{"plugins":["theirs"]}"#).unwrap();
        let env = HashMap::from([
            ("XDG_CONFIG_HOME".to_string(), root.join("xdg").to_string_lossy().into_owned()),
            (OPENCODE_CONFIG_VAR.to_string(), r#"{"animations_enabled":false}"#.to_string()),
        ]);
        let config: Value = serde_json::from_str(&opencode_config(&root, &env).unwrap()).unwrap();
        assert_eq!(config["animations_enabled"], false);
        assert_eq!(config["plugins"][0], "theirs");
        assert_eq!(config["plugins"][1], json!(plugin.to_string_lossy()));
        assert_eq!(std::fs::read_to_string(plugin.join(OPENCODE_PLUGIN_FILE)).unwrap(), OPENCODE_PLUGIN);
        let _ = std::fs::remove_dir_all(root);
    }
}
