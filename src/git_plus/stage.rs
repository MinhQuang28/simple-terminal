//! Moving files between the worktree and the index, and discarding them with a backup that
//! "Undo" restores byte for byte.

use std::path::{Component, Path, PathBuf};

use super::working_tree::{Area, ChangedFile};
use super::{git, has_head};

fn paths(files: &[ChangedFile]) -> Vec<&str> {
    files.iter().flat_map(ChangedFile::pathspec).collect()
}

/// Runs `git <base> -- <paths>`, doing nothing when there are no paths.
fn with_paths(repo: &Path, base: &[&str], paths: &[&str]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    git(repo, &[base, &["--"], paths].concat()).map(drop)
}

pub fn stage(repo: &Path, files: &[ChangedFile]) -> Result<(), String> {
    with_paths(repo, &["add", "-A"], &paths(files))
}

pub fn unstage(repo: &Path, files: &[ChangedFile]) -> Result<(), String> {
    match has_head(repo) {
        true => with_paths(repo, &["restore", "--staged"], &paths(files)),
        // Unborn branch: there is no HEAD to restore the index from.
        false => with_paths(repo, &["rm", "--cached", "-r", "-q"], &paths(files)),
    }
}

pub fn stage_all(repo: &Path) -> Result<(), String> {
    git(repo, &["add", "-A"]).map(drop)
}

pub fn unstage_all(repo: &Path) -> Result<(), String> {
    match has_head(repo) {
        true => git(repo, &["reset", "-q"]).map(drop),
        false => git(repo, &["rm", "--cached", "-r", "-q", "."]).map(drop),
    }
}

/// Unstaged: back to the index version (untracked files are deleted). Staged or conflicted:
/// back to HEAD in both the index and the worktree.
pub fn discard(repo: &Path, files: &[ChangedFile]) -> Result<(), String> {
    let (untracked, tracked): (Vec<_>, Vec<_>) = files.iter().partition(|f| f.status == '?');
    for file in untracked {
        let path = inside(repo, &file.path)?;
        let removed =
            if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        removed.map_err(|e| format!("couldn't delete {}: {e}", file.path))?;
    }
    let (worktree, others): (Vec<_>, Vec<_>) = tracked.into_iter().partition(|f| f.area == Area::Unstaged);
    let worktree: Vec<&str> = worktree.iter().flat_map(|f| f.pathspec()).collect();
    with_paths(repo, &["restore", "--worktree"], &worktree)?;
    let others: Vec<&str> = others.iter().flat_map(|f| f.pathspec()).collect();
    match has_head(repo) {
        true => with_paths(repo, &["restore", "--staged", "--worktree", "--source=HEAD"], &others),
        // Nothing committed yet: dropping a staged file means forgetting and deleting it.
        false => with_paths(repo, &["rm", "-f", "-r", "-q"], &others),
    }
}

/// `repo/path`, refusing paths that would lead outside the repository.
fn inside(repo: &Path, path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(path);
    if relative.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(format!("refusing a path outside the repository: {path}"));
    }
    Ok(repo.join(relative))
}

/// Exact state of some paths, taken before a discard: worktree bytes (`None` = absent) and
/// the index entries (`git ls-files -s` records, "mode sha stage\tpath").
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    files: Vec<(String, Option<Vec<u8>>)>,
    index: Vec<String>,
}

pub fn snapshot(repo: &Path, files: &[ChangedFile]) -> Result<Snapshot, String> {
    let mut paths = paths(files);
    paths.sort_unstable();
    paths.dedup();
    let mut snapshot = Snapshot::default();
    for path in &paths {
        let full = inside(repo, path)?;
        let bytes = full.is_file().then(|| std::fs::read(&full)).transpose().map_err(|e| e.to_string())?;
        snapshot.files.push((path.to_string(), bytes));
    }
    if !paths.is_empty() {
        let index = git(repo, &[&["ls-files", "-s", "-z", "--"][..], &paths].concat())?;
        snapshot.index = index.split('\0').filter(|e| !e.is_empty()).map(str::to_string).collect();
    }
    Ok(snapshot)
}

/// Puts back what `snapshot` saw: file contents and stage-0 index entries.
pub fn restore(repo: &Path, snapshot: &Snapshot) -> Result<(), String> {
    for (path, bytes) in &snapshot.files {
        let full = inside(repo, path)?;
        match bytes {
            Some(bytes) => {
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&full, bytes).map_err(|e| e.to_string())?;
            }
            None if full.is_file() => std::fs::remove_file(&full).map_err(|e| e.to_string())?,
            None => {}
        }
    }
    let paths: Vec<&str> = snapshot.files.iter().map(|(p, _)| p.as_str()).collect();
    with_paths(repo, &["update-index", "--force-remove"], &paths)?;
    for entry in &snapshot.index {
        let Some((meta, path)) = entry.split_once('\t') else { continue };
        let meta: Vec<&str> = meta.split(' ').collect();
        if let [mode, sha, "0"] = meta[..] {
            git(repo, &["update-index", "--add", "--cacheinfo", &format!("{mode},{sha},{path}")])?;
        }
    }
    Ok(())
}

/// Discards `files` and returns the backup that undoes it.
pub fn discard_with_backup(repo: &Path, files: &[ChangedFile]) -> Result<Snapshot, String> {
    let backup = snapshot(repo, files)?;
    discard(repo, files)?;
    Ok(backup)
}
