use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use uuid::Uuid;

use crate::agent_launch::Agent;
use crate::agent_question::Question;
use crate::agent_usage::RolloutUsage;
use crate::claude_status_line::{self, StatusFile, StatusLine};
use crate::event_log::EventLog;

/// Environment variable naming the file Claude Code hooks append their events to.
pub const EVENTS_VAR: &str = "REPODECK_AGENT_EVENTS";
/// Environment variable holding the inline settings JSON that registers those hooks.
pub const HOOKS_VAR: &str = "REPODECK_AGENT_HOOKS";
/// Environment variable holding the same settings without the API key variables blanked, for a
/// Claude Code the shell finds pointed at a gateway or another provider (`claude_endpoint`).
pub const KEEP_KEYS_VAR: &str = "REPODECK_AGENT_HOOKS_KEEP_KEYS";
/// Variables that make Claude Code bill an API key instead of the user's subscription.
pub const API_KEY_VARS: &[&str] = &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
const MESSAGE_CHARS: usize = 200;
const HOOKED_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentStatus {
    #[default]
    Idle,
    Working,
    Done,
    NeedsInput,
    NeedsApproval,
    Error,
}

impl AgentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Working => "Working",
            Self::Done => "Done",
            Self::NeedsInput => "Your turn",
            Self::NeedsApproval => "Approve?",
            Self::Error => "Error",
        }
    }

    /// Whether the agent stopped and is waiting on the user.
    pub fn needs_attention(self) -> bool {
        matches!(self, Self::Done | Self::NeedsInput | Self::NeedsApproval | Self::Error)
    }
}

/// Settings JSON for `claude --settings` that makes every hooked event append its JSON payload,
/// newline-terminated, to the file named by `EVENTS_VAR`, and saves the status line JSON of an
/// agent started in `cwd`. It also turns off Claude Code's wheel acceleration: it ramps the step
/// up with every consecutive wheel event, which turns a trackpad's stream of small events into
/// ever larger jumps the longer a flick lasts. Before a tool runs, `worktree_guard` has its say. With `hide_api_keys`, the settings also blank the
/// API key variables, in case the user's shell start-up files export them.
pub fn hooks_settings(cwd: &Path, hide_api_keys: bool) -> String {
    let hook =
        json!([{ "hooks": [{ "type": "command", "command": format!("(cat; echo) >> \"${EVENTS_VAR}\"") }] }]);
    let mut hooks: serde_json::Map<String, Value> =
        HOOKED_EVENTS.iter().map(|event| (event.to_string(), hook.clone())).collect();
    hooks.insert("PreToolUse".into(), crate::worktree_guard::hook());
    if let Some(at_start) = hooks["SessionStart"][0]["hooks"].as_array_mut() {
        at_start.push(crate::worktree_guard::rules_hook());
    }
    let mut settings = json!({
        "hooks": hooks,
        "statusLine": claude_status_line::settings(cwd),
        "wheelScrollAccelerationEnabled": false,
    });
    if hide_api_keys {
        let blank: serde_json::Map<String, Value> =
            API_KEY_VARS.iter().map(|var| (var.to_string(), Value::String(String::new()))).collect();
        settings["env"] = Value::Object(blank);
    }
    settings.to_string()
}

/// What an agent said when it finished a turn.
pub struct Reply {
    pub text: String,
    /// The folder it was working in, if its hook says.
    pub cwd: Option<PathBuf>,
}

/// Tracks what the agent in a pane is doing from the events its hooks append.
pub struct AgentEvents {
    log: EventLog,
    status_line: StatusFile,
    status: AgentStatus,
    session_id: Option<String>,
    /// The file the agent records the conversation in, once a hook has named it.
    transcript: Option<PathBuf>,
    /// What the agent is asking permission for, while it waits.
    request: Option<String>,
    /// Names that very request while it can be answered away from its pane; see [`Self::ticket`].
    ticket: Option<Uuid>,
    /// Two requests were pending at once this turn, so which one the agent shows is unknown.
    overlapped: bool,
    /// What the agent said with its latest status: its last reply, a notification, or an error.
    message: Option<String>,
    /// The whole of its last reply, until taken.
    reply: Option<Reply>,
    /// What its last reply asked, while that waits for an answer.
    question: Option<Question>,
    /// The first line of the prompt the current turn answers.
    prompt: Option<String>,
    /// The agent reported its session over and hasn't started another since.
    ended: bool,
    /// Which agent wrote here, when a wrapper said so (an agent started in a terminal tab).
    kind: Option<Agent>,
    /// A wrapper announced an agent that hasn't returned to the shell prompt yet.
    announced: bool,
    /// The session file of a Codex running here, which holds its token counts and limits.
    rollout: Option<RolloutUsage>,
}

