//! Fetches the sidebar's repositories every few minutes while Repodeck is in front, so commits
//! only the remote has show up without asking. Only remote-tracking branches move; the watcher
//! sees them do so and updates the counts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::{shell_env, window_activity, worktree};

const INTERVAL: Duration = Duration::from_secs(5 * 60);
/// After a fetch that failed: no network or VPN, or a remote that wants a password.
const RETRY: Duration = Duration::from_secs(15 * 60);
/// How often the worker looks for repositories that are due.
const TICK: Duration = Duration::from_secs(30);
/// How long a fetch gets before it is taken to hang.
const TIMEOUT: Duration = Duration::from_secs(60);

enum Msg {
    Paths(Vec<PathBuf>),
    /// The window came back to the front: fetch what came due meanwhile.
    Wake,
}

pub struct AutoFetch(Sender<Msg>);

impl AutoFetch {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        if let Err(err) = thread::Builder::new().name("auto-fetch".into()).spawn(move || run(&rx)) {
            log::error!("Failed to start fetching in the background: {err}");
        }
        Self(tx)
    }

    pub fn set_paths(&self, paths: Vec<PathBuf>) {
        let _ = self.0.send(Msg::Paths(paths));
    }

    pub fn wake(&self) {
        let _ = self.0.send(Msg::Wake);
    }
}

fn run(rx: &Receiver<Msg>) {
    let mut repos: Vec<PathBuf> = Vec::new();
    let mut due = Due::default();
    loop {
        match rx.recv_timeout(TICK) {
            Ok(Msg::Paths(paths)) => {
                due.keep(&paths);
                repos = paths;
                continue;
            }
            Ok(Msg::Wake) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        for repo in &repos {
            if !window_activity::is_active() {
                break;
            }
            if !due.is_due(repo, Instant::now()) {
                continue;
            }
            let fetched = fetch(repo);
            if let Err(err) = &fetched {
                log::info!("Fetching {} in the background: {err}", repo.display());
            }
            due.fetched(repo, fetched.is_ok(), Instant::now());
        }
    }
}

/// When each repository is next to be fetched.
#[derive(Default)]
struct Due {
    /// The `.git` folder each path keeps its branches in: a repo's worktrees share one, and so
    /// one fetch. `None` for a folder that isn't in a repository.
    stores: HashMap<PathBuf, Option<PathBuf>>,
    next: HashMap<PathBuf, Instant>,
}

impl Due {
    fn is_due(&mut self, repo: &Path, now: Instant) -> bool {
        let store = self.stores.entry(repo.to_path_buf()).or_insert_with(|| worktree::common_dir(repo));
        store.as_ref().is_some_and(|store| self.next.get(store).is_none_or(|next| *next <= now))
    }

    fn fetched(&mut self, repo: &Path, ok: bool, now: Instant) {
        if let Some(Some(store)) = self.stores.get(repo) {
            self.next.insert(store.clone(), now + if ok { INTERVAL } else { RETRY });
        }
    }

    fn keep(&mut self, repos: &[PathBuf]) {
        // Asked anew for folders that weren't repositories; one may have become one.
        self.stores.retain(|path, store| store.is_some() && repos.contains(path));
    }
}

/// Fetches without a trace beyond the remote-tracking branches: it neither prunes them nor
/// writes `FETCH_HEAD`, which a merge started in a terminal may be about to read, and never asks
/// for a password.
fn fetch(repo: &Path) -> Result<(), String> {
    let mut child = shell_env::with_login_path(&mut Command::new("git"))
        .arg("-C")
        .arg(repo)
        .args([
            "fetch",
            "--quiet",
            "--no-write-fetch-head",
            "--no-auto-maintenance",
            "--no-recurse-submodules",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| err.to_string())?;
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait().map_err(|err| err.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(status.to_string()),
            None if Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("no answer".into());
            }
            None => thread::sleep(Duration::from_millis(100)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git_sync::Sync;

    /// A remote, `work` cloned from it, and `other`, a colleague's clone with a commit pushed
    /// since; all on `main`.
    struct Repos(PathBuf);

    impl Repos {
        fn new() -> Self {
            let repos = Self(std::env::temp_dir().join(format!("repodeck-fetch-{}", uuid::Uuid::new_v4())));
            std::fs::create_dir_all(&repos.0).unwrap();
            repos.git("", &["init", "-q", "--bare", "-b", "main", "remote.git"]);
            for clone in ["other", "work"] {
                repos.git("", &["clone", "-q", "remote.git", clone]);
                repos.git(clone, &["config", "user.email", "t@x"]);
                repos.git(clone, &["config", "user.name", "T"]);
                repos.git(clone, &["config", "commit.gpgsign", "false"]);
                if clone == "other" {
                    repos.commit("other", "first");
                }
            }
            repos.commit("other", "theirs");
            repos
        }

        fn commit(&self, clone: &str, message: &str) {
            self.git(clone, &["commit", "-q", "--allow-empty", "-m", message]);
            if clone == "other" {
                self.git(clone, &["push", "-q", "origin", "HEAD:main"]);
            }
        }

        fn git(&self, dir: &str, args: &[&str]) -> String {
            crate::git_plus::git(&self.0.join(dir), args).unwrap().trim().to_string()
        }

        fn work(&self) -> PathBuf {
            self.0.join("work")
        }
    }

    impl Drop for Repos {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn brings_the_remotes_commits_and_nothing_else() {
        let repos = Repos::new();
        let behind = || crate::git_status::read_status(&repos.work()).unwrap().behind;
        let head = repos.git("work", &["rev-parse", "HEAD"]);
        assert_eq!(behind(), 0, "not known yet");
        fetch(&repos.work()).unwrap();
        assert_eq!(behind(), 1);
        assert_eq!(repos.git("work", &["rev-parse", "HEAD"]), head);
        assert!(!repos.work().join(".git/FETCH_HEAD").exists());
        repos.git("work", &["remote", "set-url", "origin", "/nowhere"]);
        assert!(fetch(&repos.work()).is_err());
    }

    #[test]
    fn a_force_push_still_stops_at_commits_only_a_background_fetch_has_seen() {
        let repos = Repos::new();
        repos.git("work", &["commit", "-q", "--amend", "--allow-empty", "-m", "first, reworded"]);
        fetch(&repos.work()).unwrap();
        assert!(Sync::ForcePush.run(&repos.work()).is_err(), "it would drop \"theirs\"");
        repos.git("work", &["pull", "-q", "--rebase"]);
        repos.git("work", &["commit", "-q", "--amend", "--allow-empty", "-m", "reworded again"]);
        Sync::ForcePush.run(&repos.work()).unwrap();
    }

    #[test]
    fn worktrees_share_a_fetch_and_a_failed_one_waits_longer() {
        let repos = Repos::new();
        repos.git("work", &["worktree", "add", "-q", "../tree"]);
        let (work, tree, start) = (repos.work(), repos.0.join("tree"), Instant::now());
        let mut due = Due::default();
        assert!(due.is_due(&work, start) && due.is_due(&tree, start));
        due.fetched(&work, true, start);
        assert!(!due.is_due(&tree, start), "fetched along with its repository");
        assert!(due.is_due(&tree, start + INTERVAL));
        due.fetched(&tree, false, start);
        assert!(!due.is_due(&work, start + INTERVAL) && due.is_due(&work, start + RETRY));
        assert!(!due.is_due(&repos.0, start), "not a repository");
    }
}
