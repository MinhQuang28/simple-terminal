//! The keymap in effect, read at startup and replaced when Settings → Keyboard changes it, and
//! its keys written the macOS way ("⇧⌘W") for menus, tooltips and the command palette, so they
//! show what the user bound.

use std::sync::{Arc, PoisonError, RwLock};

use eframe::egui::{Key, KeyboardShortcut};

use crate::keymap::Keymap;

static ACTIVE: RwLock<Option<Arc<Keymap>>> = RwLock::new(None);

/// Makes `keymap` the one shortcuts and hints use from now on.
pub fn install(keymap: Keymap) {
    *ACTIVE.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(keymap));
}

/// The installed keymap, or the defaults before (and in tests without) one.
pub fn active() -> Arc<Keymap> {
    if let Some(keymap) = ACTIVE.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
        return keymap.clone();
    }
    let mut active = ACTIVE.write().unwrap_or_else(PoisonError::into_inner);
    active.get_or_insert_with(|| Arc::new(Keymap::default())).clone()
}

/// `command`'s key, e.g. "⇧⌘W"; empty when it's unbound.
pub fn hint(command: &str) -> String {
    active().first(command).map(format).unwrap_or_default()
}

/// The key that shows a view: `command`'s own, or the one that switches between the two views.
pub fn view_hint(command: &str) -> String {
    match hint(command) {
        keys if keys.is_empty() => hint("view.toggle"),
        keys => keys,
    }
}

/// "Close pane (⌘W)", or just the label when the command is unbound.
pub fn with_hint(label: &str, command: &str) -> String {
    match hint(command) {
        keys if keys.is_empty() => label.to_string(),
        keys => format!("{label} ({keys})"),
    }
}

/// Modifiers in Apple's order (⌃⌥⇧⌘), then the key.
pub fn format(shortcut: &KeyboardShortcut) -> String {
    let m = shortcut.modifiers;
    let mut out = String::new();
    for (on, symbol) in [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.command || m.mac_cmd, "⌘")] {
        if on {
            out.push_str(symbol);
        }
    }
    out.push_str(match shortcut.logical_key {
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Enter => "↩",
        Key::Escape => "⎋",
        Key::Tab => "⇥",
        Key::Backspace => "⌫",
        Key::Delete => "⌦",
        Key::Space => "Space",
        Key::Minus => "-",
        key => key.symbol_or_name(),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::parse;

    #[test]
    fn writes_keys_the_macos_way() {
        let f = |text: &str| format(&parse(text).unwrap());
        assert_eq!(f("cmd+shift+w"), "⇧⌘W");
        assert_eq!(f("cmd+alt+shift+left"), "⌥⇧⌘←");
        assert_eq!(f("ctrl+cmd+n"), "⌃⌘N");
        assert_eq!(f("cmd+shift+enter"), "⇧⌘↩");
        assert_eq!(f("cmd+,"), "⌘,");
        assert_eq!(f("cmd+-"), "⌘-");
        assert_eq!(f("cmd+shift+]"), "⇧⌘]");
        assert_eq!(hint("tab.close"), "⇧⌘W");
        assert_eq!(view_hint("view.terminals"), "⌃`");
        assert_eq!(with_hint("Settings", "settings.open"), "Settings (⌘,)");
        assert_eq!(with_hint("Nothing", "no.such.command"), "Nothing");
    }
}
