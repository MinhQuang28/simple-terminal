use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use ignore::gitignore::Gitignore;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::git_ignore;
use crate::git_status::{GitStatus, read_status};
use crate::window_activity;
use crate::worktree;
use crate::worktree_discovery::{self, Discovery, Found};

/// Bursts of file events (a build, a checkout) collapse into one status run.
const DEBOUNCE: Duration = Duration::from_millis(500);
/// A repo is never re-checked more often than this, however busy its working tree is.
const MIN_INTERVAL: Duration = Duration::from_secs(2);
/// Safety net for changes the watcher can't see (network mounts, dropped events).
const FALLBACK_INTERVAL: Duration = Duration::from_secs(60);
/// How long [`StatusChecker::check`] waits for a worker busy with other repos.
const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

enum Msg {
    Paths(Vec<PathBuf>),
    Changed(Vec<PathBuf>),
    /// Re-read this repo at once, then answer.
    Check(PathBuf, Sender<()>),
    /// The window came back to the front: run the fallback check if it came due meanwhile.
    Wake,
}

#[derive(Default)]
struct Shared {
    statuses: HashMap<PathBuf, Arc<GitStatus>>,
    /// Worktrees found since they were last taken.
    discovered: Vec<Found>,
    /// Watched folders that were gone at the last check and not taken since.
    gone: Vec<PathBuf>,
}

/// Keeps `git status` of the watched repos up to date from file-system events, falling back to
/// a slow poll. Statuses are shared so reading one each frame doesn't copy its file list.
pub struct GitWatcher {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Msg>,
    paths: Mutex<Vec<PathBuf>>,
}

impl GitWatcher {
    pub fn spawn(ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        let worker = Worker { shared: shared.clone(), ctx, rx, tx: tx.clone(), generation: Cell::new(0) };
        thread::Builder::new()
            .name("git-status".into())
            .spawn(move || worker.run())
            .expect("failed to spawn git status thread");
        Self { shared, tx, paths: Mutex::default() }
    }

    pub fn set_paths(&self, paths: Vec<PathBuf>) {
        let Ok(mut current) = self.paths.lock() else { return };
        if *current != paths {
            if let Ok(mut shared) = self.shared.lock() {
                shared.statuses.retain(|p, _| paths.contains(p));
            }
            let _ = self.tx.send(Msg::Paths(paths.clone()));
            *current = paths;
        }
    }

    pub fn wake(&self) {
        let _ = self.tx.send(Msg::Wake);
    }

    /// A handle for background jobs that change a repo and need its new status right after.
    pub fn checker(&self) -> StatusChecker {
        StatusChecker(self.tx.clone())
    }

    pub fn status(&self, path: &Path) -> Option<Arc<GitStatus>> {
        self.shared.lock().ok()?.statuses.get(path).cloned()
    }

    /// The status of the checkout `folder` is in, if that one is watched. A checkout inside a watched
    /// repo (a submodule, a worktree) has a branch of its own, so it never gets that repo's.
    pub fn status_around(&self, folder: &Path) -> Option<Arc<GitStatus>> {
        let watched = |dir: &&Path| self.status(dir).is_some();
        self.status(folder.ancestors().find(|dir| watched(dir) || dir.join(".git").exists())?)
    }

    /// Worktrees of watched repos that were made outside the app, each reported once.
    pub fn take_discovered(&self) -> Vec<Found> {
        self.shared.lock().map(|mut s| std::mem::take(&mut s.discovered)).unwrap_or_default()
    }

    /// Watched folders that no longer exist, reported again at each check while they stay watched.
    pub fn take_gone(&self) -> Vec<PathBuf> {
        self.shared.lock().map(|mut s| std::mem::take(&mut s.gone)).unwrap_or_default()
    }
}

pub struct StatusChecker(Sender<Msg>);

impl StatusChecker {
    /// Re-reads the status of `repo` without the watcher's debounce, and returns once it is in.
    /// Blocks on git, so never call it from the UI thread.
    pub fn check(&self, repo: &Path) {
        let (done, finished) = mpsc::channel();
        if self.0.send(Msg::Check(repo.to_path_buf(), done)).is_ok() {
            let _ = finished.recv_timeout(CHECK_TIMEOUT);
        }
    }
}

struct Worker {
    shared: Arc<Mutex<Shared>>,
    ctx: egui::Context,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    generation: Cell<u64>,
}

