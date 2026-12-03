//! Socket commands for driving panes from scripts and agents: split a pane, type into one, read
//! what one shows, start an agent with a task. Fields are tab-separated, since the `repodeck`
//! CLI strips control characters from what it forwards.

use std::path::PathBuf;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use uuid::Uuid;

use crate::app::RepodeckApp;
use crate::finder_service::FolderRequest;
use crate::model::{PaneKind, SplitDir};
use crate::terminal::content_rows;
use crate::{socket_agent_info, socket_agents, socket_control, socket_queries, socket_worktree};

/// Most lines `read` returns.
const MAX_READ_LINES: usize = 2000;

/// Runs a tab-separated command; returns the reply text.
pub fn apply(app: &mut RepodeckApp, command: &str) -> String {
    let fields: Vec<&str> = command.split('\t').collect();
    dispatch(app, &fields).unwrap_or_else(|err| format!("error: {err}"))
}

fn dispatch(app: &mut RepodeckApp, fields: &[&str]) -> Result<String, String> {
    match fields {
        ["claude", path, task, from] => start_agent(app, path, task, from),
        ["worktree", path, task, from] => start_worktree(app, path, task, from),
        ["split", pane, dir, kind, run, from] => split(app, pane, dir, kind, run, from),
        ["status", pane] => status(app, pane),
        ["send", panes, mode, text] if panes.contains(',') => send_many(app, panes, *mode == "enter", text),
        ["send", pane, mode, text] => send(app, pane, *mode == "enter", text),
        ["queue", pane, op, text] => queue(app, pane, op, text),
        ["layout", op, name, pane, path] => layout(app, op, name, pane, path),
        ["turn", pane, since, json] => socket_agent_info::turn(app, pane, since, *json == "json"),
        ["brief", pane, op, value, json] => socket_agent_info::brief(app, pane, op, value, *json == "json"),
        ["read", pane, lines] => read(app, pane, lines),
        ["status.json", pane] => socket_queries::status(app, pane_id(pane)?),
        ["projects", json] => socket_queries::projects(app, *json == "json"),
        ["tabs", path, json] => socket_queries::tabs(app, path, *json == "json"),
        ["list", "json"] => socket_queries::list(app, true),
        ["sessions", path, json] => socket_queries::sessions(app, path, *json == "json"),
        ["inbox", json] => socket_queries::inbox(app, *json == "json"),
        ["inbox.mark", verb] => socket_control::inbox(app, verb),
        ["worktree.new", path, branch, task, kind, from] => {
            socket_worktree::worktree_new(app, path, branch, task, kind, from)
        }
        ["worktree.open", path] => socket_worktree::worktree_open(app, path),
        ["do", name, pane] => {
            let pane = if pane.is_empty() { None } else { Some(pane_id(pane)?) };
            socket_control::run_command(app, name, pane)
        }
        ["tab.select", tab] => socket_control::tab_select(app, tab),
        ["tab.close", tab, force] => socket_control::tab_close(app, tab, *force == "force"),
        ["tab.rename", tab, name] => socket_control::tab_rename(app, tab, name),
        ["tab.move", tab, path] => socket_control::tab_move(app, tab, path),
        ["pane.close", pane, force] => socket_control::pane_close(app, pane_id(pane)?, *force == "force"),
        ["interrupt", pane] => socket_agents::interrupt(app, pane_id(pane)?),
        ["approve", pane, answer, from] => {
            socket_agents::approve(app, pane_id(pane)?, *answer == "allow", from)
        }
        ["resume", path, session] => socket_agents::resume(app, path, session),
        ["code.open", file, line, col] => socket_control::code_open(app, file, line, col),
        ["code.diff", path] => socket_control::code_diff(app, path),
        ["repo.add", path, project] => socket_control::repo_add(app, path, project),
        ["project.new", name, path] => socket_control::project_new(app, name, path),
        _ => Err(format!("malformed command {:?}", fields.first().unwrap_or(&""))),
    }
}

pub(crate) fn pane_id(text: &str) -> Result<Uuid, String> {
    Uuid::parse_str(text)
        .map_err(|_| format!("not a pane id: {text:?} (see $REPODECK_PANE or `repodeck list`)"))
}

