use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::process::ExitStatus;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{self, Term};
use alacritty_terminal::tty::{self, Shell};
use alacritty_terminal::vte::ansi::{CursorShape as VteCursorShape, CursorStyle};
use anyhow::Result;
use eframe::egui;

use uuid::Uuid;

use alacritty_terminal::grid::Dimensions;

use super::colors;
use super::image_paste::Queued;
use super::image_preview::ImagePreview;
use super::reply_images::ReplyImages;
use super::input::paste_bytes;
use super::osc_notify::{NotifyingPty, Osc};
use super::program_status::ProgramStatus;
pub use super::repaint::{EventProxy, Presence, RepaintGate};
use super::snapshot::Frame;
use crate::agent_events::{self, AgentEvents, AgentStatus};
use crate::claude_status_line::{self, StatusLine};
use crate::model::{AgentRenderer, CursorShape};
use crate::prompt_text;
use crate::shell_env;
use crate::shell_events::ShellEvents;
use crate::shell_integration;
use crate::shell_integration::EXE_VAR;
use crate::socket_api;
use crate::tab_title::{self, task_summary};
use crate::theme::Theme;
use crate::{agent_launch, claude_endpoint, store};

/// Output within this window counts as busy; typed echo within it doesn't.
const BUSY_WINDOW: Duration = Duration::from_millis(1500);
/// How long a finished agent's "Done" stays on a pane the user is looking at.
const DONE_LINGER: Duration = Duration::from_secs(2);

impl EventProxy {
    /// A terminal with no PTY behind it, for tests that drive it with escape sequences.
    #[cfg(test)]
    pub fn test_term(cols: usize, rows: usize) -> Term<EventProxy> {
        let (tx, _rx) = mpsc::channel();
        let proxy = EventProxy {
            tx,
            ctx: egui::Context::default(),
            repaint: Arc::default(),
            presence: Arc::default(),
            shown_title: Arc::default(),
        };
        Term::new(term_config(CursorShape::Block), &TermSize::new(cols, rows), proxy)
    }
}

/// What to run inside a new PTY.
pub enum Launch<'a> {
    LoginShell,
    /// Runs `command` through the user's shell, then drops into an interactive shell.
    Command(&'a str),
    /// Like `Command`, but started from the login environment captured at launch, when it's
    /// ready, instead of sourcing the user's startup files again first.
    Agent(&'a str),
}

pub struct SessionConfig<'a> {
    pub pane: Uuid,
    pub cwd: &'a Path,
    pub launch: Launch<'a>,
    /// Empty means the user's `$SHELL`.
    pub shell: &'a str,
    pub cursor: CursorShape,
    pub scrollback_lines: u32,
    pub theme: &'a Theme,
    pub agent_renderer: AgentRenderer,
    /// Drop the API key variables so Claude signs in with the user's subscription.
    pub agent_hide_api_keys: bool,
}

/// A running PTY child plus the terminal state parsed from its output.
pub struct TerminalSession {
    pub term: Arc<FairMutex<Term<EventProxy>>>,
    sender: EventLoopSender,
    events: Receiver<Event>,
    notifications: Receiver<Osc>,
    /// OSC 9/777 messages read off `notifications`, until taken.
    notes: Vec<String>,
    /// What the program reports through OSC 7501, for agents without hooks.
    program: ProgramStatus,
    presence: Arc<AtomicU8>,
    size: (u16, u16),
    title: Option<String>,
    /// The title the agent's transcript carries, for when it doesn't title the terminal.
    transcript_title: Option<String>,
    /// Title made from the latest finished turn's prompt that named a task.
    prompt_title: Option<String>,
    pub exited: bool,
    /// How the child process ended, once it has.
    pub exit_status: Option<ExitStatus>,
    pub last_output: Instant,
    last_user_input: Instant,
    pub(super) spawned_at: Instant,
    /// When the program last rang the bell, for a brief visual flash.
    pub bell_at: Option<Instant>,
    theme: Theme,
    /// Last captured grid contents; kept so its buffer is reused.
    pub frame: Frame,
    /// UI state of the pane showing this session.
    pub(super) view: super::view::ViewState,
    pub(super) dev_urls: super::dev_urls::DevUrls,
    pub(super) agent: Option<AgentEvents>,
    /// Which agent the pane was started with, for its icon and label.
    agent_kind: Option<agent_launch::Agent>,
    /// The command a terminal pane was started with, until it leaves its shell at a prompt.
    pub(super) started_with: Option<String>,
    status_change: Option<(AgentStatus, String)>,
    /// The agent status last seen and since when, for how long it has been in it.
    status_seen: (Option<AgentStatus>, Instant),
    /// When Escape last reached the agent mid-turn, while its screen is watched for the result.
    pub(super) escape_at: Option<Instant>,
    /// When the user started looking at this pane while its agent reported "Done".
    done_seen_at: Option<Instant>,
    pub(super) shell: Option<ShellEvents>,
    /// The prompt may hold something not sent yet; see `agent_reply`.
    pub(super) draft: bool,
    /// Input waiting on a pasted image that is still being saved.
    pub(super) queued: VecDeque<Queued>,
    /// Thumbnails of images pasted into the prompt being written.
    pub(super) previews: Vec<ImagePreview>,
    /// The images the agent's last reply mentions.
    pub(super) reply_images: ReplyImages,
}