impl Worker {
    fn run(self) {
        let mut watcher = self.watcher();
        let mut repos: Vec<PathBuf> = Vec::new();
        let mut rules: HashMap<PathBuf, Option<Gitignore>> = HashMap::new();
        let mut checked: HashMap<PathBuf, Instant> = HashMap::new();
        let mut dirty: HashSet<PathBuf> = HashSet::new();
        // Repos whose `.git` changed, so their merged state is worth recomputing.
        let mut refs_changed: HashSet<PathBuf> = HashSet::new();
        // Repos whose set of worktrees may have changed.
        let mut links_changed: HashSet<PathBuf> = HashSet::new();
        let mut discovery = Discovery::default();
        let mut dirty_since: Option<Instant> = None;
        let mut last_full = Instant::now();
        loop {
            let wait = if dirty.is_empty() { FALLBACK_INTERVAL } else { DEBOUNCE };
            let quiet = match self.rx.recv_timeout(wait) {
                Ok(Msg::Paths(paths)) => {
                    rewatch(watcher.as_mut(), &repos, &paths);
                    repos = paths;
                    rules.retain(|p, _| repos.contains(p));
                    for repo in &repos {
                        rules.entry(repo.clone()).or_insert_with(|| git_ignore::rules(repo));
                    }
                    discovery.retain(&repos);
                    dirty.extend(repos.iter().cloned());
                    refs_changed.extend(repos.iter().cloned());
                    links_changed.extend(repos.iter().cloned());
                    false
                }
                Ok(Msg::Changed(paths)) => {
                    for path in paths {
                        let Some(repo) = repo_for(&repos, &path) else { continue };
                        if git_ignore::is_rules_file(&path) {
                            rules.insert(repo.clone(), git_ignore::rules(&repo));
                        }
                        if worktree_discovery::is_link_file(&path) {
                            links_changed.insert(repo.clone());
                        }
                        if inside_git(&path) {
                            refs_changed.insert(repo.clone());
                        } else if git_ignore::is_ignored(rules.get(&repo).and_then(Option::as_ref), &path) {
                            continue;
                        }
                        dirty.insert(repo);
                    }
                    false
                }
                Ok(Msg::Check(path, done)) => {
                    if repos.contains(&path) {
                        if self.refresh(&path, false) {
                            self.ctx.request_repaint();
                        }
                        checked.insert(path, Instant::now());
                    }
                    let _ = done.send(());
                    continue;
                }
                Ok(Msg::Wake) | Err(RecvTimeoutError::Timeout) => true,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if !dirty.is_empty() {
                // A steady stream of events (a build writing files) must not postpone the check
                // forever: the debounce only holds until the minimum interval has passed.
                let since = *dirty_since.get_or_insert_with(Instant::now);
                if !quiet && since.elapsed() < MIN_INTERVAL {
                    continue;
                }
            }
            // The safety net only matters while someone looks; file events still apply meanwhile.
            if last_full.elapsed() >= FALLBACK_INTERVAL && window_activity::is_active() {
                dirty.extend(repos.iter().cloned());
                refs_changed.extend(repos.iter().cloned());
                links_changed.extend(repos.iter().cloned());
                last_full = Instant::now();
            }
            let now = Instant::now();
            let due: Vec<_> = dirty
                .iter()
                .filter(|p| checked.get(*p).is_none_or(|at| now - *at >= MIN_INTERVAL))
                .cloned()
                .collect();
            let mut changed = !due.is_empty() && self.report_gone(&repos);
            for path in due {
                dirty.remove(&path);
                checked.insert(path.clone(), Instant::now());
                changed |= self.refresh(&path, refs_changed.remove(&path));
                if links_changed.remove(&path) {
                    changed |= self.discover(&mut discovery, &path);
                }
            }
            if dirty.is_empty() {
                dirty_since = None;
            }
            if changed {
                self.ctx.request_repaint();
            }
        }
    }

    /// Re-reads the repo's status; `merged` is recomputed only when HEAD moved or `.git`
    /// changed (`recheck_merged`), as it costs several git runs per linked worktree.
    fn refresh(&self, path: &Path, recheck_merged: bool) -> bool {
        let Some(mut status) = read_status(path) else { return false };
        let old = self.shared.lock().ok().and_then(|s| s.statuses.get(path).cloned());
        status.merged = match &old {
            Some(old) if !recheck_merged && old.oid == status.oid => old.merged,
            // Only a branch gets merged; a checkout on none sits on a commit that is there already.
            _ => status.branch != "(detached)" && worktree::is_worktree(path) && worktree::is_merged(path),
        };
        let Ok(mut shared) = self.shared.lock() else { return false };
        if let Some(old) = old {
            status.generation = old.generation;
            if *old == status {
                return false;
            }
        }
        self.generation.set(self.generation.get() + 1);
        status.generation = self.generation.get();
        shared.statuses.insert(path.to_path_buf(), Arc::new(status));
        true
    }

    /// Queues the worktrees of `repo` the sidebar may not have yet (see `Discovery::found`). A folder inside a
    /// repository is skipped: its worktrees belong to the checkout around it.
    fn discover(&self, discovery: &mut Discovery, repo: &Path) -> bool {
        let checkouts: Vec<_> = worktree::list(repo).into_iter().map(|c| c.path).collect();
        let root = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
        if !checkouts.contains(&root) {
            return false;
        }
        let found = discovery.found(repo, &root, checkouts);
        let any = !found.is_empty();
        let Ok(mut shared) = self.shared.lock() else { return false };
        shared.discovered.extend(found);
        any
    }

    /// Queues the watched folders that are gone, so a worktree removed outside the app can leave
    /// the sidebar. One that can't be checked (no permission) counts as present.
    fn report_gone(&self, repos: &[PathBuf]) -> bool {
        let gone: Vec<_> = repos.iter().filter(|p| matches!(p.try_exists(), Ok(false))).cloned().collect();
        let Ok(mut shared) = self.shared.lock() else { return false };
        shared.gone = gone;
        !shared.gone.is_empty()
    }

    fn watcher(&self) -> Option<RecommendedWatcher> {
        let tx = self.tx.clone();
        let handler = move |event: notify::Result<Event>| {
            if let Ok(event) = event {
                let paths: Vec<_> = event.paths.into_iter().filter(|p| affects_status(p)).collect();
                if !paths.is_empty() {
                    let _ = tx.send(Msg::Changed(paths));
                }
            }
        };
        match notify::recommended_watcher(handler) {
            Ok(watcher) => Some(watcher),
            Err(err) => {
                log::warn!("File watching unavailable, polling git status instead: {err}");
                None
            }
        }
    }
}

fn rewatch(watcher: Option<&mut RecommendedWatcher>, old: &[PathBuf], new: &[PathBuf]) {
    let Some(watcher) = watcher else { return };
    for path in old.iter().filter(|p| !new.contains(p)) {
        let _ = watcher.unwatch(path);
    }
    for path in new.iter().filter(|p| !old.contains(p)) {
        if let Err(err) = watcher.watch(path, RecursiveMode::Recursive) {
            log::warn!("Cannot watch {}: {err}", path.display());
        }
    }
}

/// Inside `.git`, only the index, HEAD pointers and refs change what `git status` reports;
/// objects, logs and lock files churn constantly without doing so. A new worktree's link file
/// passes too, so the worktree is noticed.
fn affects_status(path: &Path) -> bool {
    if worktree_discovery::is_link_file(path) {
        return true;
    }
    let mut inside_git = false;
    for part in path.components().map(|c| c.as_os_str()) {
        if inside_git {
            return matches!(part.to_str(), Some("index" | "HEAD" | "ORIG_HEAD" | "packed-refs" | "refs"));
        }
        inside_git = part == ".git";
    }
    !path.extension().is_some_and(|e| e == "lock")
}

fn inside_git(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == ".git")
}

