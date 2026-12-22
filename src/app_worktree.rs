use uuid::Uuid;

use crate::app::{Job, RepodeckApp};
use crate::app_open_folder::same_dir;
use crate::claude_history;
use crate::model::PaneKind;
use crate::ui::dialogs::Dialog;
use crate::ui::toast;
use crate::ui::worktree_dialogs::{OpenWorktree, RemoveWorktree};
use crate::worktree::{self, BranchFate};
use crate::worktree_discovery::Found;
use crate::{shell_env, worktree_branch_name};

impl RepodeckApp {
    /// Checks `branch` out in `<repo>-<branch>` next to the main checkout (creating the branch
    /// from the default branch if needed) in the background, then adds it to the same project and
    /// opens a Claude tab there, plus a shell tab running the repo's setup command when it has
    /// one. The repo's Claude Code history is copied over so its conversations can be resumed
    /// there. Without a branch it makes a temporary one, renamed after Claude's first prompt.
    /// With a `task` (from the CLI) Claude starts on it in the background, leaving the view as is,
    /// and reports to the `parent` pane that asked for it. Without one, it opens a `kind` tab, or
    /// none when `kind` is `None`.
    pub(crate) fn create_worktree(
        &mut self,
        repo_id: Uuid,
        branch: Option<&str>,
        task: Option<String>,
        parent: Option<Uuid>,
        kind: Option<PaneKind>,
    ) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        let (source, setup) = (repo.path.clone(), repo.setup_command.clone());
        // A worktree made from a worktree still belongs to the main checkout.
        let owner = repo.worktree_of.unwrap_or(repo_id);
        let temp = branch.is_none();
        let branch = match branch {
            Some(branch) => branch.trim().replace(' ', "-"),
            None => worktree_branch_name::temp_name(),
        };
        let project =
            self.state.projects.iter().find(|p| p.repos.iter().any(|r| r.id == repo_id)).map(|p| p.id);
        self.spawn_job("worktree-add", move || {
            let (main, path) = worktree::place(&source, &branch);
            let result = worktree::add(&main, &path, &branch).map(|mut warnings| {
                if let Err(err) = claude_history::copy_transcripts(&main, &path) {
                    warnings.push(format!("Claude history not copied: {err}"));
                }
                warnings
            });
            Box::new(move |app: &mut RepodeckApp| match result {
                Ok(warnings) => {
                    for warning in warnings {
                        app.report_error("Worktree copy incomplete", warning);
                    }
                    app.state.hidden_worktrees.retain(|hidden| *hidden != path);
                    // Noticed on disk already, it has its row and was announced.
                    let listed = app.state.projects.iter().flat_map(|p| &p.repos).any(|r| r.path == path);
                    let id = app.add_repo_to(project, &path);
                    if let Some(new) = app.state.repo_mut(id) {
                        new.setup_command = setup;
                        new.temp_branch = temp.then(|| branch.clone());
                        new.worktree_of = Some(owner).filter(|o| *o != id);
                    }
                    if !listed {
                        app.reveal_worktree(id);
                    }
                    app.start_setup(id);
                    match task {
                        Some(task) => _ = app.start_task(id, task, None, parent),
                        None => {
                            if let Some(kind) = kind {
                                app.new_tab(id, kind, None);
                            }
                        }
                    }
                    app.dirty = true;
                }
                Err(err) => app.report_error(&format!("Worktree {branch} not created"), err),
            }) as Job
        });
    }

    /// Renames the worktree's temporary branch after the task `prompt` describes, unless it has
    /// been switched away from meanwhile; the folder keeps its name, since Claude runs in it.
    pub(crate) fn name_worktree_branch(&mut self, repo_id: Uuid, temp: String, prompt: String) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        let path = repo.path.clone();
        let env = shell_env::get(&shell_env::program(&self.state.settings.shell)).cloned();
        self.spawn_job("worktree-name", move || {
            let result = match worktree::current_branch(&path) {
                Some(current) if current == temp => {
                    worktree_branch_name::for_prompt(&path, &prompt, env.as_ref())
                        .ok_or_else(|| "no usable name".to_string())
                        .and_then(|name| worktree::rename_branch(&path, &temp, &name).map(|_| name))
                }
                _ => return Box::new(|_: &mut RepodeckApp| {}) as Job,
            };
            Box::new(move |app: &mut RepodeckApp| match result {
                Ok(name) => log::info!("Worktree branch {temp} renamed to {name}"),
                Err(err) => app.report_error(&format!("Branch {temp} kept its name"), err),
            }) as Job
        });
    }

    /// Asks before removing the worktree, saying what would be lost with it.
    pub(crate) fn open_remove_worktree(&mut self, repo_id: Uuid) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        // Read now rather than from the watcher, whose snapshot may trail the last edit.
        let status = crate::git_status::read_status(&repo.path);
        let branch = worktree::current_branch(&repo.path).unwrap_or_default();
        self.dialog = Some(Dialog::RemoveWorktree(RemoveWorktree {
            repo: repo_id,
            name: repo.name.clone(),
            branch,
            changes: status.map_or(0, |s| s.files.len()),
            stray_commits: worktree::stray_commits(&repo.path),
            delete_branch: false,
        }));
    }

    /// Lists every checkout of the repo, to open one made elsewhere or closed earlier.
    pub(crate) fn open_worktree_list(&mut self, repo_id: Uuid) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        let checkouts = worktree::list(&repo.path);
        if checkouts.is_empty() {
            crate::ui::toast::error(&self.ctx, format!("{} is not a git repository", repo.name));
            return;
        }
        let repo_name = checkouts[0].path.file_name().map(|n| n.to_string_lossy().into_owned());
        self.dialog = Some(Dialog::OpenWorktree(OpenWorktree {
            repo: repo_id,
            repo_name: repo_name.unwrap_or_else(|| repo.name.clone()),
            checkouts,
            open: self.state.projects.iter().flat_map(|p| &p.repos).map(|r| r.path.clone()).collect(),
            filter: String::new(),
            selected: 0,
        }));
    }

    /// Selects the checkout at `path`, first adding it to the sidebar when it isn't there yet.
    pub(crate) fn open_worktree(&mut self, from: Uuid, path: &std::path::Path) {
        let id = self.list_worktree(from, path);
        self.state.selected_repo = Some(id);
        self.focus_active_pane();
    }

    /// Shows a worktree made outside the app (by `git worktree add`, an agent's own tool or before
    /// the app started) under its repo, leaving the view as is. One the user took out of the
    /// sidebar stays out until it is made anew.
    pub(crate) fn adopt_worktree(&mut self, found: &Found) {
        if found.new {
            self.state.hidden_worktrees.retain(|path| *path != found.path);
        }
        let repos = || self.state.projects.iter().flat_map(|p| &p.repos);
        if self.state.hidden_worktrees.contains(&found.path) || repos().any(|r| same_dir(&r.path, &found.path)) {
            return;
        }
        let Some(from) = repos().find(|r| r.path == found.repo).map(|r| r.id) else { return };
        let id = self.list_worktree(from, &found.path);
        if found.new {
            self.reveal_worktree(id);
        }
    }

    /// Makes sure the row of the worktree just made is on screen, unfolding what it is in, and
    /// says so.
    fn reveal_worktree(&mut self, id: Uuid) {
        let Some(worktree) = self.state.repo(id) else { return };
        let (name, owner) = (worktree.name.clone(), worktree.worktree_of);
        let project = self.state.projects.iter_mut().find(|p| p.repos.iter().any(|r| r.id == id));
        project.into_iter().for_each(|p| p.collapsed = false);
        let owner = owner.and_then(|owner| self.state.repo_mut(owner));
        let under = owner.map(|repo| {
            repo.tabs_collapsed = false;
            format!(" under {}", repo.name)
        });
        toast::info(&self.ctx, format!("New worktree {name}, in the sidebar{}", under.unwrap_or_default()));
        self.dirty = true;
    }

    /// The sidebar's repo for the checkout at `path`, added to `from`'s project (nested under the
    /// main checkout, with the same setup command) when it isn't there yet.
    pub(crate) fn list_worktree(&mut self, from: Uuid, path: &std::path::Path) -> Uuid {
        self.state.hidden_worktrees.retain(|hidden| hidden != path);
        let known = self.state.projects.iter().flat_map(|p| &p.repos).find(|r| r.path == path).map(|r| r.id);
        known.unwrap_or_else(|| {
            let project =
                self.state.projects.iter().find(|p| p.repos.iter().any(|r| r.id == from)).map(|p| p.id);
            let source = self.state.repo(from);
            let owner = source.map(|r| r.worktree_of.unwrap_or(from));
            let setup = source.map(|r| r.setup_command.clone()).unwrap_or_default();
            let id = self.add_repo_to(project, path);
            if let Some(new) = self.state.repo_mut(id) {
                new.setup_command = setup;
                new.worktree_of = owner.filter(|o| *o != id && worktree::is_worktree(path));
            }
            self.dirty = true;
            id
        })
    }

    /// Deletes the worktree (and optionally its merged branch) in the background; on success
    /// drops it from its project and closes its tabs.
    pub(crate) fn remove_worktree(&mut self, repo_id: Uuid, branch_fate: BranchFate, force: bool) {
        let Some(repo) = self.state.repo(repo_id) else { return };
        let (path, name) = (repo.path.clone(), repo.name.clone());
        let Some(main) = worktree::main_repo(&path) else {
            self.report_error("Not a linked worktree", path.display().to_string());
            return;
        };
        self.spawn_job("worktree-remove", move || {
            let result = worktree::remove(&main, &path, branch_fate, force);
            Box::new(move |app: &mut RepodeckApp| {
                if let Err(err) = &result {
                    app.report_error(&format!("Removing worktree {name}"), err.clone());
                }
                // A kept branch still means the folder is gone.
                if result.is_ok() || result.as_ref().is_err_and(|e| e.starts_with("worktree removed")) {
                    app.forget_worktree(repo_id, &main);
                    app.focus_active_pane();
                }
            }) as Job
        });
    }

    /// Drops the row of a worktree whose folder was removed outside the app, closing its idle
    /// tabs. One with an agent or a running command stays until that is over.
    pub(crate) fn drop_removed_worktree(&mut self, path: &std::path::Path) {
        let row = self.state.projects.iter().flat_map(|p| &p.repos).find(|r| r.path == path);
        let Some((id, Some(owner))) = row.map(|r| (r.id, r.worktree_of)) else { return };
        let mut panes = row.into_iter().flat_map(|r| &r.tabs).flat_map(|t| &t.panes);
        if panes.any(|p| self.pool.get(p.id).is_some_and(|s| s.is_agent() || s.is_busy())) {
            return;
        }
        let main = self.state.repo(owner).map(|r| r.path.clone()).unwrap_or_default();
        let was_selected = self.state.selected_repo == Some(id);
        self.forget_worktree(id, &main);
        if was_selected {
            self.focus_active_pane();
        }
    }

    fn forget_worktree(&mut self, repo_id: Uuid, main: &std::path::Path) {
        for project in &mut self.state.projects {
            project.repos.retain(|r| r.id != repo_id);
        }
        if self.state.selected_repo == Some(repo_id) {
            self.state.selected_repo =
                self.state.projects.iter().flat_map(|p| &p.repos).find(|r| r.path == main).map(|r| r.id);
        }
        self.after_structure_change();
        self.dirty = true;
    }
}