/// A new agent tab at `path` whose first prompt is `task`; replies with its pane id.
fn start_agent(app: &mut RepodeckApp, path: &str, task: &str, from: &str) -> Result<String, String> {
    let path = PathBuf::from(path);
    if !path.is_dir() {
        return Err(format!("not a folder: {}", path.display()));
    }
    // Opened beside the user's work rather than in front of it.
    let request = FolderRequest { path, kind: PaneKind::Agent };
    let pane = app.open_folder_tab(request, false).ok_or("could not open a tab")?;
    if !task.is_empty() {
        app.pool.set_startup(pane, task.to_string());
        app.set_pane_parent(pane, Uuid::parse_str(from).ok());
    }
    start(app, pane)?;
    Ok(pane.to_string())
}

/// A worktree of the repo at `path` on a branch named after `task`, with Claude working on it
/// there; it is made in the background, so the reply only says it started.
fn start_worktree(app: &mut RepodeckApp, path: &str, task: &str, from: &str) -> Result<String, String> {
    let path = PathBuf::from(path);
    if !path.is_dir() {
        return Err(format!("not a folder: {}", path.display()));
    }
    let repo = app.repo_containing(&path).unwrap_or_else(|| app.add_repo_to(None, &path));
    let name = app.state.repo(repo).map(|r| r.name.clone()).unwrap_or_default();
    let task = (!task.is_empty()).then(|| task.to_string());
    app.create_worktree(repo, None, task, Uuid::parse_str(from).ok(), Some(PaneKind::Agent));
    Ok(format!("creating a worktree of {name}; its tab appears when it's ready"))
}

/// Splits `pane` to the right or down with a shell (running `run`, if any) or an agent (given
/// `run` as its first prompt); replies with the new pane's id.
fn split(
    app: &mut RepodeckApp,
    pane: &str,
    dir: &str,
    kind: &str,
    run: &str,
    from: &str,
) -> Result<String, String> {
    let pane = pane_id(pane)?;
    let dir = match dir {
        "down" => SplitDir::Down,
        _ => SplitDir::Right,
    };
    let kind = if kind == "claude" { PaneKind::Agent } else { PaneKind::Shell };
    let agent = kind == PaneKind::Agent;
    let new = app.split_pane(pane, dir, kind).ok_or("unknown pane")?;
    if agent {
        app.set_pane_parent(new, Uuid::parse_str(from).ok());
    }
    // Runs once: what an agent or script sends (a migration, a publish) mustn't rerun on every
    // launch the way a preset the user picked does.
    if !run.is_empty() {
        app.pool.set_startup(new, run.to_string());
    }
    start(app, new)?;
    Ok(new.to_string())
}

/// Starts `pane`'s program now rather than when the pane is first drawn, which for a tab in the
/// background (or a hidden window) could be much later.
pub(crate) fn start(app: &mut RepodeckApp, pane: Uuid) -> Result<(), String> {
    let found = app.state.projects.iter().flat_map(|p| &p.repos).find_map(|r| {
        let p = r.tabs.iter().flat_map(|t| &t.panes).find(|p| p.id == pane)?;
        Some((p.clone(), p.cwd.clone().unwrap_or_else(|| r.path.clone())))
    });
    let (pane, cwd) = found.ok_or("unknown pane")?;
    app.pool.get_or_spawn(&pane, &cwd, &app.state.settings, &app.ctx).map(|_| ())
}

/// `<status label>\t<1 once a turn has been asked for>`, for `repodeck wait`.
fn status(app: &RepodeckApp, pane: &str) -> Result<String, String> {
    let session = app.pool.get(pane_id(pane)?).ok_or("pane not running (open it once to start it)")?;
    let status = session.agent_status().ok_or("no agent reports its status in that pane")?;
    Ok(format!("{}\t{}", status.label(), session.agent_prompt().is_some() as u8))
}

/// Types `text` into `pane` as a paste, then presses Return when `enter`.
fn send(app: &mut RepodeckApp, pane: &str, enter: bool, text: &str) -> Result<String, String> {
    let session = app.pool.get_mut(pane_id(pane)?).ok_or("pane not running (open it once to start it)")?;
    if enter {
        crate::prompt_queue::send(session, text);
    } else {
        session.paste(text);
    }
    Ok("ok".into())
}

