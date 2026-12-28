//! Git Plus's git layer, ported from its Swift `GitService`: the working tree split into
//! staged / unstaged / conflicted files, staging by file, hunk or line, discarding with an exact
//! backup, and committing. Everything runs the `git` CLI, so hooks, config and credential
//! helpers behave as in a terminal. Blocking: call from a background thread.

pub mod branches;
pub mod commit;
pub mod commit_actions;
pub mod conflict;
pub mod explain;
pub mod graph;
pub mod history;
pub mod merge_plan;
pub mod ops;
pub mod patch;
pub mod stage;
pub mod working_tree;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_conflict;
#[cfg(test)]
mod tests_history;
#[cfg(test)]
mod tests_merge;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs git in `repo` with `input` on stdin; its stdout untouched (diffs need their exact
/// bytes), or what it printed when the exit code isn't in `ok`. Never waits on a terminal for
/// credentials, which the app has no way to answer.
pub(crate) fn run(repo: &Path, args: &[&str], input: Option<&str>, ok: &[i32]) -> Result<String, String> {
    let mut child = crate::shell_env::with_login_path(&mut Command::new("git"))
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't run git: {e}"))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.code().is_some_and(|code| ok.contains(&code)) {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    // A failing hook may print to either stream.
    Err(if stderr.is_empty() { stdout.trim().to_string() } else { stderr })
}

/// `run` for the common case: no input, exit code 0 only.
pub(crate) fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    run(repo, args, None, &[0])
}

/// Whether HEAD names a commit; false on a fresh repo's unborn branch.
pub fn has_head(repo: &Path) -> bool {
    git(repo, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok()
}
