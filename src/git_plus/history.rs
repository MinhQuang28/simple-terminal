//! History, ported from Git Plus: date-ordered commits a page at a time, searched by message,
//! author, path or SHA, and one commit's files and diffs.

use std::collections::HashMap;
use std::path::Path;

use super::working_tree::{Area, ChangedFile};
use super::{git, run};

/// Git's empty tree, the "parent" of a root commit.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
/// hash, short hash, parents, author, email, unix time, subject, decorations; \x1e ends a record.
const FORMAT: &str = "--format=%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1e";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Author time, seconds since the epoch.
    pub time: i64,
    pub subject: String,
    /// Branches and tags pointing here, e.g. `main`, `origin/main`, `tag: v1.0`.
    pub refs: Vec<String>,
}

impl Commit {
    /// What its diff compares against: the first parent, or the empty tree for a root commit.
    pub fn base(&self) -> &str {
        self.parents.first().map_or(EMPTY_TREE, String::as_str)
    }
}

pub fn parse_commits(output: &str) -> Vec<Commit> {
    output
        .split('\x1e')
        .filter_map(|record| {
            let f: Vec<&str> = record.trim_matches('\n').split('\x1f').collect();
            let [hash, short, parents, author, email, time, subject, refs] = f[..] else { return None };
            Some(Commit {
                hash: hash.into(),
                short: short.into(),
                parents: parents.split_whitespace().map(str::to_string).collect(),
                author: author.into(),
                email: email.into(),
                time: time.parse().unwrap_or(0),
                subject: subject.into(),
                refs: refs
                    .split(',')
                    .map(|r| r.trim().trim_start_matches("HEAD -> ").to_string())
                    .filter(|r| !r.is_empty())
                    .collect(),
            })
        })
        .collect()
}

/// History search: plain words match messages or authors (or a SHA); `author:` and `path:`
/// narrow it down.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Query {
    pub text: String,
    pub author: Option<String>,
    pub paths: Vec<String>,
}

impl Query {
    pub fn parse(raw: &str) -> Self {
        let mut query = Self::default();
        let mut words = Vec::new();
        for token in raw.split_whitespace() {
            let lower = token.to_lowercase();
            if lower.starts_with("author:") && token.len() > 7 {
                query.author = Some(token[7..].to_string());
            } else if lower.starts_with("path:") && token.len() > 5 {
                query.paths.push(token[5..].to_string());
            } else {
                words.push(token);
            }
        }
        query.text = words.join(" ");
        query
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.author.is_none() && self.paths.is_empty()
    }

    fn looks_like_hash(&self) -> bool {
        (4..=40).contains(&self.text.len()) && self.text.chars().all(|c| c.is_ascii_hexdigit())
    }
}

/// One page of history: HEAD's, or every branch's with `all`.
pub fn log(repo: &Path, all: bool, skip: usize, limit: usize, query: &Query) -> Result<Vec<Commit>, String> {
    if query.text.is_empty() {
        return log_with(repo, all, skip, limit, None, query.author.as_deref(), &query.paths);
    }
    // git ANDs --grep with --author: ask for each and merge, newest first.
    let mut commits =
        log_with(repo, all, skip, limit, Some(&query.text), query.author.as_deref(), &query.paths)?;
    if query.author.is_none() {
        commits.extend(log_with(repo, all, skip, limit, None, Some(&query.text), &query.paths)?);
    }
    if query.looks_like_hash()
        && let Ok(hit) = git(repo, &["log", "-1", FORMAT, &query.text, "--"])
    {
        commits.splice(0..0, parse_commits(&hit));
    }
    let mut seen = std::collections::HashSet::new();
    commits.retain(|c| seen.insert(c.hash.clone()));
    commits.sort_by_key(|c| std::cmp::Reverse(c.time));
    Ok(commits)
}

