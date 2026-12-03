//! What Settings → Keyboard calls each command, and the group it lists it under.

pub const GROUPS: &[&str] = &["General", "Agents", "Tabs", "Panes", "Terminal", "Editor"];

/// The group `command` is listed under, one of [`GROUPS`].
pub fn group(command: &str) -> &'static str {
    match command.split('.').next() {
        Some("tab") => "Tabs",
        Some("pane") => "Panes",
        Some("terminal") => "Terminal",
        Some("agent") | Some("attention") => "Agents",
        Some("editor") => "Editor",
        _ => "General",
    }
}

/// `command` in words; the command's own name for one this table doesn't know.
pub fn label(command: &'static str) -> &'static str {
    match command {
        "editor.copy_line_up" => "Copy line up",
        "editor.copy_line_down" => "Copy line down",
        "editor.cursor_above" => "Add cursor above",
        "editor.cursor_below" => "Add cursor below",
        "editor.select_all_matches" => "Select every match",
        "editor.delete_line" => "Delete line",
        "editor.format" => "Format document",
        "editor.peek_definition" => "Peek definition",
        "editor.move_line_up" => "Move line up",
        "editor.move_line_down" => "Move line down",
        "editor.select_next" => "Select the next match",
        "editor.undo_cursor" => "Undo the last cursor",
        "editor.toggle_comment" => "Toggle line comment",
        "editor.go_to_line" => "Go to line",
        "editor.split" => "Split editor",
        "editor.definition" => "Go to definition",
        "editor.command_palette" => "Command palette in the Code view",
        "palette.toggle" => "Command palette",
        "palette.prompts" => "Prompt library",
        "palette.files" => "Open file in the repo",
        "tab.move_left" => "Move tab left",
        "tab.move_right" => "Move tab right",
        "tab.new_agent_worktree" => "New Claude session in worktree",
        "tab.new_agent" => "New Claude session",
        "tab.new" => "New tab",
        "tab.reopen" => "Reopen closed tab",
        "tab.previous" => "Previous tab",
        "tab.next" => "Next tab",
        "tab.close" => "Close tab",
        "pane.swap_left" => "Swap pane left",
        "pane.swap_right" => "Swap pane right",
        "pane.swap_up" => "Swap pane up",
        "pane.swap_down" => "Swap pane down",
        "pane.focus_left" => "Focus pane left",
        "pane.focus_right" => "Focus pane right",
        "pane.focus_up" => "Focus pane up",
        "pane.focus_down" => "Focus pane down",
        "pane.zoom" => "Zoom pane",
        "pane.split_down" => "Split pane down",
        "pane.split_right" => "Split pane right",
        "pane.close" => "Close pane",
        "attention.next" => "Next pane needing attention",
        "file.save" => "Save file",
        "panel.toggle" => "Toggle sidebar",
        "search.files" => "Search in files",
        "panel.library" => "Skills, prompts and MCP servers",
        "search.terminals" => "Search all terminals",
        "view.toggle" => "Switch between code and terminals",
        "view.dock" => "Terminal panel under the editor",
        "view.terminals" => "Show terminals",
        "view.code" => "Show code",
        "settings.open" => "Settings",
        "find.open" => "Find in terminal or file",
        "agent.queue_prompt" => "Queue a prompt for the agent",
        "agent.overview" => "Agents overview",
        "inbox.open" => "Notifications",
        "agent.last_turn" => "Last turn's changes",
        "agent.permissions" => "Agent permissions for the repo",
        "agent.brief" => "Task brief for the agent",
        "agent.broadcast" => "Send a prompt to several panes",
        "terminal.clear" => "Clear terminal",
        "terminal.prompt_up" => "Scroll to previous prompt",
        "terminal.prompt_down" => "Scroll to next prompt",
        "tab.select_1" => "Select tab 1",
        "tab.select_2" => "Select tab 2",
        "tab.select_3" => "Select tab 3",
        "tab.select_4" => "Select tab 4",
        "tab.select_5" => "Select tab 5",
        "tab.select_6" => "Select tab 6",
        "tab.select_7" => "Select tab 7",
        "tab.select_8" => "Select tab 8",
        "tab.select_9" => "Select tab 9",
        "font.bigger" => "Bigger text",
        "font.smaller" => "Smaller text",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::DEFAULTS;

    #[test]
    fn every_command_has_a_label_and_a_listed_group() {
        for (command, _) in DEFAULTS {
            assert_ne!(label(command), *command, "{command} has no label");
            assert!(GROUPS.contains(&group(command)), "{command}");
        }
    }
}
