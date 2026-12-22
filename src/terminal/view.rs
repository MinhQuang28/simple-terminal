use std::path::Path;
use std::time::Duration;

use alacritty_terminal::term::TermMode;
use eframe::egui::{
    self, Event, EventFilter, FocusDirection, Id, ImeEvent, Response, Sense, Stroke, StrokeKind, Ui,
    vec2,
};

use super::drag_scroll::DragScroll;
use super::find::{self, FindState};
use super::image_hover::{self, HoverImage};
use super::image_preview;
use super::reply_strip;
use super::input::{key_to_bytes, paste_bytes};
use super::links::{IsPane, Link};
use super::mouse::{self, MouseReportState};
use super::prompt_click::PromptClick;
use super::render::{self, CursorState, Grid};
use super::render_cache::PaintCache;
use super::scroll::{self, ScrollState};
use super::selection;
use super::session::{Presence, TerminalSession};
use super::snapshot::Frame;
use super::style::TerminalStyle;
use super::view_chrome::{
    LinkCache, cursor_visible, exit_badge, follow_link, hover_link, report_focus, starting_indicator,
};

const BELL_FLASH: Duration = Duration::from_millis(150);
/// How soon a pane showing a stale frame tries again to capture the terminal.
const REFRESH_RETRY: Duration = Duration::from_millis(8);

/// Per-view UI state, kept on the session between frames.
#[derive(Default)]
pub struct ViewState {
    scroll: ScrollState,
    mouse: MouseReportState,
    prompt_click: PromptClick,
    find: FindState,
    preedit: String,
    /// Focus state last sent to the program, when it asked to be told.
    reported_focus: Option<bool>,
    /// egui time of the last keystroke; the cursor stays solid right after typing.
    last_input: f64,
    pub(super) paint: PaintCache,
    link: LinkCache,
    hover_image: Option<HoverImage>,
    drag_scroll: DragScroll,
}

/// What a frame of the terminal view produced for its caller.
pub struct Shown {
    pub response: Response,
    /// A file the user ⌘-clicked, to open in an editor.
    pub open_file: Option<Link>,
}

/// Draws `session` filling the available space and routes keyboard/mouse input to it. Paths in
/// the output resolve against `cwd`.
/// Clears `session`'s screen and history (`terminal.clear`, ⌘K) and shows its bottom.
pub fn clear(session: &mut TerminalSession) {
    session.clear_scrollback();
    session.view.scroll = ScrollState::default();
}

/// Opens `session`'s find bar on `query` at its first match from `line` on.
pub fn reveal_match(
    session: &mut TerminalSession,
    query: &str,
    options: crate::find_box::FindOptions,
    line: i32,
) {
    session.view.find.reveal(query, options, line);
}

/// Asks the next focused terminal pane to open its find bar.
pub fn request_find(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(find_request_id(), true));
}

fn find_request_id() -> Id {
    Id::unique("terminal-find-request")
}