/// The line a wrapper writes before starting an agent in a terminal tab, naming it.
pub fn started_line(agent: &str) -> String {
    json!({ STARTED_KEY: agent }).to_string()
}

const STARTED_KEY: &str = "repodeck_agent";

impl AgentEvents {
    pub fn create(pane: Uuid) -> Option<Self> {
        Some(Self {
            log: EventLog::create("agent-events", pane)?,
            status_line: StatusFile::create(pane)?,
            status: AgentStatus::Idle,
            session_id: None,
            transcript: None,
            request: None,
            ticket: None,
            overlapped: false,
            message: None,
            reply: None,
            question: None,
            prompt: None,
            ended: false,
            kind: None,
            announced: false,
            rollout: None,
        })
    }

    /// Events for a terminal tab, waiting for an agent started from its shell: reports nothing
    /// until that agent's hooks write here.
    pub fn create_dormant(pane: Uuid) -> Option<Self> {
        Some(Self { ended: true, ..Self::create(pane)? })
    }

    /// The agent a wrapper started here, if one did.
    pub fn kind(&self) -> Option<Agent> {
        self.kind
    }

    /// Whether an agent has reported here at all, as opposed to a terminal tab still waiting.
    pub fn reported(&self) -> bool {
        self.session_id.is_some() || self.kind.is_some()
    }

    pub fn path(&self) -> &Path {
        self.log.path()
    }

    /// Where the status line command saves Claude Code's status JSON.
    pub fn status_line_path(&self) -> &Path {
        self.status_line.path()
    }

    /// Subscription limits and context use, once the agent has reported them.
    pub fn status_line(&self) -> Option<StatusLine> {
        self.status_line.latest().or_else(|| self.rollout.as_ref()?.latest())
    }

    pub fn status(&self) -> AgentStatus {
        self.status
    }

    /// Whether the agent's session has ended, leaving the pane to whatever runs after it.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// The shell printed a prompt again: whatever agent ran from it is gone, whether or not it
    /// got to report so (a crash, a kill). Before any hook arrived the prompt is the one the agent
    /// was started from.
    pub fn note_shell_prompt(&mut self) {
        if self.session_id.is_some() || self.announced {
            self.ended = true;
            self.announced = false;
        }
    }

    /// The Claude Code conversation the pane is in, once a hook has reported it.
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    pub fn transcript(&self) -> Option<&Path> {
        self.transcript.as_deref()
    }

    /// The pending permission request, e.g. "Bash: npm test".
    pub fn request(&self) -> Option<&str> {
        self.request.as_deref().filter(|_| self.status == AgentStatus::NeedsApproval)
    }

    /// Names the pending request, for an Allow or Deny given somewhere it may have gone stale (a
    /// system notification). `None` once anything touched the request, and for one whose summary
    /// leaves something out or that isn't surely the one on screen: those are answered in the pane.
    pub fn ticket(&self) -> Option<Uuid> {
        self.ticket.filter(|_| self.status == AgentStatus::NeedsApproval)
    }

    /// The text that came with the current status, e.g. Claude's last reply once it stopped.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The reply the agent finished with since this was last asked.
    pub fn take_reply(&mut self) -> Option<Reply> {
        self.reply.take()
    }

    /// The prompt that started the current turn, once a hook has reported it.
    pub fn prompt(&self) -> Option<&str> {
        self.prompt.as_deref()
    }

    /// Applies newly appended events; returns the status if it changed.
    pub fn poll(&mut self) -> Option<AgentStatus> {
        let before = self.status;
        self.status_line.poll();
        if let Some(rollout) = &mut self.rollout {
            rollout.poll();
        }
        for line in self.log.poll_lines() {
            self.apply(&line);
        }
        (self.status != before).then_some(self.status)
    }