/// [`send`] to each of the comma-separated `panes`; one line per pane, "ok" or why it failed.
fn send_many(app: &mut RepodeckApp, panes: &str, enter: bool, text: &str) -> Result<String, String> {
    let lines: Vec<String> = panes
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|pane| match send(app, pane, enter, text) {
            Ok(reply) => format!("{pane}\t{reply}"),
            Err(err) => format!("{pane}\terror: {err}"),
        })
        .collect();
    Ok(lines.join("\n"))
}

/// Adds `text` to the queue of `pane`'s agent (sent at once when it is free), lists the queue,
/// or clears it.
fn queue(app: &mut RepodeckApp, pane: &str, op: &str, text: &str) -> Result<String, String> {
    let id = pane_id(pane)?;
    match op {
        "add" if text.trim().is_empty() => Err("nothing to queue".into()),
        "add" => match app.submit_prompt(id, text.trim().to_string()) {
            Some(crate::prompt_queue::Submitted::Sent) => Ok("sent".into()),
            Some(crate::prompt_queue::Submitted::Queued) => {
                let waiting = app.state.find_pane(id).map_or(0, |(_, _, p)| p.queue.len());
                Ok(format!("queued ({waiting} waiting)"))
            }
            None => Err("pane not running (open it once to start it)".into()),
        },
        "clear" => {
            let pane = app.state.pane_mut(id).ok_or("no such pane")?;
            let cleared = std::mem::take(&mut pane.queue).len();
            app.dirty = true;
            Ok(format!("cleared {cleared}"))
        }
        _ => {
            let (_, _, pane) = app.state.find_pane(id).ok_or("no such pane")?;
            let lines: Vec<String> =
                pane.queue.iter().enumerate().map(|(i, p)| format!("{}\t{p}", i + 1)).collect();
            Ok(lines.join("\n"))
        }
    }
}

/// Saves the tab holding `pane` as layout `name`, opens layout `name` in the repo at `path`, or
/// lists the saved layouts.
fn layout(app: &mut RepodeckApp, op: &str, name: &str, pane: &str, path: &str) -> Result<String, String> {
    let index = |app: &RepodeckApp| app.state.settings.layouts.iter().position(|l| l.name == name);
    match op {
        "save" if name.trim().is_empty() => Err("usage: repodeck layout save <name> [--pane <id>]".into()),
        "save" => {
            let (repo, tab, _) = app.state.find_pane(pane_id(pane)?).ok_or("no such pane")?;
            let (repo, tab) = (repo.id, tab.id);
            app.save_layout(repo, tab, name.trim().to_string());
            Ok("saved".into())
        }
        "open" => {
            let index = index(app).ok_or_else(|| format!("no layout named {name:?}"))?;
            let repo = socket_queries::repo_at(app, path)?;
            app.open_layout(repo, index);
            let opened = app.state.repo(repo).and_then(|r| r.tabs.last()).map(|t| t.panes.len()).unwrap_or(0);
            Ok(format!("opened {opened} panes"))
        }
        _ => {
            let rows =
                app.state.settings.layouts.iter().map(|l| format!("{}\t{} panes", l.name, l.root.panes()));
            Ok(rows.collect::<Vec<_>>().join("\n"))
        }
    }
}

/// The last `lines` lines `pane` shows, history included, without the blank rows below them.
fn read(app: &RepodeckApp, pane: &str, lines: &str) -> Result<String, String> {
    let session = app.pool.get(pane_id(pane)?).ok_or("pane not running (open it once to start it)")?;
    let lines: usize = lines.parse().map_err(|_| format!("not a line count: {lines}"))?;
    let lines = lines.clamp(1, MAX_READ_LINES) as i32;
    let term = session.term.lock();
    let last = content_rows(&term).max(1) as i32 - 1;
    let first = (last - lines + 1).max(-(term.grid().history_size() as i32));
    let end = Point::new(Line(last), Column(term.columns() - 1));
    Ok(term.bounds_to_string(Point::new(Line(first), Column(0)), end).trim_end().to_string())
}
