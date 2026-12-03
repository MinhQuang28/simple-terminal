use super::*;

#[test]
fn reads_modifiers_and_key_names() {
    let k = |m, key| Some(KeyboardShortcut::new(m, key));
    assert_eq!(parse("cmd+shift+k"), k(Modifiers::COMMAND | Modifiers::SHIFT, Key::K));
    assert_eq!(parse("Cmd+Alt+Left"), k(Modifiers::COMMAND | Modifiers::ALT, Key::ArrowLeft));
    assert_eq!(parse("cmd++"), k(Modifiers::COMMAND, Key::Plus));
    assert_eq!(parse("cmd+,"), k(Modifiers::COMMAND, Key::Comma));
    assert_eq!(parse("ctrl+`"), k(Modifiers::CTRL, Key::Backtick));
    assert_eq!(
        parse("ctrl+cmd+shift+enter"),
        k(Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT, Key::Enter)
    );
    assert_eq!(parse("cmd+pageup"), k(Modifiers::COMMAND, Key::PageUp));
    assert_eq!(parse("k"), None, "a bare key would eat typing");
    assert_eq!(parse("hyper+k"), None);
    assert_eq!(parse("cmd+nope"), None);
}

#[test]
fn every_default_parses() {
    for (command, keys) in DEFAULTS {
        for key in *keys {
            assert!(parse(key).is_some(), "{command}: {key}");
        }
    }
}

#[test]
fn more_specific_bindings_win_whatever_the_check_order() {
    let mut keymap = Keymap::default();
    let overrides: HashMap<String, Value> = serde_json::from_str(r#"{"pane.zoom": "cmd+d"}"#).unwrap();
    keymap.apply(&overrides);
    let ctx = egui::Context::default();
    let press = egui::Event::Key {
        key: Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
    };
    ctx.begin_pass(egui::RawInput { events: vec![press], ..Default::default() });
    assert_eq!(keymap.fired(&ctx, &[]), vec!["pane.split_down"]);
    let mut output = ctx.end_pass();
    output.textures_delta.clear();
}

#[test]
fn overrides_rebind_and_unbind() {
    let mut keymap = Keymap::default();
    let overrides: HashMap<String, Value> =
        serde_json::from_str(r#"{"tab.new": "ctrl+t", "tab.reopen": null, "bogus": "cmd+x"}"#).unwrap();
    keymap.apply(&overrides);
    assert_eq!(keymap.bindings["tab.new"], vec![KeyboardShortcut::new(Modifiers::CTRL, Key::T)]);
    assert!(keymap.bindings["tab.reopen"].is_empty());
}