    /// Takes in one event line.
    fn apply(&mut self, line: &str) {
        let Ok(event) = serde_json::from_str::<Value>(line) else { return };
        let event = crate::antigravity_hooks::as_claude_event(&event).unwrap_or(event);
        // The wrapper writes this before the agent draws anything, so the pane is laid out
        // for it from its first frame rather than jumping when its first hook arrives.
        if let Some(agent) = event[STARTED_KEY].as_str().and_then(Agent::of) {
            self.kind = Some(agent);
            self.ended = false;
            self.announced = true;
        }
        if let Some(path) = event["transcript_path"].as_str() {
            self.transcript = Some(path.into());
        }
        if let Some(path) = event["transcript_path"].as_str()
            && self.rollout.as_ref().is_none_or(|r| r.path() != Path::new(path))
        {
            self.rollout = RolloutUsage::open(path);
        }
        if let Some(rollout) = &mut self.rollout {
            rollout.set_model(event["model"].as_str());
        }
        if let Some(id) = event["session_id"].as_str() {
            self.session_id = Some(id.to_string());
        }
        if let Some(request) = request_from_event(&event) {
            self.request = Some(request);
            self.overlapped |= self.status == AgentStatus::NeedsApproval;
            self.ticket = (!self.overlapped && says_it_all(&event)).then(Uuid::new_v4);
        }
        let prompt = event["prompt"].as_str().and_then(crate::prompt_text::task_line);
        if let Some(prompt) = prompt.as_deref().and_then(first_line) {
            self.prompt = Some(prompt);
        }
        if let Some(status) = status_from_event(&event) {
            if status != AgentStatus::NeedsApproval {
                self.ticket = None;
                self.overlapped = false;
            }
            self.status = status;
            self.message = message_from_event(&event);
            self.reply = reply_from_event(&event);
            // An agent that says it has been idle for a while still waits for the same answer.
            if event["notification_type"] != "idle_prompt" {
                let reply = self.reply.as_ref();
                self.question = reply.and_then(|r| Question::in_reply(&r.text, r.cwd.clone()));
            }
        }
        // Any hook but the last one means an agent is alive in the pane again.
        if event["hook_event_name"].is_string() {
            self.ended = ends_session(&event);
        }
    }

    /// The question the agent ended its turn with, until something answers it.
    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    pub fn dismiss_question(&mut self) {
        self.question = None;
    }

    /// The user has the pane in front of them, with whatever it asks.
    pub fn note_question_seen(&mut self) {
        if let Some(question) = &mut self.question {
            question.note_seen();
        }
    }

    /// The user has seen the finished result, so "Done" stops asking for attention.
    pub fn acknowledge_done(&mut self) {
        if self.status == AgentStatus::Done {
            self.status = AgentStatus::Idle;
        }
    }

    /// The turn was stopped with Escape. Claude Code reports no hook for an interrupted turn, so
    /// without this the pane would read as working until the next prompt.
    pub fn note_interrupted(&mut self) {
        if self.status == AgentStatus::Working {
            self.status = AgentStatus::Idle;
        }
    }

    /// The user answered a prompt or typed into the pane, so it no longer needs attention.
    pub fn note_user_input(&mut self) {
        self.ticket = None;
        self.question = None;
        self.status = match self.status {
            AgentStatus::NeedsInput | AgentStatus::NeedsApproval => AgentStatus::Working,
            AgentStatus::Done | AgentStatus::Error => AgentStatus::Idle,
            other => other,
        };
    }

    /// A whole prompt was sent: the agent counts as working before its hook says so, so a
    /// prompt queued right after waits its turn instead of going out on top of this one.
    pub fn note_prompt_sent(&mut self) {
        self.ticket = None;
        self.question = None;
        self.status = AgentStatus::Working;
    }
}

/// Longest detail of a request its summary holds.
const REQUEST_CHARS: usize = 120;

/// Whether [`request_from_event`]'s summary shows everything that matters about the request: a
/// whole one-line command, path or address, and no other input (an edit's text, a request's body).
fn says_it_all(event: &Value) -> bool {
    let Some(input) = event["tool_input"].as_object() else { return false };
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let Some((shown, detail)) =
        ["command", "file_path", "pattern", "url"].iter().find_map(|key| Some((*key, text(key)?)))
    else {
        return false;
    };
    let detail = detail.trim_end();
    let whole = !detail.is_empty()
        && detail.chars().count() <= REQUEST_CHARS
        && !detail.contains(char::is_control);
    // What a shell call says about itself doesn't change what it runs.
    let shell = event["tool_name"] == "Bash";
    let harmless = |key: &str| key == shown || (shell && matches!(key, "description" | "timeout"));
    whole && input.iter().all(|(key, value)| harmless(key) || value.is_null() || *value == false)
}