pub fn show(
    ui: &mut Ui,
    session: &mut TerminalSession,
    id: Id,
    style: &TerminalStyle<'_>,
    cwd: &Path,
    is_pane: IsPane,
) -> Shown {
    let rect = ui.available_rect_before_wrap();
    // egui already turned this frame's arrow/Tab presses into a focus move before the lock filter
    // below could exist (it only takes effect one frame after focus); a terminal keeps those keys.
    if ui.memory(|m| m.has_focus(id)) {
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    let response = ui.interact(rect, id, Sense::click_and_drag());
    ui.advance_cursor_after_rect(rect);
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    session.sync_theme(style.theme);

    let painter = ui.painter_at(rect);
    let (cell, text_offset) = render::metrics(&painter, style);
    let inner = rect.shrink(style.padding);
    let cols = (inner.width() / cell.x).floor().max(1.0) as u16;
    let rows = (inner.height() / cell.y).floor().max(1.0) as u16;
    session.resize(cols, rows);

    if let Some(text) = session.process_events() {
        ui.ctx().copy_text(text);
    }

    let mut state = std::mem::take(&mut session.view);
    let focused = response.has_focus();
    let watched = focused && ui.input(|i| i.focused);
    session.set_presence(if watched { Presence::Focused } else { Presence::Visible });
    if focused && ui.data_mut(|d| d.remove_temp::<bool>(find_request_id())).is_some() {
        state.find.open = true;
    }
    if focused {
        ui.memory_mut(|m| {
            let filter =
                EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            m.set_focus_lock_filter(id, filter);
        });
        if handle_keyboard(ui, session, &mut state, style) {
            state.last_input = ui.input(|i| i.time);
            session.note_user_input();
        }
    }
    // The previous frame's mode; reading the live one would wait on the PTY thread.
    let mode = session.frame.mode;
    report_focus(ui, session, mode, focused, &mut state.reported_focus);
    let band_height = |frame: &Frame| frame.band_rows as f32 * cell.y;
    let grid = Grid { origin: inner.min + vec2(0.0, band_height(&session.frame)), cell, text_offset };
    match response.hover_pos() {
        Some(pointer) => scroll::handle_wheel(ui, session, &mut state.scroll, grid, pointer),
        None => scroll::scroll_scrollback(ui, session, &mut state.scroll, 0.0),
    }
    if mode.contains(TermMode::ALT_SCREEN) {
        state.scroll.clear_pixel_offset();
    }

    painter.rect_filled(rect, 0.0, style.theme.background.color());
    let cursor_state = CursorState { focused, visible: cursor_visible(ui, style, focused, state.last_input) };
    if !session.frame.refresh(&session.term, style.theme, anchored(session, style)) {
        ui.ctx().request_repaint_after(REFRESH_RETRY);
    }
    // The capture may have moved the scroll position itself (keeping an anchored view still), so
    // a sub-line offset left past either end is dropped as wheel scrolling would drop it.
    let frame = &session.frame;
    state.scroll.clamp_remainder(frame.display_offset, frame.history_size.saturating_sub(frame.band_rows));
    // Placed from the frame just captured, so content that grew this frame still lands in view.
    let shift = state.scroll.pixel_offset(cell.y) + band_height(&session.frame);
    let grid = Grid { origin: inner.min + vec2(0.0, shift), ..grid };
    let preedit = focused.then_some(state.preedit.as_str());
    let cursor_rect =
        render::paint(&painter, grid, style, &session.frame, &mut state.paint, cursor_state, preedit);
    if !scroll::overlay(ui, session, &mut state.scroll, rect, id)
        && !mouse::report(ui, &response, session, mode, grid, (cols, rows), &mut state.mouse)
    {
        state.drag_scroll.step(ui, &response, session, &mut state.scroll, grid);
        selection::handle(&response, session, grid, (cols, rows));
        // A plain click in an agent's prompt box moves its caret there, as in a text field.
        if response.clicked()
            && session.is_agent()
            && !ui.input(|i| i.modifiers.any())
            && let Some(pos) = response.interact_pointer_pos()
        {
            state.prompt_click.click(&session.frame, grid, pos, ui.input(|i| i.time));
        }
        if style.copy_on_select
            && (response.drag_stopped()
                || response.double_clicked()
                || response.triple_clicked()
                || (response.clicked() && ui.input(|i| i.modifiers.shift)))
            && let Some(text) = session.term.lock().selection_to_string()
        {
            ui.ctx().copy_text(text);
        }
    }
    if state.prompt_click.step(session, ui.input(|i| i.time)) {
        ui.ctx().request_repaint_after(REFRESH_RETRY);
    }
    exit_badge(ui, session, rect, style);
    starting_indicator(ui, session, rect);
    let hovered = hover_link(ui, &response, session, &mut state.link, grid, (cols, rows), cwd, is_pane);
    let linked = hovered.as_ref().and_then(|span| image_hover::target(span, grid));
    let open_file = hovered.filter(|_| response.clicked()).and_then(|span| follow_link(span.link));
    let mut prompt = image_preview::prompt_rows(&session.frame, grid);
    let pasted = image_preview::overlay(ui, session, rect, &mut prompt, &response);
    let replied = reply_strip::overlay(ui, &mut session.reply_images, rect, prompt, cwd, &response);
    image_hover::show(ui, &mut state.hover_image, replied.or(pasted).or(linked), rect);
    if state.find.open {
        find::overlay(ui, session, &mut state.find, rect, grid, &response, style);
    }
    if let Some(at) = session.bell_at.filter(|at| at.elapsed() < BELL_FLASH) {
        painter.rect_stroke(rect, 0.0, Stroke::new(2.0, style.theme.accent()), StrokeKind::Inside);
        ui.ctx().request_repaint_after(BELL_FLASH - at.elapsed());
    }

    if focused {
        ui.output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                purpose: egui::IMEPurpose::Terminal,
                rect,
                cursor_rect,
                should_interrupt_composition: false,
            });
        });
    }
    session.view = state;
    Shown { response, open_file }
}