impl TerminalSession {
    pub fn spawn(
        config: SessionConfig<'_>,
        agent: Option<AgentEvents>,
        repaint: Arc<RepaintGate>,
        ctx: &egui::Context,
    ) -> Result<Self> {
        let SessionConfig {
            pane,
            cwd,
            launch,
            shell,
            cursor,
            scrollback_lines,
            theme,
            agent_renderer,
            agent_hide_api_keys,
        } = config;
        let (tx, events) = mpsc::channel();
        let presence = Arc::new(AtomicU8::new(Presence::Visible as u8));
        let proxy = EventProxy {
            tx,
            ctx: ctx.clone(),
            repaint,
            presence: presence.clone(),
            shown_title: Arc::default(),
        };

        let (cols, rows) = (80, 24);
        let config = term::Config { scrolling_history: scrollback_lines as usize, ..term_config(cursor) };
        let term = Term::new(config, &TermSize::new(cols, rows), proxy.clone());
        let term = Arc::new(FairMutex::new(term));

        let shell_program = shell_env::program(shell);
        let captured = match launch {
            Launch::Agent(_) => shell_env::get(&shell_program),
            _ => None,
        };
        let shell = match launch {
            Launch::LoginShell if shell.is_empty() => None,
            Launch::LoginShell => Some(Shell::new(shell_program.clone(), vec!["-l".into()])),
            Launch::Command(command) | Launch::Agent(command) => {
                // Ctrl-C stopping the command (a dev server) would end an interactive shell's
                // whole list, `exec` included, and close the pane; trapped, it only stops the
                // command, whose own handling is the default again. A newline, not `;`, so a
                // trailing `# comment` in the command can't swallow the `exec`.
                let script = format!("trap true INT\n{command}\ntrap - INT\nexec {shell_program} -l");
                let flags: &[&str] = if captured.is_some() { &["-c"] } else { &["-l", "-i", "-c"] };
                let args = flags.iter().map(|f| f.to_string()).chain([script]).collect();
                Some(Shell::new(shell_program.clone(), args))
            }
        };
        let mut env: HashMap<String, String> = captured.cloned().unwrap_or_default();
        env.extend([
            ("TERM".into(), "xterm-256color".into()),
            ("COLORTERM".into(), "truecolor".into()),
            ("TERM_PROGRAM".into(), "Repodeck".into()),
        ]);
        // Lets scripts in the pane run `repodeck notify …` without installing anything.
        if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
            let path = env.get("PATH").cloned().unwrap_or_else(|| std::env::var("PATH").unwrap_or_default());
            env.insert("PATH".into(), format!("{}:{path}", dir.display()));
        }
        env.insert(socket_api::PANE_VAR.into(), pane.to_string());
        if let Some(socket) = socket_api::socket_path() {
            env.insert(socket_api::SOCKET_VAR.into(), socket.to_string_lossy().into_owned());
        }
        // "Use subscription" is for Anthropic's own API: a gateway or another provider needs
        // its key. An agent tab's endpoint is known here; a terminal tab's shell looks when
        // Claude is started in it (see `shell_integration`).
        let hide_api_keys = agent_hide_api_keys
            && !(matches!(launch, Launch::Agent(_)) && claude_endpoint::is_custom(cwd, &env));
        // Hooks, status line and renderer for an agent started in the pane: by an agent tab, or
        // typed into a terminal tab, whose shell passes the hooks to `claude` (see
        // `shell_integration`).
        if let Some(agent) = &agent {
            crate::antigravity_hooks::install();
            env.insert(
                crate::antigravity_hooks::SETTINGS_VAR.into(),
                crate::antigravity_hooks::session_settings(std::env::current_exe().ok().as_deref()),
            );
            env.insert(agent_events::EVENTS_VAR.into(), agent.path().to_string_lossy().into_owned());
            if let Ok(exe) = std::env::current_exe() {
                env.insert(EXE_VAR.into(), exe.to_string_lossy().into_owned());
            }
            env.insert(agent_events::HOOKS_VAR.into(), agent_events::hooks_settings(cwd, hide_api_keys));
            if hide_api_keys {
                env.insert(agent_events::KEEP_KEYS_VAR.into(), agent_events::hooks_settings(cwd, false));
            }
            env.insert(
                claude_status_line::STATUS_VAR.into(),
                agent.status_line_path().to_string_lossy().into_owned(),
            );
            if let Some((key, value)) = agent_renderer.env() {
                env.insert(key.into(), value.into());
            }
            // OpenCode loads Repodeck's plugin wherever it starts in the pane: as an agent tab's
            // command, or typed into a terminal tab.
            if let Some(config) = store::data_dir().and_then(|dir| agent_launch::opencode_config(&dir, &env)) {
                env.insert(agent_launch::OPENCODE_CONFIG_VAR.into(), config);
            }
        }
        // A terminal tab keeps the user's API keys for other tools; the hooks settings blank
        // them for Claude alone.
        if agent.is_some() && matches!(launch, Launch::Agent(_)) && hide_api_keys {
            for var in agent_events::API_KEY_VARS {
                env.remove(*var);
            }
        }
        let shell_events = ShellEvents::create(pane);
        if let Some(events) = &shell_events {
            env.extend(shell_integration::env(&shell_program, events.path()));
        }
        let options =
            tty::Options { shell, working_directory: Some(cwd.to_path_buf()), drain_on_exit: true, env };
        let window_size = window_size(cols as u16, rows as u16);
        let (notify_tx, notifications) = mpsc::channel();
        let pty = NotifyingPty::new(tty::new(&options, window_size, 0)?, notify_tx)?;
        let event_loop = EventLoop::new(term.clone(), proxy, pty, true, false)?;
        let sender = event_loop.channel();
        event_loop.spawn();

