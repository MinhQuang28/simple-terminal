use alacritty_terminal::vte::ansi::{ClearMode, Handler};
use eframe::egui::{Align, Color32, Label, Layout, Rect, RichText, Ui, UiBuilder, vec2};
use uuid::Uuid;

use super::Action;
use super::context_menu::{Item, divider, submenu};
use super::icons::Icon;
use super::widgets::muted;
use crate::model::{PaneKind, SplitDir};
use crate::terminal::TerminalSession;
use crate::terminal::last_text_line;

/// Right-click menu of a terminal pane.
pub fn pane_menu(
    ui: &mut Ui,
    session: &mut TerminalSession,
    tab: Uuid,
    pane: Uuid,
    actions: &mut Vec<Action>,
) {
    let selection = session.term.lock().selection_to_string();
    if Item::new(Icon::Copy, "Copy").keys("⌘C").enabled(selection.is_some()).clicked(ui)
        && let Some(text) = selection
    {
        ui.ctx().copy_text(text);
    }
    let output = session.last_output();
    if Item::new(Icon::Terminal, "Copy last output").enabled(output.is_some()).clicked(ui)
        && let Some(text) = output
    {
        ui.ctx().copy_text(text);
    }
    if Item::new(Icon::Paste, "Paste").keys("⌘V").clicked(ui) {
        ui.ctx().send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaste);
    }
    if session.is_agent() && Item::new(Icon::Attach, "Attach files…").command("agent.attach").clicked(ui) {
        actions.push(Action::PickAttachments);
    }
    if Item::new(Icon::SelectAll, "Select all").command("terminal.select_all").clicked(ui) {
        session.select_all();
    }
    divider(ui);
    let split = |dir, kind| Action::Split { dir, kind };
    if Item::new(Icon::SplitRight, "Split right").command("pane.split_right").clicked(ui) {
        actions.push(split(SplitDir::Right, PaneKind::Shell));
    }
    if Item::new(Icon::SplitDown, "Split down").command("pane.split_down").clicked(ui) {
        actions.push(split(SplitDir::Down, PaneKind::Shell));
    }
    submenu(ui, Icon::Agent, "Split with Claude", |ui| {
        if Item::new(Icon::SplitRight, "Right").clicked(ui) {
            actions.push(split(SplitDir::Right, PaneKind::Agent));
        }
        if Item::new(Icon::SplitDown, "Down").clicked(ui) {
            actions.push(split(SplitDir::Down, PaneKind::Agent));
        }
    });
    if Item::new(Icon::Zoom, "Zoom pane").command("pane.zoom").clicked(ui) {
        actions.push(Action::ToggleZoom);
    }
    divider(ui);
    if Item::new(Icon::Eraser, "Clear scrollback").clicked(ui) {
        session.term.lock().clear_screen(ClearMode::Saved);
    }
    if Item::new(Icon::Restart, "Restart").clicked(ui) {
        actions.push(Action::RestartPane(pane));
    }
    divider(ui);
    if Item::new(Icon::Close, "Close pane").command("pane.close").danger().clicked(ui) {
        actions.push(Action::ClosePane { tab, pane });
    }
}

/// Longest output line quoted in the exit bar, in characters.
const EXIT_LINE_CHARS: usize = 120;

/// "Process exited", or for a failure its exit code or signal and the last line it printed, so
/// a command that dies at launch (not found, bad flag) explains itself under the bar.
fn exit_summary(session: &TerminalSession) -> String {
    use std::os::unix::process::ExitStatusExt;
    let Some(status) = session.exit_status.filter(|s| !s.success()) else {
        return "Process exited".into();
    };
    let reason = match (status.code(), status.signal()) {
        (Some(code), _) => format!("Exited with code {code}"),
        (None, Some(signal)) => format!("Killed by signal {signal}"),
        (None, None) => "Process exited".into(),
    };
    match last_text_line(&session.term.lock()) {
        Some(line) if line.chars().count() > EXIT_LINE_CHARS => {
            format!("{reason} · {}…", line.chars().take(EXIT_LINE_CHARS).collect::<String>())
        }
        Some(line) => format!("{reason} · {line}"),
        None => reason,
    }
}

pub fn exited_overlay(
    ui: &mut Ui,
    rect: Rect,
    session: &TerminalSession,
    tab: Uuid,
    pane: Uuid,
    actions: &mut Vec<Action>,
) {
    // A button's height with `space::S` above and below it.
    let height = super::buttons::BUTTON_HEIGHT + 2.0 * super::design::space::S;
    let bar = Rect::from_min_max(rect.left_bottom() - vec2(0.0, height), rect.right_bottom());
    ui.painter().rect_filled(bar, 0.0, Color32::from_black_alpha(200));
    let mut bar_ui =
        ui.new_child(UiBuilder::new().max_rect(bar.shrink(super::design::space::S)).layout(Layout::left_to_right(Align::Center)));
    // Buttons first, from the right, so a long message truncates to the space they leave.
    bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = super::design::space::S;
        if super::buttons::button(ui, "Close", super::buttons::Tone::Secondary).clicked() {
            actions.push(Action::ClosePane { tab, pane });
        }
        if super::buttons::button(ui, "Restart", super::buttons::Tone::Primary).clicked() {
            actions.push(Action::RestartPane(pane));
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(exit_summary(session)).color(muted(ui))).truncate());
        });
    });
}
