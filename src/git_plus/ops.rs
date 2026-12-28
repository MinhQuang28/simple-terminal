//! Every change the Git view makes, as one value the app runs on a background thread: what to
//! do, then what to tell the user, what undoes it, and what went wrong.

use std::path::{Path, PathBuf};

use super::branches::{self, Strategy};
use super::commit::{self, Draft};
use super::commit_actions::{self, ResetMode};
use super::conflict::{self, Operation};
use super::explain::{self, Explained};
use super::history::Commit;
use super::patch;
use super::stage::{self, Snapshot};
use super::working_tree::ChangedFile;
use crate::git_sync::Sync;

#[derive(Clone, Debug)]
pub enum GitOp {
    Stage(Vec<ChangedFile>),
    Unstage(Vec<ChangedFile>),
    StageAll,
    UnstageAll,
    /// Discards the files, keeping a backup for Undo.
    Discard(Vec<ChangedFile>),
    /// A hunk or lines of `file`: staged or unstaged (`cached`), or discarded from the worktree
    /// (not `cached`, backed up for Undo).
    Patch {
        file: ChangedFile,
        patch: String,
        cached: bool,
        reverse: bool,
    },
    /// Commits, then runs `push` when given (Commit & Push).
    Commit {
        draft: Draft,
        push: Option<Sync>,
    },
    UndoCommit,
    Restore(Snapshot),
    UseSide {
        file: ChangedFile,
        ours: bool,
    },
    MarkResolved(ChangedFile),
    Continue(Operation),
    Abort(Operation),
    Sync(Sync),
    RemoveLock(PathBuf),
    Revert(Commit),
    Reset {
        hash: String,
        mode: ResetMode,
    },
    CheckoutCommit(String),
    CreateBranch {
        name: String,
        at: String,
    },
    CreateTag {
        name: String,
        at: String,
    },
    CherryPick {
        hash: String,
        onto: String,
    },
    /// Brings `branch` into the current branch, once that is up to `catch_up` when given;
    /// conflicts stop it for the Conflicts section.
    Merge {
        branch: String,
        into: String,
        strategy: Strategy,
        catch_up: Option<String>,
    },
    /// Checks out a remote-only branch as a local one tracking it.
    Track(String),
}

#[derive(Debug, Default)]
pub struct Outcome {
    /// For the toast, e.g. "Committed to main".
    pub message: Option<String>,
    /// What the Undo button offers: its label and the op that takes this one back.
    pub undo: Option<(String, GitOp)>,
    pub error: Option<Explained>,
    /// A commit went through, so the draft can be cleared.
    pub committed: bool,
}