/// Whether the pane's content is kept against its bottom edge, with history filling in above:
/// Claude's classic renderer draws its prompt box right under the conversation, which would
/// otherwise walk down the pane until the screen fills. (The frame itself leaves full-screen
/// programs alone.)
pub(super) fn anchored(session: &TerminalSession, style: &TerminalStyle<'_>) -> bool {
    style.agent_prompt_at_bottom && session.is_agent()
}

/// Returns whether anything was sent to the PTY.
fn handle_keyboard(
    ui: &Ui,
    session: &mut TerminalSession,
    state: &mut ViewState,
    style: &TerminalStyle<'_>,
) -> bool {
    let events = ui.input(|i| i.events.clone());
    let mode = session.frame.mode;
    let mut typed = false;
    let pasting = events.iter().any(|e| matches!(e, Event::Paste(_) | Event::PasteImage(_)));
    let copied_files = if pasting { crate::pasteboard_files::copied() } else { Vec::new() };
    // Option+key with Meta enabled sends Esc+key; the composed character egui also reports for
    // the same press (e.g. ∂ for ⌥D) is dropped.
    let mut skip_text = false;
    for event in events {
        let bytes = match event {
            Event::Text(_) if std::mem::take(&mut skip_text) => None,
            Event::Text(text) => Some(text.into_bytes()),
            Event::Key { key, pressed: true, modifiers, .. }
                if style.option_as_meta
                    && modifiers.alt
                    && !modifiers.ctrl
                    && !modifiers.command
                    && key.name().len() == 1 =>
            {
                skip_text = true;
                let name = key.name();
                let c = if modifiers.shift { name.to_uppercase() } else { name.to_lowercase() };
                Some(format!("\x1b{c}").into_bytes())
            }
            // Backspace/Delete over a selection in an agent's prompt box erase what it covers.
            Event::Key {
                key: egui::Key::Backspace | egui::Key::Delete, pressed: true, modifiers, ..
            } if modifiers.is_none() && state.prompt_click.erase_selection(session, ui.input(|i| i.time)) => {
                typed = true;
                None
            }
            Event::Key { key, pressed: true, modifiers, .. } => key_to_bytes(key, modifiers, mode),
            // Files copied in Finder come with only their names as text (or an icon as image).
            Event::Paste(_) | Event::PasteImage(_) if !copied_files.is_empty() => {
                session.paste_files(&copied_files, ui.ctx());
                typed = true;
                None
            }
            Event::Paste(text) => Some(paste_bytes(&text, mode)),
            // An image with no text alongside it (screenshots, "Copy Image"), pasted as a path.
            Event::PasteImage(image) => {
                session.paste_image(image, ui.ctx());
                typed = true;
                None
            }
            Event::Copy | Event::Cut => {
                if let Some(text) = session.term.lock().selection_to_string() {
                    ui.ctx().copy_text(text);
                }
                None
            }
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                state.preedit = text;
                None
            }
            Event::Ime(ImeEvent::Commit(text)) => {
                state.preedit.clear();
                Some(text.into_bytes())
            }
            _ => None,
        };
        if let Some(bytes) = bytes.filter(|b| !b.is_empty()) {
            session.send_input(bytes);
            typed = true;
        }
    }
    // Skips the lock, which may wait on the PTY thread mid-parse, when there's nothing to undo.
    let frame = &session.frame;
    if typed && (frame.has_selection || frame.display_offset > 0 || state.scroll.remainder != 0.0) {
        let mut term = session.term.lock();
        term.selection = None;
        state.scroll.snap_to_bottom(&mut term);
    }
    typed
}
