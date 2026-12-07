//! Committing the index (or everything, when nothing is staged), amending, and taking the
//! last commit back.

use std::path::Path;

use super::{git, has_head, stage};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// First line of the message; required.
    pub summary: String,
    pub description: String,
    /// Rewrite the last commit instead of adding one.
    pub amend: bool,
}

/// Commits `draft`; with nothing staged (and not amending) stages everything first, as GitHub
/// Desktop does, and puts the index back if the commit (or a hook) fails. Returns git's
/// one-line summary, e.g. "[main 1a2b3c4] feat: x".
pub fn commit(repo: &Path, draft: &Draft) -> Result<String, String> {
    let summary = draft.summary.trim();
    if summary.is_empty() {
        return Err("the commit summary is empty".into());
    }
    let stage_first = !draft.amend && git(repo, &["diff", "--cached", "--quiet"]).is_ok();
    // What was staged before, to put back if the commit doesn't happen; absent mid-merge.
    let before = stage_first.then(|| git(repo, &["write-tree"]).ok()).flatten();
    if stage_first {
        stage::stage_all(repo)?;
    }
    let description = draft.description.trim();
    let mut args = vec!["commit", "--message", summary];
    if !description.is_empty() {
        args.extend(["--message", description]);
    }
    if draft.amend {
        args.push("--amend");
    }
    match git(repo, &args) {
        Ok(out) => Ok(out.lines().next().unwrap_or_default().to_string()),
        Err(err) => {
            if let Some(tree) = before {
                let _ = git(repo, &["read-tree", tree.trim()]);
            }
            Err(err)
        }
    }
}

/// Undoes the last commit, keeping its changes staged. The first commit of a repo leaves an
/// unborn branch with everything staged.
pub fn undo_last_commit(repo: &Path) -> Result<(), String> {
    if !has_head(repo) {
        return Err("there is no commit to undo".into());
    }
    match git(repo, &["rev-parse", "--verify", "--quiet", "HEAD~1"]) {
        Ok(_) => git(repo, &["reset", "--soft", "HEAD~1"]).map(drop),
        Err(_) => git(repo, &["update-ref", "-d", "HEAD"]).map(drop),
    }
}

/// The last commit's message as summary and description, to fill the box when amending.
pub fn last_message(repo: &Path) -> Option<(String, String)> {
    let message = git(repo, &["log", "-1", "--format=%B"]).ok()?;
    let (summary, description) = message.split_once('\n').unwrap_or((&message, ""));
    Some((summary.trim().to_string(), description.trim().to_string()))
}

/// People who committed recently, "Name <email>", newest first, without the user.
pub fn recent_authors(repo: &Path) -> Vec<String> {
    let me = git(repo, &["config", "user.email"]).unwrap_or_default();
    let log = git(repo, &["log", "-300", "--format=%an <%ae>"]).unwrap_or_default();
    let mut authors: Vec<String> = Vec::new();
    for author in log.lines().map(str::trim) {
        let mine = !me.trim().is_empty() && author.ends_with(&format!("<{}>", me.trim()));
        if !author.is_empty() && !mine && !authors.iter().any(|a| a == author) {
            authors.push(author.to_string());
        }
    }
    authors.truncate(20);
    authors
}

/// `description` with a `Co-authored-by:` trailer for `author`, in the trailer paragraph.
pub fn with_co_author(description: &str, author: &str) -> String {
    let trailer = format!("Co-authored-by: {author}");
    let text = description.trim_end();
    if text.contains(&trailer) {
        return text.to_string();
    }
    let last = text.lines().last().unwrap_or_default();
    match (text.is_empty(), last.starts_with("Co-authored-by:")) {
        (true, _) => trailer,
        (false, true) => format!("{text}\n{trailer}"),
        (false, false) => format!("{text}\n\n{trailer}"),
    }
}
