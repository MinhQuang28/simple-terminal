//! The permission rules Claude Code applies in a repo, from the three settings files it reads:
//! the user's, the project's shared one and the project's local one.

use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    User,
    Project,
    Local,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Scope::User => "You, every project",
            Scope::Project => "This project, shared",
            Scope::Local => "This project, only you",
        }
    }
}

/// One settings file's rules; empty when the file is missing or sets none.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub scope: Scope,
    pub path: PathBuf,
    pub exists: bool,
    pub allow: Vec<String>,
    pub ask: Vec<String>,
    pub deny: Vec<String>,
    /// e.g. "acceptEdits", "plan", "bypassPermissions".
    pub default_mode: Option<String>,
    /// The file is there but isn't valid JSON, so Claude Code ignores it too.
    pub broken: bool,
}

impl Rules {
    pub fn is_empty(&self) -> bool {
        self.allow.is_empty() && self.ask.is_empty() && self.deny.is_empty() && self.default_mode.is_none()
    }
}

/// The rules for `repo`, the user's first.
pub fn read(repo: &Path) -> Vec<Rules> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    [
        (Scope::User, home.join(".claude/settings.json")),
        (Scope::Project, repo.join(".claude/settings.json")),
        (Scope::Local, repo.join(".claude/settings.local.json")),
    ]
    .into_iter()
    .map(|(scope, path)| {
        let text = std::fs::read_to_string(&path).ok();
        parse(scope, path, text.as_deref())
    })
    .collect()
}

/// `text` is the file's contents, `None` when it doesn't exist.
pub fn parse(scope: Scope, path: PathBuf, text: Option<&str>) -> Rules {
    let json = text.map(serde_json::from_str::<Value>);
    let broken = matches!(json, Some(Err(_)));
    let permissions = match &json {
        Some(Ok(json)) => json["permissions"].clone(),
        _ => Value::Null,
    };
    let list = |key: &str| -> Vec<String> {
        let items = permissions[key].as_array().into_iter().flatten();
        items.filter_map(|v| v.as_str().map(str::to_string)).collect()
    };
    Rules {
        scope,
        exists: text.is_some(),
        allow: list("allow"),
        ask: list("ask"),
        deny: list("deny"),
        default_mode: permissions["defaultMode"].as_str().map(str::to_string),
        broken,
        path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_list_and_the_mode() {
        let text = r#"{"permissions":{"allow":["Bash(npm test)","Read"],"deny":["Bash(rm:*)"],
            "defaultMode":"acceptEdits"},"model":"opus"}"#;
        let rules = parse(Scope::Project, "s.json".into(), Some(text));
        assert_eq!(rules.allow, ["Bash(npm test)", "Read"]);
        assert_eq!(rules.deny, ["Bash(rm:*)"]);
        assert!(rules.ask.is_empty());
        assert_eq!(rules.default_mode.as_deref(), Some("acceptEdits"));
        assert!(rules.exists && !rules.broken);
    }

    #[test]
    fn missing_and_broken_files_have_no_rules() {
        let missing = parse(Scope::Local, "x".into(), None);
        assert!(!missing.exists && missing.is_empty() && !missing.broken);
        let broken = parse(Scope::User, "x".into(), Some("{ nope"));
        assert!(broken.exists && broken.broken && broken.is_empty());
        let none = parse(Scope::User, "x".into(), Some(r#"{"model":"opus"}"#));
        assert!(none.is_empty() && !none.broken);
    }
}
