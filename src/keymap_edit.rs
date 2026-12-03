//! Changing the keymap while the app runs, for Settings → Keyboard: rebind, unbind or reset a
//! command, and write what differs from the defaults back to `keys.json`.

use std::{fs, io};

use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use serde_json::{Map, Value};

use crate::keymap::{DEFAULTS, Keymap, parse};
use crate::store;

impl Keymap {
    /// The keys bound to `command`; empty when it's unbound.
    pub fn bindings(&self, command: &str) -> &[KeyboardShortcut] {
        self.bindings.get(command).map(Vec::as_slice).unwrap_or_default()
    }

    /// Binds `command` to exactly `keys`; none unbinds it.
    pub fn set(&mut self, command: &'static str, keys: Vec<KeyboardShortcut>) {
        self.bindings.insert(command, keys);
    }

    pub fn reset(&mut self, command: &'static str) {
        self.bindings.insert(command, defaults_of(command));
    }

    pub fn is_default(&self, command: &str) -> bool {
        self.bindings(command) == defaults_of(command)
    }

    pub fn all_default(&self) -> bool {
        DEFAULTS.iter().all(|(command, _)| self.is_default(command))
    }

    /// Other commands on one of `command`'s keys that act in the same view, so one of the two
    /// never gets the key.
    pub fn shared_with(&self, command: &str) -> Vec<&'static str> {
        let keys = self.bindings(command);
        DEFAULTS
            .iter()
            .map(|(other, _)| *other)
            .filter(|other| *other != command && Scope::of(other).overlaps(Scope::of(command)))
            .filter(|other| self.bindings(other).iter().any(|key| keys.contains(key)))
            .collect()
    }

    /// Writes the commands that differ from their defaults to `keys.json`.
    pub fn save(&self) -> io::Result<()> {
        let dir = store::data_dir().ok_or_else(|| io::Error::other("no data directory available"))?;
        fs::create_dir_all(&dir)?;
        let text = serde_json::to_string_pretty(&self.overrides()).map_err(io::Error::other)?;
        let tmp = dir.join("keys.json.tmp");
        fs::write(&tmp, text + "\n")?;
        fs::rename(tmp, dir.join("keys.json"))
    }

    fn overrides(&self) -> Map<String, Value> {
        DEFAULTS
            .iter()
            .filter(|(command, _)| !self.is_default(command))
            .map(|(command, _)| {
                let keys: Vec<Value> = self.bindings(command).iter().map(|key| to_text(key).into()).collect();
                let value = if keys.is_empty() { Value::Null } else { Value::Array(keys) };
                (command.to_string(), value)
            })
            .collect()
    }
}

fn defaults_of(command: &str) -> Vec<KeyboardShortcut> {
    let keys = DEFAULTS.iter().find(|(name, _)| *name == command).map(|(_, keys)| *keys);
    keys.unwrap_or_default().iter().filter_map(|key| parse(key)).collect()
}

/// Where a command's key is read: the editor's only in the Code view, the pane keys only in the
/// terminals (`app_shortcuts::CODE_TAKES`), the rest in both.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Code,
    Terminals,
    Both,
}

impl Scope {
    fn of(command: &str) -> Self {
        if command.starts_with("editor.") {
            Scope::Code
        } else if crate::app_shortcuts::CODE_TAKES.iter().any(|taken| command.starts_with(taken)) {
            Scope::Terminals
        } else {
            Scope::Both
        }
    }

    /// Whether a key two commands share reaches only one of them. The editor's keys go first in
    /// the Code view, so an editor command and one of the app's split a key without clashing:
    /// each gets it in its own view.
    fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Scope::Code, Scope::Both) | (Scope::Both, Scope::Code) => false,
            (a, b) => a == b || a == Scope::Both || b == Scope::Both,
        }
    }
}

/// `shortcut` the way `keys.json` spells it, e.g. "cmd+shift+k"; [`parse`] reads it back.
pub fn to_text(shortcut: &KeyboardShortcut) -> String {
    let m = shortcut.modifiers;
    let held = [(m.ctrl, "ctrl"), (m.command || m.mac_cmd, "cmd"), (m.alt, "alt"), (m.shift, "shift")];
    let mut parts: Vec<String> =
        held.iter().filter(|(on, _)| *on).map(|(_, name)| name.to_string()).collect();
    parts.push(shortcut.logical_key.name().to_lowercase());
    parts.join("+")
}

/// What macOS does with `shortcut` when it keeps the key from apps, so binding it would never work.
pub fn reserved(shortcut: &KeyboardShortcut) -> Option<&'static str> {
    const TAKEN: &[(&str, &str)] = &[
        ("cmd+q", "quits the app"),
        ("cmd+h", "hides the app"),
        ("cmd+alt+h", "hides other apps"),
        ("cmd+m", "minimizes the window"),
        ("cmd+`", "cycles the app's windows"),
        ("cmd+shift+`", "cycles the app's windows"),
        ("cmd+tab", "switches apps"),
        ("cmd+space", "opens Spotlight"),
        ("cmd+alt+escape", "opens Force Quit"),
    ];
    TAKEN.iter().find(|(key, _)| parse(key).as_ref() == Some(shortcut)).map(|(_, what)| *what)
}

/// The shortcut a key press makes, or `None` for one that can't be bound: a modifier on its
/// own, or a key without ⌘, ⌃ or ⌥ that typing needs (function keys aside).
pub fn recordable(key: Key, modifiers: Modifiers) -> Option<KeyboardShortcut> {
    use Key::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight, SuperLeft, SuperRight};
    if matches!(
        key,
        AltLeft | AltRight | ControlLeft | ControlRight | ShiftLeft | ShiftRight | SuperLeft | SuperRight
    ) {
        return None;
    }
    // As `parse` builds them, so a recorded key equals the same key read from `keys.json`.
    let mut held = Modifiers::NONE;
    for (on, modifier) in [
        (modifiers.command || modifiers.mac_cmd, Modifiers::COMMAND),
        (modifiers.ctrl && !modifiers.command, Modifiers::CTRL),
        (modifiers.alt, Modifiers::ALT),
        (modifiers.shift, Modifiers::SHIFT),
    ] {
        if on {
            held |= modifier;
        }
    }
    let function_key = key.name().strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
    let chord = held.command || held.ctrl || held.alt;
    (chord || function_key).then(|| KeyboardShortcut::new(held, key))
}

#[cfg(test)]
#[path = "keymap_edit_tests.rs"]
mod tests;