/// Summarises a `PermissionRequest` event as "tool: what", using the tool's most telling input.
fn request_from_event(event: &Value) -> Option<String> {
    if event["hook_event_name"].as_str()? != "PermissionRequest" {
        return None;
    }
    let tool = event["tool_name"].as_str().unwrap_or("Tool");
    let input = &event["tool_input"];
    let detail = ["command", "file_path", "pattern", "url", "prompt", "description"]
        .iter()
        .find_map(|key| input[key].as_str())
        .or_else(|| input.as_object()?.values().find_map(Value::as_str))
        .unwrap_or_default();
    let detail: String = detail.lines().next().unwrap_or_default().chars().take(REQUEST_CHARS).collect();
    Some(if detail.is_empty() { tool.to_string() } else { format!("{tool}: {detail}") })
}

/// The first line of the text a status-changing event carries, trimmed to fit a notice.
fn message_from_event(event: &Value) -> Option<String> {
    let key = match event["hook_event_name"].as_str()? {
        "Stop" => "last_assistant_message",
        "Notification" => "message",
        "StopFailure" => "error",
        _ => return None,
    };
    first_line(event[key].as_str()?)
}

fn reply_from_event(event: &Value) -> Option<Reply> {
    let text = event["last_assistant_message"].as_str().filter(|_| event["hook_event_name"] == "Stop")?;
    Some(Reply { text: text.into(), cwd: event["cwd"].as_str().map(PathBuf::from) })
}

/// The first non-blank line of `text`, trimmed to fit a notice.
fn first_line(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(line.chars().take(MESSAGE_CHARS).collect())
}

/// Whether the event leaves the pane to whatever runs after the agent: `/clear` and an in-session
/// `/resume` also end a session, but start another in the same process right away.
fn ends_session(event: &Value) -> bool {
    event["hook_event_name"] == "SessionEnd" && !matches!(event["reason"].as_str(), Some("clear" | "resume"))
}

