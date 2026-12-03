use eframe::egui::{Context, Event, Key, Modifiers, RawInput};

use super::{Change, page, recording, set_recording};
use crate::keymap::{Keymap, parse};

/// One frame of the page with `key` pressed and let go; returns what the page reports.
fn press(ctx: &Context, key: Key, modifiers: Modifiers) -> Option<(&'static str, Change)> {
    // Without the release egui takes the next press of the key for a repeat.
    let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    let mut change = None;
    let input = RawInput { events: vec![event(true), event(false)], ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| change = page(ui, &Keymap::default()));
    output.textures_delta.clear();
    change
}

#[test]
fn the_next_chord_becomes_the_recording_commands_keys() {
    let ctx = Context::default();
    let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };

    // Nothing is recording: a chord is just a key press.
    assert_eq!(press(&ctx, Key::E, cmd | Modifiers::SHIFT), None);

    set_recording(&ctx, Some("view.toggle"));
    assert_eq!(press(&ctx, Key::E, Modifiers::NONE), None, "a bare key isn't a shortcut");
    assert_eq!(press(&ctx, Key::SuperLeft, cmd), None, "nor is ⌘ going down");
    assert_eq!(recording(&ctx), Some("view.toggle"), "still waiting for a chord");

    let keys = parse("cmd+shift+e").unwrap();
    assert_eq!(press(&ctx, Key::E, cmd | Modifiers::SHIFT), Some(("view.toggle", Change::Add(keys))));
    assert_eq!(recording(&ctx), None);
}

#[test]
fn esc_keeps_the_current_keys() {
    let ctx = Context::default();
    set_recording(&ctx, Some("tab.new"));
    assert_eq!(press(&ctx, Key::Escape, Modifiers::NONE), None);
    assert_eq!(recording(&ctx), None);
}

#[test]
fn a_key_macos_keeps_is_refused_and_recording_goes_on() {
    let ctx = Context::default();
    let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
    set_recording(&ctx, Some("tab.new"));
    assert_eq!(press(&ctx, Key::H, cmd), None);
    assert_eq!(recording(&ctx), Some("tab.new"));
}

#[test]
fn a_key_already_bound_to_the_command_is_not_added_twice() {
    let ctx = Context::default();
    let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
    set_recording(&ctx, Some("tab.new"));
    assert_eq!(press(&ctx, Key::T, cmd), None, "⌘T is tab.new's key already");
    assert_eq!(recording(&ctx), None);
}
