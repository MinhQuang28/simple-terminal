//! Where Claude Code connects: Anthropic's own API, or a gateway or another provider named by
//! `ANTHROPIC_BASE_URL`. There the API key is the only credential that works, and with the key
//! hidden Claude sends the subscription's token to that endpoint instead, so "Use subscription"
//! leaves the keys alone.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Names the endpoint Claude Code talks to instead of Anthropic's API.
const BASE_URL_VAR: &str = "ANTHROPIC_BASE_URL";
/// Moves Claude Code's user settings out of `~/.claude`.
const CONFIG_DIR_VAR: &str = "CLAUDE_CONFIG_DIR";

/// Whether a Claude Code started in `cwd` connects to an endpoint of the user's choosing: the
/// base URL is set in the environment of a pane started with `env`, or in the `env` of a settings
/// file Claude reads there.
pub fn is_custom(cwd: &Path, env: &HashMap<String, String>) -> bool {
    let var = |name: &str| crate::shell_env::var(env, name);
    if var(BASE_URL_VAR).is_some() {
        return true;
    }
    let user = var(CONFIG_DIR_VAR).map(PathBuf::from).or_else(|| Some(Path::new(&var("HOME")?).join(".claude")));
    let project = cwd.join(".claude");
    let files = [
        user.map(|dir| dir.join("settings.json")),
        Some(project.join("settings.json")),
        Some(project.join("settings.local.json")),
    ];
    files.iter().flatten().any(|file| sets_base_url(file))
}

fn sets_base_url(settings: &Path) -> bool {
    let Ok(text) = fs::read_to_string(settings) else { return false };
    serde_json::from_str::<Value>(&text)
        .is_ok_and(|json| json["env"][BASE_URL_VAR].as_str().is_some_and(|url| !url.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_url_in_the_environment_or_claudes_settings_is_a_custom_endpoint() {
        let root = std::env::temp_dir().join(format!("repodeck-endpoint-{}", uuid::Uuid::new_v4()));
        let (home, repo) = (root.join("home"), root.join("repo"));
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(repo.join(".claude")).unwrap();
        // Empty values keep the variables of whoever runs the tests out of it.
        let env = |base_url: &str| {
            HashMap::from([
                (BASE_URL_VAR.to_string(), base_url.to_string()),
                (CONFIG_DIR_VAR.to_string(), String::new()),
                ("HOME".to_string(), home.to_string_lossy().into_owned()),
            ])
        };
        let gateway = r#"{"env":{"ANTHROPIC_BASE_URL":"https://gateway.example"}}"#;
        assert!(!is_custom(&repo, &env("")));
        assert!(is_custom(&repo, &env("https://gateway.example")));

        // A key alone still goes to Anthropic.
        fs::write(home.join(".claude/settings.json"), r#"{"env":{"ANTHROPIC_API_KEY":"k"}}"#).unwrap();
        assert!(!is_custom(&repo, &env("")));
        fs::write(home.join(".claude/settings.json"), gateway).unwrap();
        assert!(is_custom(&repo, &env("")), "the user's settings");

        fs::write(home.join(".claude/settings.json"), "not json").unwrap();
        assert!(!is_custom(&repo, &env("")));
        fs::write(repo.join(".claude/settings.local.json"), gateway).unwrap();
        assert!(is_custom(&repo, &env("")), "the project's local settings");
        let _ = fs::remove_dir_all(root);
    }
}