fn status_from_event(event: &Value) -> Option<AgentStatus> {
    Some(match event["hook_event_name"].as_str()? {
        "SessionStart" | "SessionEnd" => AgentStatus::Idle,
        "UserPromptSubmit" => AgentStatus::Working,
        "PermissionRequest" => AgentStatus::NeedsApproval,
        "Notification" => match event["notification_type"].as_str() {
            Some("permission_prompt") => AgentStatus::NeedsApproval,
            Some("idle_prompt" | "elicitation_dialog") => AgentStatus::NeedsInput,
            _ => return None,
        },
        // Codex asks questions through a tool; its hook is registered for that tool only.
        "PreToolUse" if event["tool_name"] == "request_user_input" => AgentStatus::NeedsInput,
        "Stop" => AgentStatus::Done,
        "StopFailure" => AgentStatus::Error,
        "Interrupt" => AgentStatus::Idle,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_register_every_hooked_event() {
        let settings: Value = serde_json::from_str(&hooks_settings(Path::new("/"), false)).unwrap();
        for event in HOOKED_EVENTS {
            let command = settings["hooks"][event][0]["hooks"][0]["command"].as_str().unwrap();
            assert!(command.contains(EVENTS_VAR), "{event}");
        }
        assert!(settings["statusLine"]["command"].as_str().unwrap().contains(claude_status_line::STATUS_VAR));
        assert_eq!(settings["wheelScrollAccelerationEnabled"], false);
        assert!(settings.get("env").is_none());
    }

    #[test]
    fn settings_can_blank_the_api_key_variables() {
        let settings: Value = serde_json::from_str(&hooks_settings(Path::new("/"), true)).unwrap();
        for var in API_KEY_VARS {
            assert_eq!(settings["env"][var], "", "{var}");
        }
    }

    #[test]
    fn only_a_real_exit_ends_the_agent() {
        let ends = |json: &str| serde_json::from_str(json).ok().is_some_and(|e| ends_session(&e));
        assert!(ends(r#"{"hook_event_name":"SessionEnd","reason":"prompt_input_exit"}"#));
        assert!(ends(r#"{"hook_event_name":"SessionEnd"}"#));
        assert!(!ends(r#"{"hook_event_name":"SessionEnd","reason":"clear"}"#));
        assert!(!ends(r#"{"hook_event_name":"SessionEnd","reason":"resume"}"#));
        assert!(!ends(r#"{"hook_event_name":"SessionStart","source":"clear"}"#));
    }

    #[test]
    fn a_shell_prompt_ends_an_agent_that_had_started() {
        let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
        agent.note_shell_prompt();
        assert!(!agent.ended(), "the prompt the agent is started from");
        agent.session_id = Some("s".into());
        agent.note_shell_prompt();
        assert!(agent.ended());

        // One a wrapper announced ends at the next prompt even if it never ran a hook.
        let mut agent = AgentEvents::create_dormant(Uuid::new_v4()).unwrap();
        (agent.ended, agent.announced) = (false, true);
        agent.note_shell_prompt();
        assert!(agent.ended());
    }

    #[test]
    fn keeps_the_first_line_of_what_the_agent_said() {
        let message = |json: &str| serde_json::from_str(json).ok().and_then(|e| message_from_event(&e));
        assert_eq!(
            message(
                r#"{"hook_event_name":"Stop","last_assistant_message":"\n  Done: 3 tests pass.\nDetails…"}"#
            )
            .as_deref(),
            Some("Done: 3 tests pass.")
        );
        assert_eq!(
            message(r#"{"hook_event_name":"Notification","message":"Claude needs your permission"}"#)
                .as_deref(),
            Some("Claude needs your permission")
        );
        assert_eq!(
            message(r#"{"hook_event_name":"StopFailure","error":"rate limited"}"#).as_deref(),
            Some("rate limited")
        );
        assert_eq!(message(r#"{"hook_event_name":"Stop"}"#), None);
        assert_eq!(message(r#"{"hook_event_name":"UserPromptSubmit","prompt":"hi"}"#), None);
        let long = format!(r#"{{"hook_event_name":"Stop","last_assistant_message":"{}"}}"#, "x".repeat(500));
        assert_eq!(message(&long).unwrap().chars().count(), MESSAGE_CHARS);
    }

    #[test]
    fn hands_over_a_finished_reply_whole_and_once() {
        let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
        agent.apply(r#"{"hook_event_name":"Stop","cwd":"/r","last_assistant_message":"Done.\nSee a.png"}"#);
        let reply = agent.take_reply().unwrap();
        assert_eq!((reply.text.as_str(), reply.cwd.as_deref()), ("Done.\nSee a.png", Some(Path::new("/r"))));
        assert!(agent.take_reply().is_none());
        agent.apply(r#"{"hook_event_name":"UserPromptSubmit","prompt":"more"}"#);
        assert!(agent.take_reply().is_none());
    }

    #[test]
    fn a_question_waits_until_something_answers_it() {
        let asks = r#"{"hook_event_name":"Stop","cwd":"/r","last_assistant_message":"Done.\n\nCommit it?"}"#;
        let asking = || {
            let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
            agent.apply(asks);
            agent
        };
        let mut agent = asking();
        agent.acknowledge_done();
        agent.apply(r#"{"hook_event_name":"Notification","notification_type":"idle_prompt"}"#);
        let waits = agent.question().map(|q| (q.text.as_str(), q.cwd.as_deref()));
        assert_eq!(waits, Some(("Commit it?", Some(Path::new("/r")))), "seen, not answered");
        assert_eq!(agent.status(), AgentStatus::NeedsInput);

        for event in [
            r#"{"hook_event_name":"UserPromptSubmit","prompt":"yes"}"#,
            r#"{"hook_event_name":"Stop","last_assistant_message":"Committed."}"#,
            r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"ls"}}"#,
            r#"{"hook_event_name":"SessionStart","source":"clear"}"#,
        ] {
            let mut agent = asking();
            agent.apply(event);
            assert!(agent.question().is_none(), "{event}");
        }
        for answer in
            [AgentEvents::note_user_input, AgentEvents::note_prompt_sent, AgentEvents::dismiss_question]
        {
            let mut agent = asking();
            answer(&mut agent);
            assert!(agent.question().is_none());
        }
    }

    #[test]
    fn summarises_permission_requests() {
        let event: Value = serde_json::from_str(
            r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"npm test\n","description":"Run tests"}}"#,
        )
        .unwrap();
        assert_eq!(request_from_event(&event).as_deref(), Some("Bash: npm test"));
        let plain: Value = serde_json::from_str(
            r#"{"hook_event_name":"PermissionRequest","tool_name":"WebSearch","tool_input":{}}"#,
        )
        .unwrap();
        assert_eq!(request_from_event(&plain).as_deref(), Some("WebSearch"));
    }

    /// Has `agent` ask permission for a Bash call with each of `inputs`.
    fn ask(agent: &mut AgentEvents, inputs: &[&str]) {
        for input in inputs {
            let event = r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":"#;
            agent.apply(&format!("{event}{input}}}"));
        }
    }

    #[test]
    fn a_request_can_be_answered_elsewhere_only_while_it_is_the_one_waiting() {
        let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
        ask(&mut agent, &[r#"{"command":"npm test"}"#]);
        let first = agent.ticket();
        assert!(first.is_some());
        agent.note_user_input();
        assert_eq!(agent.ticket(), None, "answered or touched in the pane");
        ask(&mut agent, &[r#"{"command":"npm test"}"#]);
        assert!(agent.ticket().is_some() && agent.ticket() != first, "asking again is another request");

        // The agent shows one of the two, and nothing says which.
        ask(&mut agent, &[r#"{"command":"ls"}"#]);
        assert_eq!(agent.ticket(), None);
        agent.note_user_input();
        ask(&mut agent, &[r#"{"command":"pwd"}"#]);
        assert_eq!(agent.ticket(), None, "the other one may still be on screen");

        let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
        ask(&mut agent, &[r#"{"command":"ls"}"#, r#"{"command":"pwd"}"#]);
        assert_eq!(agent.ticket(), None);
    }

    #[test]
    fn a_request_whose_summary_hides_something_is_answered_in_its_pane() {
        let long = format!(r#"{{"command":"echo {}"}}"#, "x".repeat(200));
        for input in [
            r#"{"command":"echo hi\nrm -rf build"}"#,
            r#"{"command":"ls","dangerouslyDisableSandbox":true}"#,
            r#"{"plan":"Do it"}"#,
            "{}",
            &long,
        ] {
            let mut agent = AgentEvents::create(Uuid::new_v4()).unwrap();
            ask(&mut agent, &[input]);
            assert_eq!(agent.status(), AgentStatus::NeedsApproval);
            assert_eq!(agent.ticket(), None, "{input}");
        }
    }

    #[test]
    fn a_request_is_answered_elsewhere_only_when_all_its_inputs_are_shown() {
        let says = |tool: &str, input: &str| {
            let event = format!(r#"{{"tool_name":"{tool}","tool_input":{input}}}"#);
            says_it_all(&serde_json::from_str(&event).unwrap())
        };
        assert!(says("Bash", r#"{"command":"ls","description":"List files","timeout":5000}"#));
        assert!(says("Bash", r#"{"command":"ls","dangerouslyDisableSandbox":false}"#));
        assert!(says("Read", r#"{"file_path":"/a"}"#));
        assert!(!says("Edit", r#"{"file_path":"/a","old_string":"x","new_string":"y"}"#));
        assert!(!says("Write", r#"{"file_path":"/a","content":"x"}"#));
        assert!(!says("mcp__api__call", r#"{"url":"https://a.b","method":"DELETE"}"#));
        assert!(!says("mcp__api__call", r#"{"url":"https://a.b","description":"x"}"#));
    }

    #[test]
    fn maps_hook_events_to_statuses() {
        let status = |json: &str| serde_json::from_str(json).ok().and_then(|e| status_from_event(&e));
        assert_eq!(status(r#"{"hook_event_name":"Stop"}"#), Some(AgentStatus::Done));
        assert_eq!(status(r#"{"hook_event_name":"UserPromptSubmit"}"#), Some(AgentStatus::Working));
        assert_eq!(
            status(r#"{"hook_event_name":"Notification","notification_type":"permission_prompt"}"#),
            Some(AgentStatus::NeedsApproval)
        );
        assert_eq!(status(r#"{"hook_event_name":"Notification","notification_type":"auth_success"}"#), None);
        assert_eq!(
            status(r#"{"hook_event_name":"PreToolUse","tool_name":"request_user_input"}"#),
            Some(AgentStatus::NeedsInput)
        );
        assert_eq!(status(r#"{"hook_event_name":"PreToolUse","tool_name":"Bash"}"#), None);
        assert_eq!(status(r#"{"hook_event_name":"Interrupt"}"#), Some(AgentStatus::Idle));
        assert_eq!(status("not json"), None);
    }
}
