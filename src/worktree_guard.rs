//! Keeps Claude Code from making worktrees the user doesn't see: a hook on its tools turns down
//! `git worktree add` and Claude's own worktree tools, and says to use `repodeck worktree`, which
//! lists what it makes in the sidebar. All of it comes with the settings of a Claude started in a
//! pane; one started anywhere else is left as it is.

use std::io::Read;

use serde_json::{Value, json};

/// The `repodeck` verb the hook runs, with the tool call on stdin.
pub const VERB: &str = "guard-worktree";

const REASON: &str = "The user only wants worktrees they can see in Repodeck, so this one was not \
made. Work in the repository's own folder. If the work really needs a checkout of its own, or the \
user asked for one, run `repodeck worktree new <repo folder> --branch <name> --no-tab` and work in \
the path `repodeck worktree list <repo folder>` then shows. Don't work around this with a clone, a \
script or a temporary folder.";

/// What Claude is told as a session starts. No apostrophes: it is quoted for the shell with them.
const RULES: &str = "You run inside Repodeck, where the user follows your work in the folder of \
the repository. Write code there. Make a worktree only if the user asks for one or the work really \
needs it, and only with `repodeck worktree new <repo folder> --branch <name> --no-tab`, which shows \
it in the sidebar. When code was merged or pushed from anywhere else, finish with `git pull \
--ff-only` in the folder of the repository; if that refuses, do not force it but say which branch or \
path holds the code.";

/// The hook that gives Claude [`RULES`]: what it prints as a session starts becomes context.
pub fn rules_hook() -> Value {
    json!({ "type": "command", "command": format!("printf '%s\\n' '{RULES}'") })
}

/// The hook for Claude Code's settings. Only a call that mentions worktrees starts `repodeck`, as
/// it runs before every shell command.
pub fn hook() -> Value {
    let command = format!(
        r#"call=$(cat); case "$call" in *[Ww]orktree*) printf '%s' "$call" | "${}" {VERB};; esac"#,
        crate::shell_integration::EXE_VAR
    );
    json!([{
        "matcher": "Bash|EnterWorktree|Agent|Task|Workflow",
        "hooks": [{ "type": "command", "command": command }],
    }])
}

/// Answers the tool call on stdin: a refusal on stdout, or nothing to let it through.
pub fn run() {
    let mut call = String::new();
    if std::io::stdin().read_to_string(&mut call).is_err() {
        return;
    }
    let call = serde_json::from_str(&call).unwrap_or(Value::Null);
    if makes_worktree(&call) {
        let answer = json!({ "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": REASON,
        }});
        println!("{answer}");
    }
}

fn makes_worktree(call: &Value) -> bool {
    let input = &call["tool_input"];
    let text = |key: &str| input[key].as_str().unwrap_or_default();
    match call["tool_name"].as_str() {
        Some("Bash") => adds_worktree(text("command")),
        // With a path it enters one that is there already.
        Some("EnterWorktree") => text("path").is_empty(),
        Some("Agent" | "Task") => text("isolation") == "worktree",
        Some("Workflow") => {
            let script: String = text("script").split_whitespace().collect();
            ["'", "\"", "`"].iter().any(|quote| script.contains(&format!("isolation:{quote}worktree")))
        }
        _ => false,
    }
}

/// Whether the shell line `command` runs `git worktree add`, rather than mentions it.
fn adds_worktree(command: &str) -> bool {
    commands(command).iter().any(|words| {
        let mut words = words.iter().map(String::as_str).skip_while(|word| leads(word));
        let Some(program) = words.next() else { return false };
        let mut rest = words;
        match program.rsplit('/').next().unwrap_or(program) {
            "git" => {
                while let Some(word) = rest.next() {
                    match word {
                        // Options before the subcommand; these take the next word along.
                        "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => _ = rest.next(),
                        _ if word.starts_with('-') => {}
                        _ => return word == "worktree" && rest.next() == Some("add"),
                    }
                }
                false
            }
            // A line of its own, as in `bash -lc "…"`.
            "sh" | "bash" | "zsh" | "eval" => rest.any(adds_worktree),
            _ => false,
        }
    })
}

/// Whether `word` only leads up to the program that runs: `if`, `sudo`, `timeout 30`, `A=b`.
fn leads(word: &str) -> bool {
    const LEADING: &[&str] = &[
        "if", "then", "else", "elif", "do", "while", "until", "!", "time", "env", "command", "exec", "sudo",
        "nohup", "nice", "timeout", "gtimeout",
    ];
    let assigns = word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    });
    LEADING.contains(&word) || assigns || word.starts_with(|c: char| c.is_ascii_digit())
}

/// Splits a shell line into its commands and those into words. What is in quotes stays one word.
fn commands(line: &str) -> Vec<Vec<String>> {
    let (mut commands, mut words, mut word) = (Vec::new(), Vec::new(), String::new());
    let mut quote = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some('\''), c) => word.push(c),
            // A line continued on the next one goes on as if on the same.
            (_, '\\') => word.extend(chars.next().filter(|next| *next != '\n')),
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() || ";|&(){}".contains(c) => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                if c == '\n' || !c.is_whitespace() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            (None, c) => word.push(c),
        }
    }
    words.push(word);
    commands.push(words);
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_worktree_being_made_in_a_shell_line() {
        for line in [
            "git worktree add ../x",
            "cd /r && git worktree add --detach $S/fix41 origin/develop 2>&1 | tail -1",
            "S=/tmp/x; W=$S/wt git -C \"/my repo\" -c core.x=1 worktree add -q -b fix/a $W",
            "git fetch\ngit worktree \\\n  add x",
            "for b in a b; do git worktree add $b; done",
            "if ! /usr/bin/git worktree add x; then exit 1; fi",
            "timeout 30 git worktree add x",
            "bash -lc 'cd /r && git worktree add x'",
            "W=$(git worktree add x)",
        ] {
            assert!(adds_worktree(line), "{line}");
        }
    }

    #[test]
    fn leaves_everything_else_alone() {
        for line in [
            "git worktree list",
            "git worktree remove ../x && git worktree prune",
            "git commit -m 'docs: never git worktree add; use repodeck'",
            "rg \"git worktree add\" src",
            "echo git worktree add",
            "repodeck worktree new /r --branch fix/a --no-tab",
            "git add worktree add",
            "",
        ] {
            assert!(!adds_worktree(line), "{line}");
        }
    }

    #[test]
    fn the_rules_reach_claude_as_they_are_written() {
        let command = rules_hook()["command"].as_str().unwrap().to_string();
        let out = std::process::Command::new("/bin/sh").args(["-c", &command]).output().unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("{RULES}\n"));
    }

    #[test]
    fn covers_the_tools_that_make_their_own() {
        let makes = |tool: &str, input: Value| makes_worktree(&json!({"tool_name": tool, "tool_input": input}));
        assert!(makes("EnterWorktree", json!({"name": "x"})) && makes("EnterWorktree", json!({})));
        assert!(!makes("EnterWorktree", json!({"path": "/r-x"})));
        assert!(makes("Agent", json!({"prompt": "p", "isolation": "worktree"})));
        assert!(!makes("Agent", json!({"prompt": "make a worktree"})));
        assert!(makes("Workflow", json!({"script": "agent('p', { isolation: 'worktree' })"})));
        assert!(!makes("Read", json!({"file_path": "/worktree"})));
        assert!(makes("Bash", json!({"command": "git worktree add x"})));
        assert!(!makes_worktree(&Value::Null));
    }
}