/// The longest watched root containing `path`, so nested repos map to the inner one.
fn repo_for(repos: &[PathBuf], path: &Path) -> Option<PathBuf> {
    repos.iter().filter(|r| path.starts_with(r)).max_by_key(|r| r.as_os_str().len()).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_git_internals_that_do_not_change_status() {
        assert!(affects_status(Path::new("/r/src/main.rs")));
        assert!(affects_status(Path::new("/r/.git/index")));
        assert!(affects_status(Path::new("/r/.git/refs/heads/main")));
        assert!(!affects_status(Path::new("/r/.git/objects/ab/cd")));
        assert!(!affects_status(Path::new("/r/.git/index.lock")));
        assert!(!affects_status(Path::new("/r/.git/logs/HEAD")));
    }

    #[test]
    fn maps_paths_to_the_innermost_repo() {
        let repos = [PathBuf::from("/a"), PathBuf::from("/a/b")];
        assert_eq!(repo_for(&repos, Path::new("/a/b/c.rs")), Some(PathBuf::from("/a/b")));
        assert_eq!(repo_for(&repos, Path::new("/a/x.rs")), Some(PathBuf::from("/a")));
        assert_eq!(repo_for(&repos, Path::new("/z")), None);
    }

    #[test]
    fn a_check_has_the_new_branch_in_when_it_returns() {
        let root = std::env::temp_dir().join(format!("repodeck-check-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&root).args(args).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        let watcher = GitWatcher::spawn(egui::Context::default());
        watcher.set_paths(vec![root.clone()]);
        let branch = || watcher.status(&root).map(|s| s.branch.clone());
        watcher.checker().check(&root);
        assert_eq!(branch().as_deref(), Some("main"));
        // Well inside the minimum interval, which holds back checks that file events ask for.
        git(&["symbolic-ref", "HEAD", "refs/heads/feature"]);
        watcher.checker().check(&root);
        assert_eq!(branch().as_deref(), Some("feature"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_has_the_status_of_its_own_checkout() {
        let root = std::env::temp_dir().join(format!("repodeck-around-{}", uuid::Uuid::new_v4()));
        let (outer, inner) = (root.join("outer"), root.join("outer/inner"));
        for (repo, branch) in [(&outer, "main"), (&inner, "develop")] {
            std::fs::create_dir_all(repo.join("src")).unwrap();
            let mut git = std::process::Command::new("git");
            assert!(git.arg("-C").arg(repo).args(["init", "-q", "-b", branch]).status().unwrap().success());
        }
        let watcher = GitWatcher::spawn(egui::Context::default());
        let branch = |folder: &Path| watcher.status_around(folder).map(|s| s.branch.clone());
        watcher.set_paths(vec![outer.clone()]);
        watcher.checker().check(&outer);
        assert_eq!(branch(&outer.join("src")).as_deref(), Some("main"));
        assert_eq!(branch(&inner.join("src")), None, "not the branch of the repo around it");
        watcher.set_paths(vec![outer.clone(), inner.clone()]);
        watcher.checker().check(&inner);
        assert_eq!(branch(&inner.join("src")).as_deref(), Some("develop"));
        assert_eq!(branch(&root), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reports_a_worktree_made_outside_the_app() {
        let root = std::env::temp_dir().join(format!("repodeck-watch-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let (main, old, new) = (root.join("main"), root.join("old"), root.join("new"));
        std::fs::create_dir_all(&main).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&main).args(args).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        git(&[
            "-c",
            "user.email=t@example.com",
            "-c",
            "user.name=T",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ]);
        git(&["worktree", "add", "-q", "-b", "old", old.to_str().unwrap()]);

        let watcher = GitWatcher::spawn(egui::Context::default());
        watcher.set_paths(vec![main.clone()]);
        let until = |done: &dyn Fn() -> bool| {
            let deadline = Instant::now() + Duration::from_secs(15);
            while !done() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(50));
            }
        };
        let found = std::cell::RefCell::new(Vec::new());
        let next = || {
            until(&|| {
                found.borrow_mut().extend(watcher.take_discovered());
                !found.borrow().is_empty()
            });
            found.take()
        };
        assert_eq!(next(), [Found { repo: main.clone(), path: old, new: false }], "made before");
        git(&["worktree", "add", "-q", "--detach", new.to_str().unwrap()]);
        assert_eq!(next(), [Found { repo: main.clone(), path: new, new: true }]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reports_a_watched_folder_that_was_removed() {
        let root = std::env::temp_dir().join(format!("repodeck-gone-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        // File events name the real path (`/private/var/…`), which the watched one has to match.
        let root = root.canonicalize().unwrap();
        let (kept, removed) = (root.join("kept"), root.join("removed"));
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::create_dir_all(&removed).unwrap();
        std::fs::write(removed.join("file.txt"), "x").unwrap();

        let watcher = GitWatcher::spawn(egui::Context::default());
        watcher.set_paths(vec![kept.clone(), removed.clone()]);
        // Past the first check, which finds both folders.
        thread::sleep(MIN_INTERVAL + Duration::from_millis(500));
        assert!(watcher.take_gone().is_empty());
        std::fs::remove_dir_all(&removed).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut gone = Vec::new();
        while gone.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
            gone = watcher.take_gone();
        }
        assert_eq!(gone, [removed]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
