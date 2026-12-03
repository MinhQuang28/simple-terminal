use super::*;

fn key(text: &str) -> KeyboardShortcut {
    parse(text).unwrap()
}

#[test]
fn every_key_survives_the_trip_through_keys_json() {
    for held in [Modifiers::COMMAND, Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT] {
        for &logical in Key::ALL {
            let shortcut = KeyboardShortcut::new(held, logical);
            assert_eq!(parse(&to_text(&shortcut)), Some(shortcut), "{}", to_text(&shortcut));
        }
    }
    assert_eq!(to_text(&key("cmd+shift+k")), "cmd+shift+k");
    assert_eq!(to_text(&key("ctrl+`")), "ctrl+backtick");
}

#[test]
fn only_what_differs_from_the_defaults_is_written() {
    let mut keymap = Keymap::default();
    assert!(keymap.all_default());
    assert!(keymap.overrides().is_empty());

    keymap.set("view.toggle", vec![key("cmd+shift+e")]);
    keymap.set("tab.reopen", vec![]);
    assert!(!keymap.is_default("view.toggle"));
    let written = Value::Object(keymap.overrides());
    assert_eq!(written, serde_json::json!({"view.toggle": ["cmd+shift+e"], "tab.reopen": null}));

    keymap.reset("view.toggle");
    keymap.reset("tab.reopen");
    assert!(keymap.all_default());
}

#[test]
fn a_shared_key_is_reported_only_where_both_commands_act() {
    let mut keymap = Keymap::default();
    // ⌘D splits a pane in the terminals and selects the next match in the editor; ⇧⌘K opens the
    // palette, and deletes a line in the editor.
    assert!(keymap.shared_with("pane.split_right").is_empty());
    assert!(keymap.shared_with("palette.toggle").is_empty());
    assert!(keymap.shared_with("tab.new").is_empty());
    keymap.set("tab.close", vec![key("cmd+t")]);
    assert_eq!(keymap.shared_with("tab.close"), ["tab.new"]);
    assert_eq!(keymap.shared_with("tab.new"), ["tab.close"]);
}

#[test]
fn a_press_needs_a_chord_to_become_a_shortcut() {
    // What egui reports for ⌘ on macOS.
    let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
    assert_eq!(recordable(Key::K, cmd | Modifiers::SHIFT), Some(key("cmd+shift+k")));
    assert_eq!(recordable(Key::Backtick, Modifiers::CTRL), Some(key("ctrl+`")));
    assert_eq!(recordable(Key::F5, Modifiers::NONE), Some(key("f5")));
    assert_eq!(recordable(Key::K, Modifiers::NONE), None, "a bare key would eat typing");
    assert_eq!(recordable(Key::K, Modifiers::SHIFT), None, "so would a capital");
    assert_eq!(recordable(Key::SuperLeft, cmd), None, "⌘ on its own is still being held");
}

#[test]
fn keys_macos_keeps_are_reported() {
    assert_eq!(reserved(&key("cmd+q")), Some("quits the app"));
    assert_eq!(reserved(&key("cmd+`")), Some("cycles the app's windows"));
    assert_eq!(reserved(&key("ctrl+`")), None);
    for (command, _) in DEFAULTS {
        for bound in Keymap::default().bindings(command) {
            assert_eq!(reserved(bound), None, "{command} defaults to a key macOS keeps");
        }
    }
}
