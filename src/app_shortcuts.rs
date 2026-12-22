use eframe::egui;

use crate::app::RepodeckApp;
use crate::editor::EditorCommand;
use crate::ui::Action;
use crate::ui::palette::Palette;
use crate::ui::workspace::pane_widget_id;

/// Global commands whose keys a file tab uses for its editor (⌘D, ⌘⌥↑, ⌘⇧P, ⌘↑…); ⌘W and
/// the rest still work there.
pub(crate) const CODE_TAKES: &[&str] =
    &["pane.split_", "pane.focus_", "pane.swap_", "palette.prompts", "terminal."];

impl RepodeckApp {
    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        // The peek overlay covers the workspace; shortcuts would act on the tab beneath it.
        if self.dialog.is_some() || self.peek.is_some() {
            return;
        }
        if self.settings_open && crate::ui::settings::recording_key(ctx) {
            return;
        }

        // ⌘K without Shift clears the focused terminal (handled by the pane).
        let keys = crate::keymap_hint::active();
        // The terminal panel under an editor takes the terminals' keys while one of its panes has focus.
        let code = self.code_view() && self.dock_focus(ctx).is_none();
        // The Git view has no panes for the pane keys either.
        let no_panes = code || self.git_view();
        // A file tab's editor keys go first, so ⌘⇧K deletes a line and ⌘D selects the next match
        // there instead of opening the palette or splitting a pane.
        if code {
            self.code_shortcuts(ctx, actions);
        }
        if keys.pressed(ctx, "palette.toggle") {
            self.palette = if self.palette.is_none() { Some(Palette::default()) } else { None };
        }
        if self.palette.is_some() {
            return;
        }
        let select_all = self.terminal_has_keyboard(ctx);
        // Pane keys have no panes to act on in a file tab, and editor keys none in the terminals.
        let skip: Vec<&str> = crate::keymap::DEFAULTS
            .iter()
            .map(|(command, _)| *command)
            .filter(|command| {
                *command == "palette.toggle"
                    || command.starts_with("editor.")
                    || (*command == "terminal.select_all" && !select_all)
                    || (no_panes && CODE_TAKES.iter().any(|taken| command.starts_with(taken)))
            })
            .collect();
        let fired = keys.fired(ctx, &skip);
        for command in fired {
            actions.extend(self.command_actions(command).unwrap_or_default());
        }
    }

    /// Whether typing goes to a terminal pane rather than a text field, whose own ⌘A selects its
    /// text.
    fn terminal_has_keyboard(&self, ctx: &egui::Context) -> bool {
        let focused = ctx.memory(|m| m.focused());
        !self.settings_open
            && self.terminal_pane(ctx).is_some_and(|pane| focused.is_none_or(|id| id == pane_widget_id(pane)))
    }

    /// A file tab's keys: editor commands for the editor, and the view's own: format, split,
    /// go to line, the command palette.
    fn code_shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let keys = crate::keymap_hint::active();
        if self.palette.is_some() {
            if keys.pressed(ctx, "editor.command_palette") {
                self.palette = None;
            }
            return;
        }
        let skip: Vec<&str> = crate::keymap::DEFAULTS
            .iter()
            .map(|(command, _)| *command)
            .filter(|command| !command.starts_with("editor."))
            .collect();
        for command in keys.fired(ctx, &skip) {
            match command {
                "editor.format" => actions.push(Action::FormatActiveFile),
                "editor.go_to_line" => actions.push(Action::OpenGoToLine),
                "editor.split" => actions.push(Action::ToggleSplitEditor),
                "editor.command_palette" => self.palette = Some(Palette::default()),
                other => self.editor_commands.extend(EditorCommand::from_name(other)),
            }
        }
    }
}
