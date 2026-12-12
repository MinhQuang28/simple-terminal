// Repodeck's OpenCode plugin: the terminal UI part, which runs in the pane's own OpenCode process
// and so sees REPODECK_AGENT_EVENTS, the pane's event file. (A server part would run in the one
// server every OpenCode on the machine shares.) Appends one JSON line per lifecycle event of the
// session the pane shows, shaped like Claude Code's hook payloads so Repodeck parses both alike.
import { appendFileSync } from "node:fs";
import { Plugin } from "@opencode/plugin/tui";

export default Plugin.define({
  id: "repodeck.events",
  setup(context) {
    const path = process.env.REPODECK_AGENT_EVENTS;
    if (!path) return;
    const emit = (hook_event_name, session_id, extra = {}) => {
      try {
        appendFileSync(path, JSON.stringify({ hook_event_name, session_id, ...extra }) + "\n");
      } catch (_) {}
    };
    // Sub-agents run in sessions of their own, under the one the user talks to.
    const parents = new Map();
    const rootOf = (id) => {
      for (let depth = 0; depth < 16; depth++) {
        const parent = parents.get(id) ?? context.data.session.get(id)?.parentID;
        if (!parent) break;
        id = parent;
      }
      return id;
    };
    let shown = null;
    let prompt = "";
    let reply = "";
    // The server streams every session's events; the pane's session is the one on screen. Back
    // on the home screen it stays the last one shown, which may still be working.
    const follow = () => {
      const route = context.ui.router.current();
      // While `--continue` looks for the last session, the route names a placeholder.
      const real = route?.type === "session" && route.sessionID.startsWith("ses");
      const id = real ? rootOf(route.sessionID) : null;
      if (!id || id === shown) return;
      shown = id;
      prompt = reply = "";
      emit("SessionStart", id);
      if (context.data.session.status(id) === "running") emit("UserPromptSubmit", id);
    };
    const handle = ({ type, data = {} }) => {
      if (type === "session.created" && data.parentID) parents.set(data.sessionID, data.parentID);
      follow();
      const session = data.sessionID ?? data.form?.sessionID;
      // A sub-agent's turns are part of its parent's, but its questions are the pane's to answer.
      const asks = type === "permission.asked" || type === "form.created";
      if (!shown || (asks ? rootOf(session) : session) !== shown) return;
      switch (type) {
        case "session.inbox.enqueued":
          if (data.item?.type === "user") prompt = data.item.payload?.text ?? "";
          return;
        case "session.text.ended":
          reply = data.text ?? "";
          return;
        case "session.execution.started":
          reply = "";
          return emit("UserPromptSubmit", shown, { prompt });
        case "session.execution.succeeded":
          return emit("Stop", shown, { last_assistant_message: reply });
        case "session.execution.interrupted":
          return emit("Interrupt", shown);
        case "session.execution.failed":
          return emit("StopFailure", shown, { error: String(data.error?.message || data.error?.type || "error") });
        case "permission.asked":
          return emit("PermissionRequest", shown, {
            tool_name: data.action || "Permission",
            tool_input: { description: data.message || (data.resources || []).join(" ") },
          });
        case "form.created":
          return emit("Notification", shown, {
            notification_type: "elicitation_dialog",
            message: data.form?.title || "Question",
          });
      }
    };
    emit("SessionStart", null);
    // `--continue` opens straight into a session, whose events stopped before this TUI existed.
    follow();
    const stop = context.data.listen(({ details }) => {
      try {
        handle(details);
      } catch (_) {}
    });
    let ended = false;
    const end = () => {
      if (ended) return;
      ended = true;
      stop();
      emit("SessionEnd", shown);
    };
    // appendFileSync is synchronous, so the exit handler gets its line out.
    process.once("exit", end);
    return end;
  },
});