fn log_with(
    repo: &Path,
    all: bool,
    skip: usize,
    limit: usize,
    grep: Option<&str>,
    author: Option<&str>,
    paths: &[String],
) -> Result<Vec<Commit>, String> {
    let (limit, skip) = (format!("-n{limit}"), format!("--skip={skip}"));
    let mut args = vec!["log", FORMAT, "--date-order", &limit, &skip];
    let grep = grep.map(|g| format!("--grep={g}"));
    if let Some(grep) = &grep {
        args.extend(["-i", "--fixed-strings", grep]);
    }
    let author = author.map(|a| format!("--author={a}"));
    if let Some(author) = &author {
        args.extend(["-i", author]);
    }
    if all {
        args.push("--all");
    }
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    match git(repo, &args) {
        Ok(out) => Ok(parse_commits(&out)),
        // A fresh repo has no history yet.
        Err(err) if err.contains("does not have any commits") || err.contains("unknown revision") => {
            Ok(Vec::new())
        }
        Err(err) => Err(err),
    }
}

pub fn head(repo: &Path) -> Option<String> {
    git(repo, &["rev-parse", "--verify", "-q", "HEAD"]).ok().map(|h| h.trim().to_string())
}

/// The files `commit` changed, with line counts, in one `diff --raw --numstat` run.
pub fn files(repo: &Path, commit: &Commit) -> Result<Vec<ChangedFile>, String> {
    let out = git(
        repo,
        &["diff", "--raw", "--numstat", "-z", "-M", "--no-color", commit.base(), &commit.hash, "--"],
    )?;
    Ok(parse_raw_numstat(&out))
}

/// `diff --raw --numstat -z`: the raw records (status and paths), then numstat ones in the same
/// order.
pub fn parse_raw_numstat(output: &str) -> Vec<ChangedFile> {
    let mut files: Vec<ChangedFile> = Vec::new();
    let mut counts: HashMap<usize, (Option<u32>, Option<u32>)> = HashMap::new();
    let mut tokens = output.split('\0');
    let mut stat = 0;
    while let Some(token) = tokens.next() {
        if token.is_empty() {
            continue;
        }
        if token.starts_with(':') {
            let letter = token.rsplit(' ').next().and_then(|s| s.chars().next()).unwrap_or('M');
            let Some(first) = tokens.next() else { break };
            let (path, old) = match letter {
                'R' | 'C' => (tokens.next().unwrap_or(first).to_string(), Some(first.to_string())),
                _ => (first.to_string(), None),
            };
            let status = if letter == 'C' { 'R' } else { letter };
            files.push(ChangedFile {
                status,
                path,
                old_path: old,
                area: Area::Committed,
                additions: None,
                deletions: None,
            });
        } else {
            let mut cols = token.splitn(3, '\t');
            let (Some(adds), Some(dels), Some(path)) = (cols.next(), cols.next(), cols.next()) else {
                continue;
            };
            if path.is_empty() {
                tokens.next();
                tokens.next();
            }
            counts.insert(stat, (adds.parse().ok(), dels.parse().ok()));
            stat += 1;
        }
    }
    for (index, file) in files.iter_mut().enumerate() {
        if let Some(&(adds, dels)) = counts.get(&index) {
            (file.additions, file.deletions) = (adds, dels);
        }
    }
    files
}

pub fn diff(
    repo: &Path,
    commit: &Commit,
    file: &ChangedFile,
    ignore_whitespace: bool,
) -> Result<String, String> {
    let mut args = vec!["diff", "-M", "--no-color", "--no-ext-diff", "-U3"];
    if ignore_whitespace {
        args.push("-w");
    }
    args.extend([commit.base(), commit.hash.as_str(), "--"]);
    args.extend(file.pathspec());
    run(repo, &args, None, &[0])
}

/// The full message; the part after the subject is the body.
pub fn message(repo: &Path, hash: &str) -> String {
    git(repo, &["show", "-s", "--format=%B", hash]).unwrap_or_default().trim().to_string()
}
