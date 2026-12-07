//! The Changes list: `git status --porcelain=v2 -z` split into conflicted, staged and unstaged
//! files, each with its added / removed line counts, and the diff of one of them.

use std::collections::HashMap;
use std::path::Path;

use super::{git, run};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Staged,
    Unstaged,
    Conflicted,
    /// A file in a commit, shown in History.
    Committed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedFile {
    /// `M`, `A`, `D`, `R` (renamed), `T` (type change), `?` (untracked) or `U` (conflicted).
    pub status: char,
    /// Relative to the repository root.
    pub path: String,
    /// Where a staged rename came from.
    pub old_path: Option<String>,
    pub area: Area,
    /// Line counts; `None` for binary files and before they are counted.
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

impl ChangedFile {
    /// Paths git commands need for this file: a rename's old path too, so staging or
    /// unstaging it moves both halves.
    pub fn pathspec(&self) -> Vec<&str> {
        self.old_path.iter().map(String::as_str).chain([self.path.as_str()]).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkingTree {
    pub conflicted: Vec<ChangedFile>,
    pub staged: Vec<ChangedFile>,
    pub unstaged: Vec<ChangedFile>,
}

impl WorkingTree {
    pub fn is_empty(&self) -> bool {
        self.conflicted.is_empty() && self.staged.is_empty() && self.unstaged.is_empty()
    }
}

/// Reads the working tree with line counts: one `status` and two `diff --numstat` runs.
pub fn read(repo: &Path) -> Result<WorkingTree, String> {
    let mut tree = parse(&git(repo, &["status", "--porcelain=v2", "-z", "--untracked-files=all"])?);
    let staged = numstat(&git(repo, &["diff", "--cached", "--numstat", "-z", "-M"]).unwrap_or_default());
    let unstaged = numstat(&git(repo, &["diff", "--numstat", "-z"]).unwrap_or_default());
    for (files, counts) in [(&mut tree.staged, staged), (&mut tree.unstaged, unstaged)] {
        for file in files.iter_mut() {
            if let Some(&(adds, dels)) = counts.get(&file.path) {
                (file.additions, file.deletions) = (adds, dels);
            }
        }
    }
    Ok(tree)
}

/// Parses `status --porcelain=v2 -z` (with or without `--branch` headers).
pub fn parse(output: &str) -> WorkingTree {
    let mut tree = WorkingTree::default();
    let mut tokens = output.split('\0').filter(|t| !t.is_empty());
    let file = |status, path: &str, old_path, area| ChangedFile {
        status,
        path: path.to_string(),
        old_path,
        area,
        additions: None,
        deletions: None,
    };
    while let Some(token) = tokens.next() {
        match token.as_bytes()[0] {
            b'?' => tree.unstaged.push(file('?', &token[2..], None, Area::Unstaged)),
            b'u' => {
                // u XY sub m1 m2 m3 mW h1 h2 h3 path
                if let Some(path) = token.splitn(11, ' ').nth(10) {
                    tree.conflicted.push(file('U', path, None, Area::Conflicted));
                }
            }
            kind @ (b'1' | b'2') => {
                // 1 XY sub mH mI mW hH hI path  |  2 XY sub mH mI mW hH hI Xscore path \0 origPath
                let rename = kind == b'2';
                let fields: Vec<&str> = token.splitn(if rename { 10 } else { 9 }, ' ').collect();
                let orig = if rename { tokens.next().map(str::to_string) } else { None };
                let (Some(xy), Some(path)) = (fields.get(1), fields.last()) else { continue };
                let mut xy = xy.chars();
                let (Some(x), Some(y)) = (xy.next(), xy.next()) else { continue };
                if x != '.' {
                    let renamed = matches!(x, 'R' | 'C');
                    let status = if renamed { 'R' } else { x };
                    tree.staged.push(file(status, path, orig.filter(|_| renamed), Area::Staged));
                }
                if y != '.' {
                    let status = if matches!(y, 'R' | 'C') { 'M' } else { y };
                    tree.unstaged.push(file(status, path, None, Area::Unstaged));
                }
            }
            _ => {} // "!" ignored entries, "#" headers
        }
    }
    for list in [&mut tree.conflicted, &mut tree.staged, &mut tree.unstaged] {
        list.sort_by(|a, b| a.path.cmp(&b.path));
    }
    tree
}

/// `diff --numstat -z` → path → (added, removed); binary files count as `None`. A rename's
/// record leaves the path empty and gives old and new paths as the next two tokens.
pub fn numstat(output: &str) -> HashMap<String, (Option<u32>, Option<u32>)> {
    let mut counts = HashMap::new();
    let mut tokens = output.split('\0');
    while let Some(token) = tokens.next() {
        let mut cols = token.splitn(3, '\t');
        let (Some(adds), Some(dels), Some(path)) = (cols.next(), cols.next(), cols.next()) else { continue };
        let path = match path {
            "" => match (tokens.next(), tokens.next()) {
                (Some(_), Some(new)) => new,
                _ => continue,
            },
            path => path,
        };
        counts.insert(path.to_string(), (adds.parse().ok(), dels.parse().ok()));
    }
    counts
}

/// The file's unified diff: staged → HEAD vs index, unstaged → index vs worktree, untracked →
/// the whole file as added, conflicted → the worktree file with its markers as-is.
pub fn diff(repo: &Path, file: &ChangedFile, context: u32) -> Result<String, String> {
    let unified = format!("-U{context}");
    let common = ["--no-color", "--no-ext-diff", unified.as_str()];
    let args: Vec<&str> = match (file.area, file.status) {
        (Area::Conflicted, _) => {
            return std::fs::read_to_string(repo.join(&file.path)).map_err(|e| e.to_string());
        }
        // Exit code 1 means "differences found" for --no-index.
        (_, '?') => {
            let args = [&["diff", "--no-index"][..], &common, &["--", "/dev/null", &file.path]].concat();
            return run(repo, &args, None, &[0, 1]);
        }
        (Area::Staged, _) => [&["diff", "--cached", "-M"][..], &common, &["--"], &file.pathspec()].concat(),
        (Area::Unstaged, _) => [&["diff"][..], &common, &["--"], &file.pathspec()].concat(),
        (Area::Committed, _) => return Err("a commit's file has its diff in history::diff".into()),
    };
    git(repo, &args)
}

/// The diff the Git view shows: whitespace-blind when asked (for reading only), otherwise
/// the exact one [`diff`] gives; an error becomes the text.
pub fn view_diff(repo: &Path, file: &ChangedFile, ignore_whitespace: bool) -> String {
    // Untracked or conflicted files have nothing to compare a whitespace-blind diff against.
    let tracked = file.status != '?' && file.area != Area::Conflicted;
    let result = if ignore_whitespace && tracked {
        let mut args = vec!["diff", "-w", "--no-color", "--no-ext-diff"];
        if file.area == Area::Staged {
            args.extend(["--cached", "-M"]);
        }
        args.push("--");
        args.extend(file.pathspec());
        git(repo, &args)
    } else {
        diff(repo, file, 3)
    };
    result.unwrap_or_else(|err| format!("Couldn't read the diff: {err}"))
}
