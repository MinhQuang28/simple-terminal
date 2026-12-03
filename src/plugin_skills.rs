//! Skills that come with Claude Code plugins: each installed plugin's `skills` folder, from the
//! index Claude Code keeps in `~/.claude/plugins/installed_plugins.json`.

use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn index(home: &Path) -> PathBuf {
    home.join(".claude/plugins/installed_plugins.json")
}

/// Each installed plugin's name and skills folder, sorted by name.
pub fn installed(home: &Path) -> Vec<(String, PathBuf)> {
    let text = std::fs::read_to_string(index(home)).unwrap_or_default();
    parse(&text)
}

/// Version 2 keys plugins as "name@marketplace", each with a list of installs; version 1 had one
/// install each.
pub fn parse(text: &str) -> Vec<(String, PathBuf)> {
    let Ok(json) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let Some(plugins) = json["plugins"].as_object() else { return Vec::new() };
    let mut out: Vec<(String, PathBuf)> = plugins
        .iter()
        .filter_map(|(key, installs)| {
            let install = installs.as_array().and_then(|a| a.first()).unwrap_or(installs);
            let path = install["installPath"].as_str()?;
            let name = key.split('@').next().unwrap_or(key).to_string();
            Some((name, Path::new(path).join("skills")))
        })
        .collect();
    out.sort();
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_index_versions() {
        let v2 = r#"{"version":2,"plugins":{"shop@official":[{"installPath":"/p/shop/2.1","scope":"user"}],
            "design@official":[{"installPath":"/p/design/1.1"}]}}"#;
        assert_eq!(
            parse(v2),
            [
                ("design".to_string(), PathBuf::from("/p/design/1.1/skills")),
                ("shop".into(), "/p/shop/2.1/skills".into())
            ]
        );
        let v1 = r#"{"version":1,"plugins":{"old@m":{"installPath":"/p/old"}}}"#;
        assert_eq!(parse(v1), [("old".to_string(), PathBuf::from("/p/old/skills"))]);
        assert!(parse("not json").is_empty());
    }
}