        Ok(Self {
            term,
            sender,
            events,
            notifications,
            notes: Vec::new(),
            program: ProgramStatus::default(),
            presence,
            size: (cols as u16, rows as u16),
            title: None,
            exited: false,
            exit_status: None,
            last_output: Instant::now(),
            last_user_input: Instant::now(),
            spawned_at: Instant::now(),
            bell_at: None,
            theme: theme.clone(),
            frame: Frame::default(),
            view: Default::default(),
            dev_urls: Default::default(),
            agent,
            agent_kind: match launch {
                Launch::Agent(command) => agent_launch::agent_of(command),
                _ => None,
            },
            started_with: match launch {
                Launch::Command(command) => Some(command.to_string()),
                _ => None,
            },
            status_change: None,
            status_seen: (None, Instant::now()),
            escape_at: None,
            transcript_title: None,
            prompt_title: None,
            done_seen_at: None,
            shell: shell_events,
            draft: false,
            queued: VecDeque::new(),
            previews: Vec::new(),
            reply_images: ReplyImages::default(),
        })
    }

    /// Applies the default cursor shape and scrollback size from settings.
    pub fn apply_settings(&self, cursor: CursorShape, scrollback_lines: u32) {
        let config = term::Config { scrolling_history: scrollback_lines as usize, ..term_config(cursor) };
        self.term.lock().set_options(config);
    }

    /// How closely the pane is watched, which decides how eagerly output repaints the window.
    pub fn set_presence(&self, presence: Presence) {
        self.presence.store(presence as u8, Ordering::Relaxed);
    }

    pub fn presence(&self) -> Presence {
        Presence::load(&self.presence)
    }

    /// See `AgentEvents::note_prompt_sent`.
    pub fn note_prompt_sent(&mut self) {
        self.note_user_input();
        if let Some(agent) = &mut self.agent {
            agent.note_prompt_sent();
        }
    }

    pub fn note_user_input(&mut self) {
        self.last_user_input = Instant::now();
        if let Some(agent) = &mut self.agent {
            agent.note_user_input();
        }
    }

    /// Colors reported back to programs that query the palette (OSC 10/11/4).
    pub fn sync_theme(&mut self, theme: &Theme) {
        if self.theme != *theme {
            self.theme = theme.clone();
            self.frame.invalidate();
        }
    }

    /// The pane is on screen in a focused window; a "Done" status clears once it has been seen
    /// for a moment.
    pub fn note_viewed(&mut self) {
        if let Some(agent) = &mut self.agent {
            agent.note_question_seen();
        }
        if self.agent_status() != Some(AgentStatus::Done) {
            self.done_seen_at = None;
            return;
        }
        let seen = *self.done_seen_at.get_or_insert_with(Instant::now);
        if seen.elapsed() >= DONE_LINGER {
            match &mut self.agent {
                Some(agent) if !agent.ended() => agent.acknowledge_done(),
                _ => self.program.acknowledge_done(),
            }
            self.done_seen_at = None;
        }
    }

    /// From the agent's hooks while they report, else from what the program says over OSC 7501
    /// (an agent typed into a terminal tab).
    pub fn agent_status(&self) -> Option<AgentStatus> {
        match &self.agent {
            Some(agent) if !agent.ended() => Some(agent.status()),
            agent => {
                // After an agent typed into a terminal tab exits, only an unseen result stays.
                let last = agent.as_ref().filter(|a| a.reported()).map(AgentEvents::status);
                let last = last.filter(|s| self.agent_kind.is_some() || s.needs_attention());
                self.program.status().or(last)
            }
        }
    }

    /// How long the agent has been in its current status, give or take a frame.
    pub fn agent_status_age(&self) -> Duration {
        self.status_seen.1.elapsed()
    }

    /// The transcript of the Claude Code conversation in the pane.
    pub fn transcript(&self) -> Option<&Path> {
        self.agent.as_ref().filter(|a| !a.ended())?.transcript()
    }

    pub fn agent_status_line(&self) -> Option<StatusLine> {
        self.agent.as_ref()?.status_line()
    }

    /// What the agent is waiting for permission to do, if anything.
    pub fn approval_request(&self) -> Option<&str> {
        match &self.agent {
            Some(agent) if !agent.ended() => agent.request(),
            _ => self.program.request(),
        }
    }

    /// Names the pending permission request while it can be answered away from the pane.
    pub fn approval_ticket(&self) -> Option<Uuid> {
        self.agent.as_ref().filter(|a| !a.ended())?.ticket()
    }

    /// Answers the agent's permission prompt as the user would at the keyboard: Enter accepts
    /// the highlighted "Yes", Escape declines.
    pub fn answer_approval(&mut self, allow: bool) {
        self.write(if allow { b"\r".to_vec() } else { b"\x1b".to_vec() });
        self.note_user_input();
    }

    /// The first line of the prompt the agent's current turn answers.
    pub fn agent_prompt(&self) -> Option<&str> {
        self.agent.as_ref()?.prompt()
    }

    pub fn agent_session_id(&self) -> Option<&str> {
        self.agent.as_ref()?.session_id()
    }

    /// The agent the pane runs, when it was started as an agent pane.
    pub fn agent_kind(&self) -> Option<agent_launch::Agent> {
        let started = self.agent.as_ref().filter(|a| !a.ended()).and_then(AgentEvents::kind);
        self.agent_kind.or(started).or_else(|| self.program.agent())
    }

    /// The terminal title as the program set it.
    pub fn raw_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The title to show: the program's when it names a task, else the transcript's, else the
    /// prompt of a finished turn.
    pub fn title(&self) -> Option<&str> {
        let live = self.title.as_deref();
        if live.and_then(task_summary).is_some() {
            return live;
        }
        self.transcript_title.as_deref().or(self.prompt_title.as_deref()).or(live)
    }

    /// The conversation of an agent that finished a turn without titling the terminal, whose
    /// transcript may carry a title instead.
    pub fn untitled_conversation(&self) -> Option<&str> {
        let agent = self.agent.as_ref().filter(|a| a.status() == AgentStatus::Done)?;
        let untitled = self.title.as_deref().and_then(task_summary).is_none();
        agent.session_id().filter(|_| untitled)
    }

    pub fn set_transcript_title(&mut self, title: Option<String>) {
        self.transcript_title = title;
    }

    /// The agent status if it changed since the last call, with the text that came with it.
    pub fn take_status_change(&mut self) -> Option<(AgentStatus, String)> {
        self.status_change.take()
    }

    /// Messages programs in the pane sent with OSC 9 or OSC 777 since the last call.
    pub fn take_notifications(&mut self) -> Vec<String> {
        self.drain_osc();
        std::mem::take(&mut self.notes)
    }

    /// Files what programs sent alongside their output: notifications to take, status reports
    /// applied (a change is reported as an agent's would be, unless hooks already report).
    fn drain_osc(&mut self) {
        while let Ok(osc) = self.notifications.try_recv() {
            match osc {
                Osc::Notify(text) => self.notes.push(text),
                Osc::Status(report) => {
                    let change = self.program.apply(report);
                    if !self.is_agent() && change.is_some() {
                        self.status_change = change;
                    }
                }
                Osc::StatusQuery => {}
            }
        }
    }

    /// Running a coding agent whose lifecycle hooks report to this pane; false again once it
    /// reports its session over and the shell that follows it takes the pane.
    pub fn is_agent(&self) -> bool {
        self.agent.as_ref().is_some_and(|agent| !agent.ended())
    }

    /// Producing output the user didn't just type (e.g. an agent working or a build running).
    pub fn is_busy(&self) -> bool {
        self.last_output.elapsed() < BUSY_WINDOW && self.last_user_input.elapsed() > BUSY_WINDOW
    }

    /// Sends `text` as a paste, bracketed when the program asked for that.
    pub fn paste(&mut self, text: &str) {
        self.draft = true;
        self.write_paste(text);
    }

    /// [`Self::paste`] for text already accounted for as part of the draft.
    pub(super) fn write_paste(&self, text: &str) {
        let mode = *self.term.lock().mode();
        self.write(paste_bytes(text, mode));
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let _ = self.sender.send(Msg::Input(bytes.into().into()));
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        if cols == 0 || rows == 0 || (cols, rows) == self.size {
            return;
        }
        self.size = (cols, rows);
        self.term.lock().resize(TermSize::new(cols as usize, rows as usize));
        let _ = self.sender.send(Msg::Resize(window_size(cols, rows)));
    }

    /// Drains PTY events; returns text the terminal asked to put on the clipboard.
    pub fn process_events(&mut self) -> Option<String> {
        let status = self.agent_status();
        if status != self.status_seen.0 {
            self.status_seen = (status, Instant::now());
        }
        self.drain_osc();
        let mut clipboard = None;
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Wakeup => {
                    self.last_output = Instant::now();
                    // Damage tracking covers the viewport; scrolled up, the row below it shows
                    // partially too, so any output recaptures.
                    if self.frame.display_offset > 0 {
                        self.frame.invalidate();
                    }
                }
                Event::Title(title) => self.title = Some(title),
                Event::ResetTitle => self.title = None,
                Event::PtyWrite(text) => self.write(text),
                Event::ClipboardStore(_, text) => clipboard = Some(text),
                Event::ColorRequest(index, format) => {
                    let rgb =
                        self.term.lock().colors()[index].or_else(|| colors::for_index(index, &self.theme));
                    if let Some(rgb) = rgb {
                        self.write(format(rgb));
                    }
                }
                Event::Bell => self.bell_at = Some(Instant::now()),
                Event::ClipboardLoad(_, _)
                | Event::TextAreaSizeRequest(_)
                | Event::MouseCursorDirty
                | Event::CursorBlinkingChange => {}
                Event::Exit => self.exited = true,
                Event::ChildExit(status) => {
                    self.exited = true;
                    self.exit_status = Some(status);
                }
            }
        }
        self.flush_queued();
        self.check_interrupted();
        if let Some(agent) = &mut self.agent
            && let Some(status) = agent.poll()
        {
            // A follow-up such as "ok do it" names nothing, so it only titles a tab without one.
            let min_words = if self.prompt_title.is_some() { 3 } else { 2 };
            let prompt = agent.prompt().filter(|p| prompt_text::names_a_task(p, min_words));
            if let Some(prompt) = prompt.filter(|_| status == AgentStatus::Done) {
                self.prompt_title = Some(tab_title::from_prompt(prompt));
            }
            if status == AgentStatus::Working {
                self.reply_images.dismiss();
            }
            self.status_change = Some((status, agent.message().unwrap_or_default().to_owned()));
        }
        if let Some(reply) = self.agent.as_mut().and_then(AgentEvents::take_reply) {
            self.reply_images.replied(reply);
        }
        if let Some(shell) = &mut self.shell {
            let term = &self.term;
            let prompted = shell.poll(|| {
                let term = term.lock();
                term.grid().history_size() + term.grid().cursor.point.line.0.max(0) as usize
            });
            if prompted {
                self.started_with = None;
                self.program.prompt_started();
                if let Some(agent) = &mut self.agent {
                    agent.note_shell_prompt();
                }
            }
        }
        clipboard
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.sender.send(Msg::Shutdown);
    }
}

fn term_config(cursor: CursorShape) -> term::Config {
    let shape = match cursor {
        CursorShape::Block => VteCursorShape::Block,
        CursorShape::Beam => VteCursorShape::Beam,
        CursorShape::Underline => VteCursorShape::Underline,
    };
    term::Config {
        scrolling_history: 10_000,
        default_cursor_style: CursorStyle { shape, blinking: false },
        ..Default::default()
    }
}

fn window_size(cols: u16, rows: u16) -> WindowSize {
    WindowSize { num_cols: cols, num_lines: rows, cell_width: 8, cell_height: 16 }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "agent_codex_tests.rs"]
mod agent_codex_tests;
