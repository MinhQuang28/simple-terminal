use std::path::{Path, PathBuf};
use std::process::Command;

use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::finder_service::FolderRequest;
use crate::model::{Project, Repo};

/// Project that collects folders opened from Finder that aren't part of any project yet.
const FINDER_PROJECT: &str = "Finder";

impl RepodeckApp {
    /// Opens a new tab at `path`, inside the repo that contains it or a newly added one; returns
    /// the tab's pane.
    pub(crate) fn open_folder(&mut self, request: FolderRequest) -> Option<Uuid> {
        self.open_folder_tab(request, true)
    }

    /// Like [`Self::open_folder`]; with `select` false the tab opens without switching to it, for
    /// work an agent starts on the side.
    pub(crate) fn open_folder_tab(&mut self, request: FolderRequest, select: bool) -> Option<Uuid> {
        let FolderRequest { path, kind } = request;
        if !path.is_dir() {
            log::warn!("Ignoring Services request for non-folder {}", path.display());
            return None;
        }
        let repo_id = self.repo_for(&path);
        let at_root = self.state.repo(repo_id).is_some_and(|r| r.path == path);
        let cwd = (!at_root).then_some(path);
        let pane = if select { self.new_tab(repo_id, kind, cwd) } else { self.add_tab(repo_id, kind, cwd) };
        self.dirty = true;
        pane
    }

    /// Adds folders dropped from Finder as repos and selects the first; a repo without tabs gets a
    /// shell. Files are ignored.
    pub(crate) fn add_dropped_repos(&mut self, project: Option<Uuid>, paths: &[PathBuf]) {
        let mut first = None;
        for path in paths.iter().filter(|p| p.is_dir()) {
            let id = self.add_repo_to(project, path);
            first.get_or_insert(id);
        }
        let Some(repo_id) = first else { return };
        self.state.selected_repo = Some(repo_id);
        if self.state.repo(repo_id).is_some_and(|r| r.tabs.is_empty()) {
            self.new_tab(repo_id, self.state.settings.repo_opens, None);
        }
        self.focus_active_pane();
        self.dirty = true;
    }

    /// The innermost known repo whose directory contains `path`.
    pub(crate) fn repo_containing(&self, path: &Path) -> Option<Uuid> {
        self.state
            .projects
            .iter()
            .flat_map(|p| &p.repos)
            .filter(|r| path.starts_with(&r.path))
            .max_by_key(|r| r.path.components().count())
            .map(|r| r.id)
    }

    /// The repo to open `path` in: the innermost known one holding it, unless `path` lies in a
    /// git repository nested below that one, which is added beside it as a repo of its own.
    pub(crate) fn repo_for(&mut self, path: &Path) -> Uuid {
        let Some(holder) = self.repo_containing(path) else { return self.add_repo_to(None, path) };
        let holder_path = self.state.repo(holder).map(|r| r.path.clone()).unwrap_or_default();
        match git_root(path).filter(|root| nested_below(root, &holder_path)) {
            Some(root) => {
                let project =
                    self.state.projects.iter().find(|p| p.repos.iter().any(|r| r.id == holder)).map(|p| p.id);
                self.insert_repo(project, root)
            }
            None => holder,
        }
    }

    /// Adds the git root of `path` to `project`; `path` itself when it has none, or when that
    /// root is already open, so a folder inside an open repo can be added too. Returns the repo,
    /// which may already have existed there.
    pub(crate) fn add_repo_to(&mut self, project: Option<Uuid>, path: &Path) -> Uuid {
        let open = |root: &Path| self.state.projects.iter().flat_map(|p| &p.repos).any(|r| r.path == root);
        let root = match git_root(path) {
            Some(root) if open(&root) && !same_dir(path, &root) => path.to_path_buf(),
            Some(root) => root,
            None => path.to_path_buf(),
        };
        self.insert_repo(project, root)
    }

    /// Adds `root` to `project`, falling back to the selected repo's project, then the first
    /// project, then a "Finder" project.
    fn insert_repo(&mut self, project: Option<Uuid>, root: PathBuf) -> Uuid {
        let selected_project = self
            .state
            .selected_repo
            .and_then(|id| self.state.projects.iter().find(|p| p.repos.iter().any(|r| r.id == id)))
            .map(|p| p.id);
        let target = project.or(selected_project).or_else(|| self.state.projects.first().map(|p| p.id));
        let index = match target.and_then(|id| self.state.projects.iter().position(|p| p.id == id)) {
            Some(index) => index,
            None => {
                self.state.projects.push(Project::new(FINDER_PROJECT.into()));
                self.state.projects.len() - 1
            }
        };
        let project = &mut self.state.projects[index];
        project.collapsed = false;
        if let Some(existing) = project.repos.iter().find(|r| r.path == root) {
            return existing.id;
        }
        let repo = Repo::from_path(root);
        let id = repo.id;
        project.repos.push(repo);
        self.sync_git_paths();
        id
    }
}

/// Whether both name one directory; git reports its root with symlinks resolved.
pub(crate) fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

/// Whether the git root `root` lies strictly inside `holder`.
fn nested_below(root: &Path, holder: &Path) -> bool {
    let holder = holder.canonicalize().unwrap_or_else(|_| holder.to_path_buf());
    root != holder && root.starts_with(&holder)
}

fn git_root(path: &Path) -> Option<PathBuf> {
    let output = Command::new("git").arg("-C").arg(path).args(["rev-parse", "--show-toplevel"]).output();
    match output {
        Ok(out) if out.status.success() => {
            let root = String::from_utf8(out.stdout).ok()?;
            Some(PathBuf::from(root.trim_end()))
        }
        Ok(_) => None,
        Err(err) => {
            log::warn!("Failed to run git in {}: {err}", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_repository_inside_the_holder_is_nested() {
        let holder = Path::new("/code/projects");
        assert!(nested_below(Path::new("/code/projects/app"), holder));
        assert!(!nested_below(holder, holder));
        assert!(!nested_below(Path::new("/code"), holder));
        assert!(!nested_below(Path::new("/code/other"), holder));
    }
}
