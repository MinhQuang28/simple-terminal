//! What agents ask about each other over the socket beyond their status: a pane's health, brief and
//! last turn (`status --json`), the files a turn changed (`turn`), and its task brief (`brief`),
//! which another agent can set and the agent itself can tick off.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::agent_health::{self, Facts};
use crate::app::RepodeckApp;
use crate::prompt_queue::Submitted;
use crate::socket_commands::pane_id;
use crate::socket_queries::reply;
use crate::task_brief::{Brief, Criterion};

/// The agent fields `status --json` adds: model, context, health, queue, brief, last turn.
pub fn details(app: &RepodeckApp, pane: Uuid) -> Value {
    let Some((_, _, found)) = app.state.find_pane(pane) else { return json!({}) };
    let session = app.pool.get(pane);
    let line = session.and_then(|s| s.agent_status_line());
    let issues: Vec<Value> = session
        .map(|s| agent_health::check(&Facts::of(s, found)))
        .unwrap_or_default()
        .iter()
        .map(|i| json!({ "severity": format!("{:?}", i.severity).to_lowercase(), "label": i.label, "detail": i.detail }))
        .collect();
    json!({
        "model": line.as_ref().and_then(|l| l.model.clone()),
        "context_percent": line.as_ref().and_then(|l| l.context_percent),
        "issues": issues,
        "queued": found.queue.len(),
        "parent": found.parent,
        "brief": found.brief.as_ref().map(brief_json),
        "last_turn": found.last_turn.as_ref().map(|t| json!({
            "summary": t.short(), "files": t.files.len(), "finished_at": t.finished_at,
        })),
    })
}

/// The files `pane`'s last finished turn changed. With `since` (unix seconds), a turn that
/// finished earlier counts as not there yet, for `wait` to ask until this turn's is in.
pub fn turn(app: &RepodeckApp, pane: &str, since: &str, json: bool) -> Result<String, String> {
    let id = pane_id(pane)?;
    if app.turns.finishing(id) {
        return Err("pending: the turn's summary is still being made".into());
    }
    let (_, _, found) = app.state.find_pane(id).ok_or("no such pane")?;
    let turn =
        found.last_turn.as_ref().ok_or("no finished turn yet (only turns in a git repo are summarised)")?;
    if since.parse::<u64>().is_ok_and(|since| turn.finished_at < since) {
        return Err("no summary of this turn (only turns in a git repo are summarised)".into());
    }
    let files = turn.files.iter().map(|f| json!({ "path": f.path, "added": f.added, "removed": f.removed }));
    let value = json!({
        "summary": turn.short(), "prompt": turn.prompt, "root": turn.root,
        "finished_at": turn.finished_at, "files": files.collect::<Vec<_>>(),
    });
    let count = |n: Option<u32>| n.map_or("-".to_string(), |n| n.to_string());
    let mut lines = vec![turn.short()];
    lines
        .extend(turn.files.iter().map(|f| format!("+{}\t-{}\t{}", count(f.added), count(f.removed), f.path)));
    reply(json, value, lines)
}

/// Shows `pane`'s brief, or changes it first: `goal`, `add`, `check`/`uncheck`/`remove` (by
/// number, from 1), `clear`, or `send` it to the agent as a prompt.
pub fn brief(app: &mut RepodeckApp, pane: &str, op: &str, value: &str, json: bool) -> Result<String, String> {
    let id = pane_id(pane)?;
    let (_, _, found) = app.state.find_pane(id).ok_or("no such pane")?;
    let mut brief = found.brief.clone().unwrap_or_default();
    let nth = |brief: &Brief| -> Result<usize, String> {
        let n: usize = value.trim().parse().map_err(|_| format!("not a criterion number: {value:?}"))?;
        (1..=brief.criteria.len()).contains(&n).then_some(n - 1).ok_or(format!("no criterion {n}"))
    };
    match op {
        "goal" => brief.goal = value.trim().to_string(),
        "add" if !value.trim().is_empty() => {
            brief.criteria.push(Criterion { text: value.trim().into(), done: false })
        }
        "check" | "uncheck" => {
            let index = nth(&brief)?;
            brief.criteria[index].done = op == "check";
        }
        "remove" => _ = brief.criteria.remove(nth(&brief)?),
        "clear" => brief = Brief::default(),
        "send" if brief.is_empty() => return Err("the brief is empty: set --goal or --add first".into()),
        "send" => {
            let sent = match app.submit_prompt(id, brief.prompt()) {
                Some(Submitted::Sent) => "sent",
                Some(Submitted::Queued) => "queued (the agent is busy)",
                None => return Err("pane not running (open it once to start it)".into()),
            };
            return Ok(sent.into());
        }
        "" | "show" => {}
        other => return Err(format!("unknown brief change {other:?}")),
    }
    if !matches!(op, "" | "show")
        && let Some(pane) = app.state.pane_mut(id)
    {
        pane.brief = Some(brief.clone()).filter(|b| !b.is_empty());
        app.dirty = true;
    }
    let mut lines = Vec::new();
    if !brief.goal.is_empty() {
        lines.push(format!("Goal: {}", brief.goal));
    }
    for (n, c) in brief.criteria.iter().enumerate() {
        lines.push(format!("{} [{}] {}", n + 1, if c.done { "x" } else { " " }, c.text));
    }
    if lines.is_empty() {
        lines.push("No brief".into());
    }
    reply(json, brief_json(&brief), lines)
}

fn brief_json(brief: &Brief) -> Value {
    let (done, total) = brief.progress();
    let criteria = brief.criteria.iter().enumerate();
    let criteria: Vec<Value> =
        criteria.map(|(n, c)| json!({ "n": n + 1, "text": c.text, "done": c.done })).collect();
    json!({ "goal": brief.goal, "criteria": criteria, "done": done, "total": total })
}
