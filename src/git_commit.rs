//! Running git for the app's own git features (sync, branches, worktrees).

use std::path::Path;

/// Runs git in `repo`; its stdout trimmed, or what it printed on failure. It never waits on a
/// terminal for credentials, which the app has no way to answer.
pub(crate) fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    crate::git_plus::git(repo, args).map(|out| out.trim().to_string())
}
