//! Attaching files to a chat other than by dropping them on its pane: picked in a dialog, or from
//! the file tree. Either way their paths go into the prompt as a drop puts them there.

use std::path::PathBuf;

use uuid::Uuid;

use crate::app::{Job, RepodeckApp};
use crate::ui::toast;

impl RepodeckApp {
    /// Asks which files to attach. The dialog hangs from the window rather than stopping it, so
    /// agents behind it keep running and reporting.
    pub(crate) fn pick_attachments(&mut self) {
        let Some(pane) = self.chat_pane() else { return self.no_chat() };
        let picking = rfd::AsyncFileDialog::new().set_title("Attach files").pick_files();
        self.spawn_job("pick-attachments", move || {
            let picked = pollster::block_on(picking).unwrap_or_default();
            let paths: Vec<PathBuf> = picked.iter().map(|file| file.path().to_path_buf()).collect();
            Box::new(move |app: &mut RepodeckApp| match paths.is_empty() {
                true => app.keep_typing(),
                false => app.attach_to(pane, &paths),
            }) as Job
        });
    }

    pub(crate) fn attach(&mut self, path: PathBuf) {
        match self.chat_pane() {
            Some(pane) => self.attach_to(pane, &[path]),
            None => self.no_chat(),
        }
    }

    /// Puts `paths` in the prompt of `pane` and the keyboard there, to go on writing it.
    fn attach_to(&mut self, pane: Uuid, paths: &[PathBuf]) {
        let Some(session) = self.pool.get_mut(pane) else { return self.no_chat() };
        session.paste_files(paths, &self.ctx);
        if self.visible_panes().contains(&pane) {
            self.pending_focus = Some(pane);
        } else {
            self.focus_pane(pane);
        }
    }

    /// The pane files are attached in: the one in use when an agent runs there, else the agent
    /// last active in the repo, else the one in use, for a program that isn't known as an agent.
    fn chat_pane(&self) -> Option<Uuid> {
        let running = |pane: Uuid| self.pool.get(pane).filter(|session| !session.exited);
        let agent = |pane: &Uuid| running(*pane).is_some_and(|session| session.is_agent());
        let in_use = self.terminal_pane(&self.ctx).filter(|pane| running(*pane).is_some());
        let repo = self.state.selected_repo.and_then(|id| self.state.repo(id))?;
        let latest = || {
            let panes = repo.tabs.iter().flat_map(|t| t.panes.iter().map(move |p| (t.last_active, p.id)));
            panes.filter(|(_, pane)| agent(pane)).max_by_key(|(at, _)| *at).map(|(_, pane)| pane)
        };
        in_use.filter(agent).or_else(latest).or(in_use)
    }

    fn no_chat(&self) {
        toast::info(&self.ctx, "Nothing attached: this repo has no agent running");
    }
}