/// `message` for the toast when `result` worked, the explained error when not.
fn said(result: Result<(), String>, message: String, title: &str) -> Outcome {
    match result {
        Ok(()) => Outcome { message: Some(message), ..Outcome::default() },
        Err(err) => Outcome { error: Some(explain::explain(title, &err)), ..Outcome::default() },
    }
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

pub fn run(repo: &Path, op: GitOp) -> Outcome {
    let failed = |title: &str, err: String| Outcome {
        error: Some(explain::explain(title, &err)),
        ..Outcome::default()
    };
    let quiet = |result: Result<(), String>, title: &str| match result {
        Ok(()) => Outcome::default(),
        Err(err) => failed(title, err),
    };
    match op {
        GitOp::Stage(list) => quiet(stage::stage(repo, &list), "Couldn't stage"),
        GitOp::Unstage(list) => quiet(stage::unstage(repo, &list), "Couldn't unstage"),
        GitOp::StageAll => quiet(stage::stage_all(repo), "Couldn't stage"),
        GitOp::UnstageAll => quiet(stage::unstage_all(repo), "Couldn't unstage"),
        GitOp::Discard(list) => match stage::discard_with_backup(repo, &list) {
            Ok(backup) => Outcome {
                message: Some(format!("Discarded {}", files(list.len()))),
                undo: Some(("Undo".into(), GitOp::Restore(backup))),
                ..Outcome::default()
            },
            Err(err) => failed("Couldn't discard", err),
        },
        GitOp::Patch { file, patch, cached, reverse } => {
            let backup = if cached { None } else { stage::snapshot(repo, std::slice::from_ref(&file)).ok() };
            match patch::apply(repo, &patch, cached, reverse) {
                Ok(()) => {
                    Outcome { undo: backup.map(|b| ("Undo".into(), GitOp::Restore(b))), ..Outcome::default() }
                }
                Err(err) => failed(
                    if cached { "Couldn't stage the lines" } else { "Couldn't discard the lines" },
                    err,
                ),
            }
        }
        GitOp::Commit { draft, push } => {
            let amend = draft.amend;
            let summary = match commit::commit(repo, &draft) {
                Ok(summary) => summary,
                Err(err) => return failed("Couldn't commit", err),
            };
            let mut outcome = Outcome {
                message: Some(if amend {
                    format!("Amended {summary}")
                } else {
                    format!("Committed {summary}")
                }),
                undo: (!amend).then(|| ("Undo".into(), GitOp::UndoCommit)),
                committed: true,
                ..Outcome::default()
            };
            if let Some(sync) = push {
                match sync.run(repo) {
                    Ok(()) => {
                        outcome.message = Some(format!(
                            "{} and {}",
                            outcome.message.unwrap_or_default(),
                            sync.done().to_lowercase()
                        ))
                    }
                    Err(err) => {
                        outcome.error =
                            Some(explain::explain(&format!("Committed, but couldn't {}", sync.verb()), &err))
                    }
                }
            }
            outcome
        }
        GitOp::UndoCommit => match commit::undo_last_commit(repo) {
            Ok(()) => Outcome {
                message: Some("Undid the last commit; its changes are staged".into()),
                ..Outcome::default()
            },
            Err(err) => failed("Couldn't undo the commit", err),
        },
        GitOp::Restore(backup) => match stage::restore(repo, &backup) {
            Ok(()) => {
                Outcome { message: Some("Restored the discarded changes".into()), ..Outcome::default() }
            }
            Err(err) => failed("Couldn't restore", err),
        },
        GitOp::UseSide { file, ours } => quiet(conflict::use_side(repo, &file, ours), "Couldn't resolve"),
        GitOp::MarkResolved(file) => quiet(conflict::mark_resolved(repo, &file), "Couldn't mark resolved"),
        GitOp::Continue(operation) => match conflict::continue_op(repo, operation) {
            Ok(()) => {
                Outcome { message: Some(format!("Finished the {}", operation.noun())), ..Outcome::default() }
            }
            Err(err) => failed(&format!("Couldn't continue the {}", operation.noun()), err),
        },
        GitOp::Abort(operation) => match conflict::abort(repo, operation) {
            Ok(()) => {
                Outcome { message: Some(format!("Aborted the {}", operation.noun())), ..Outcome::default() }
            }
            Err(err) => failed(&format!("Couldn't abort the {}", operation.noun()), err),
        },
        GitOp::Sync(sync) => match sync.run(repo) {
            Ok(()) => Outcome { message: Some(sync.done().into()), ..Outcome::default() },
            Err(err) => failed(&format!("Couldn't {}", sync.verb()), err),
        },
        GitOp::RemoveLock(lock) => match explain::remove_lock(repo, &lock) {
            Ok(()) => Outcome { message: Some("Removed the lock file".into()), ..Outcome::default() },
            Err(err) => failed("Couldn't remove the lock file", err),
        },
        GitOp::Revert(target) => said(
            commit_actions::revert(repo, &target),
            format!("Reverted {}", target.short),
            "Couldn't revert",
        ),
        GitOp::Reset { hash, mode } => {
            let short = &hash[..hash.len().min(7)];
            said(commit_actions::reset(repo, &hash, mode), format!("Reset to {short}"), "Couldn't reset")
        }
        GitOp::CheckoutCommit(hash) => {
            let short = &hash[..hash.len().min(7)];
            said(commit_actions::checkout(repo, &hash), format!("Checked out {short}"), "Couldn't check out")
        }
        GitOp::CreateBranch { name, at } => said(
            commit_actions::create_branch(repo, &name, &at),
            format!("Created and switched to {name}"),
            "Couldn't create the branch",
        ),
        GitOp::CreateTag { name, at } => said(
            commit_actions::create_tag(repo, &name, &at),
            format!("Tagged {name}"),
            "Couldn't create the tag",
        ),
        GitOp::CherryPick { hash, onto } => said(
            commit_actions::cherry_pick(repo, &hash, &onto),
            format!("Cherry-picked onto {onto}"),
            "Couldn't cherry-pick",
        ),
        GitOp::Merge { branch, into, strategy, catch_up } => {
            match catch_up.map_or(Ok(()), |remote| branches::catch_up(repo, &remote)) {
                Ok(()) => merge(repo, &branch, &into, strategy),
                Err(err) => failed(&format!("Couldn't pull {into} before merging"), err),
            }
        }
        GitOp::Track(remote) => said(
            branches::track(repo, &remote),
            format!("Switched to {}", branches::local_name(&remote)),
            "Couldn't check out the branch",
        ),
    }
}

/// A merge that stops on conflicts isn't a failure: the Conflicts section takes it from there.
fn merge(repo: &Path, branch: &str, into: &str, strategy: Strategy) -> Outcome {
    let done = match strategy {
        Strategy::Merge => format!("Merged {branch} into {into}"),
        Strategy::Squash => format!("Squashed {branch}; review and commit the staged changes"),
        Strategy::Rebase => format!("Rebased {into} onto {branch}"),
    };
    match branches::merge(repo, branch, strategy) {
        Ok(()) => Outcome { message: Some(done), ..Outcome::default() },
        Err(_) if conflict::in_progress(repo).is_some() => Outcome {
            message: Some(format!("{branch} conflicts with {into}; resolve the files under Conflicts")),
            ..Outcome::default()
        },
        Err(err) => Outcome {
            error: Some(explain::explain(&format!("Couldn't merge {branch}"), &err)),
            ..Outcome::default()
        },
    }
}
