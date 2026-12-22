use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

use eframe::egui::{self, Event, Modifiers, PointerButton, RawInput, Rect, Sense, pos2, vec2};

use super::*;
use crate::terminal::{Launch, SessionConfig};

fn feed(term: &mut Term<EventProxy>, text: &str) {
    let mut parser: Processor<StdSyncHandler> = Processor::new();
    parser.advance(term, text.as_bytes());
}

fn term_with(text: &str) -> Term<EventProxy> {
    let mut term = EventProxy::test_term(10, 4);
    feed(&mut term, text);
    term
}

fn at(line: i32, col: usize) -> Point {
    Point::new(Line(line), Column(col))
}

#[test]
fn select_all_takes_history_and_leaves_out_the_empty_rows() {
    let mut term = term_with("one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix");
    select_all(&mut term);
    assert_eq!(term.selection_to_string().as_deref(), Some("one\ntwo\nthree\nfour\nfive\nsix"));

    let mut short = term_with("one\r\ntwo");
    select_all(&mut short);
    assert_eq!(short.selection_to_string().as_deref(), Some("one\ntwo"));
}

#[test]
fn a_click_selects_nothing_and_a_shift_click_selects_from_it() {
    let mut term = term_with("hello\r\nworld");
    term.selection = Some(Selection::new(SelectionType::Simple, at(0, 1), Side::Left));
    assert!(!has_selection(&term));
    assert_eq!(term.selection_to_string(), None);

    extend(&mut term, at(1, 1), Side::Right);
    assert!(has_selection(&term));
    assert_eq!(term.selection_to_string().as_deref(), Some("ello\nwo"));
    // Again, on the other side of where it started.
    extend(&mut term, at(0, 0), Side::Left);
    assert_eq!(term.selection_to_string().as_deref(), Some("h"));
}

#[test]
fn the_start_stays_on_its_line_as_output_scrolls() {
    let mut term = term_with("one\r\ntwo\r\nthree\r\nfour");
    term.selection = Some(Selection::new(SelectionType::Simple, at(1, 0), Side::Left));
    feed(&mut term, "\r\nfive\r\nsix");
    extend(&mut term, at(0, 4), Side::Right);
    assert_eq!(term.selection_to_string().as_deref(), Some("two\nthree"));
}

/// Clicks and drags through egui, on a pane of 10-point cells showing `text`.
struct Mouse {
    ctx: egui::Context,
    session: TerminalSession,
    time: f64,
}

impl Mouse {
    fn new(text: &str) -> Self {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        let config = SessionConfig {
            pane: uuid::Uuid::new_v4(),
            cwd: &std::env::temp_dir(),
            launch: Launch::Command("sleep 5"),
            shell: "/bin/sh",
            cursor: crate::model::CursorShape::Block,
            scrollback_lines: 100,
            theme: &theme,
            agent_renderer: Default::default(),
            agent_hide_api_keys: false,
        };
        let session = TerminalSession::spawn(config, None, Default::default(), &ctx).unwrap();
        feed(&mut session.term.lock(), text);
        Self { ctx, session, time: 0.0 }
    }

    fn frame(&mut self, modifiers: Modifiers, events: Vec<Event>) {
        self.time += 0.02;
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0));
        let events = [vec![Event::ModifiersChanged(modifiers)], events].concat();
        let input =
            RawInput { screen_rect: Some(rect), time: Some(self.time), events, ..Default::default() };
        let session = &mut self.session;
        let mut output = self.ctx.run_ui(input, |ui| {
            let response = ui.interact(rect, egui::Id::unique("pane"), Sense::click_and_drag());
            let grid = Grid { origin: rect.min, cell: vec2(10.0, 10.0), text_offset: 0.0 };
            handle(&response, session, grid, (40, 20));
        });
        output.textures_delta.clear();
    }

    /// Presses at column `from` of the first row, moves to column `to` and lets go.
    fn press(&mut self, from: usize, to: usize, modifiers: Modifiers) {
        // Clear of the last click, so two aren't taken for a double click.
        self.time += 2.0;
        let at = |col: usize| pos2(col as f32 * 10.0 + 1.0, 5.0);
        let button = |col, pressed| Event::PointerButton {
            pos: at(col),
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.frame(modifiers, vec![Event::PointerMoved(at(from))]);
        self.frame(modifiers, vec![button(from, true)]);
        if from != to {
            self.frame(modifiers, vec![Event::PointerMoved(at(to))]);
            self.frame(modifiers, vec![Event::PointerMoved(at(to))]);
        }
        self.frame(modifiers, vec![button(to, false)]);
    }

    fn selected(&self) -> Option<String> {
        self.session.term.lock().selection_to_string()
    }
}

#[test]
fn shift_clicks_and_shift_drags_move_the_end_of_the_selection() {
    let mut mouse = Mouse::new("0123456789abcdef");
    mouse.press(2, 2, Modifiers::NONE);
    assert_eq!(mouse.selected(), None);
    mouse.press(5, 5, Modifiers::SHIFT);
    assert_eq!(mouse.selected().as_deref(), Some("234"));
    mouse.press(8, 12, Modifiers::SHIFT);
    assert_eq!(mouse.selected().as_deref(), Some("23456789ab"));
    mouse.press(4, 6, Modifiers::NONE);
    assert_eq!(mouse.selected().as_deref(), Some("45"), "a plain drag starts over");
}

#[test]
fn in_a_program_that_takes_the_mouse_a_shift_drag_starts_over() {
    let mut mouse = Mouse::new("\x1b[?1000h0123456789abcdef");
    mouse.press(2, 4, Modifiers::SHIFT);
    assert_eq!(mouse.selected().as_deref(), Some("23"));
    mouse.press(8, 12, Modifiers::SHIFT);
    assert_eq!(mouse.selected().as_deref(), Some("89ab"));
}
