//! The Keyboard page: every command with its keys. + records another key for a command, × on a
//! key removes it; changes apply at once and are written to `keys.json`.

use eframe::egui::{Context, Event, Id, Key, KeyboardShortcut, RichText, TextEdit, Ui};

use super::controls::{card, section_label};
use super::index;
use super::keyboard_row::{self, RowEvent};
use crate::keymap::{DEFAULTS, Keymap};
use crate::keymap_edit::{recordable, reserved};
use crate::keymap_hint;
use crate::keymap_labels::{GROUPS, group, label};
use crate::ui::design::{TEXT_SECONDARY, space};
use crate::ui::toast;
use crate::ui::widgets::{muted, text_button};

#[derive(Debug, PartialEq)]
pub enum Change {
    Add(KeyboardShortcut),
    RemoveOne(KeyboardShortcut),
    Reset,
    ResetAll,
}

/// The command whose new key the page is waiting for; its presses mustn't run shortcuts.
pub fn recording(ctx: &Context) -> Option<&'static str> {
    ctx.data(|d| d.get_temp(recording_id())).flatten()
}

fn set_recording(ctx: &Context, command: Option<&'static str>) {
    ctx.data_mut(|d| {
        d.insert_temp(recording_id(), command);
        d.remove_temp::<String>(refused_id());
    });
}

fn recording_id() -> Id {
    Id::unique("settings-keyboard-recording")
}

/// Why the last key pressed while recording can't be used, shown under the row.
fn refused_id() -> Id {
    Id::unique("settings-keyboard-refused")
}

pub fn show(ui: &mut Ui) {
    let keymap = keymap_hint::active();
    if let Some((command, change)) = page(ui, &keymap) {
        apply(ui.ctx(), &keymap, command, change);
    }
}

/// Draws the page for `keymap`; returns the change the user made this frame and the command it
/// is for (none for "Restore all defaults").
fn page(ui: &mut Ui, keymap: &Keymap) -> Option<(&'static str, Change)> {
    let ctx = ui.ctx().clone();
    let waiting_for = recording(&ctx);
    let mut change: Option<(&'static str, Change)> = None;
    if let Some(command) = waiting_for {
        match pressed(ui) {
            Some(Press::Cancel) => set_recording(&ctx, None),
            Some(Press::Keys(keys)) => match reserved(&keys) {
                Some(what) => {
                    let text = format!("{} {what} in macOS, so it can't be used", keymap_hint::format(&keys));
                    ctx.data_mut(|d| d.insert_temp(refused_id(), text));
                }
                None => {
                    set_recording(&ctx, None);
                    if !keymap.bindings(command).contains(&keys) {
                        change = Some((command, Change::Add(keys)));
                    }
                }
            },
            None => {}
        }
    }

    ui.add_space(22.0);
    let filter_id = Id::unique("settings-keyboard-filter");
    let mut filter: String = ctx.data(|d| d.get_temp(filter_id)).unwrap_or_default();
    if index::wanted(&ctx).is_some() {
        filter.clear();
    }
    ui.horizontal(|ui| {
        ui.scope(|ui| {
            super::fields::picker_visuals(ui);
            let field = TextEdit::singleline(&mut filter)
                .hint_text("Filter by command or key")
                .margin(eframe::egui::vec2(10.0, 6.0))
                .desired_width(280.0);
            ui.add(field);
        });
        if !keymap.all_default() && text_button(ui, "Restore all defaults", TEXT_SECONDARY).clicked() {
            change = Some(("", Change::ResetAll));
        }
    });
    ctx.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    ui.add_space(space::XS);
    let hint = "+ records another key for a command, × removes one.";
    ui.label(RichText::new(hint).size(TEXT_SECONDARY).color(muted(ui)));
    // The settings' search lists every command, whatever is filtered here.
    let needle = if ui.is_visible() { filter.trim().to_lowercase() } else { String::new() };
    let refused: Option<String> = ctx.data(|d| d.get_temp(refused_id()));

    for &name in GROUPS {
        let mut commands: Vec<&'static str> = DEFAULTS
            .iter()
            .map(|(command, _)| *command)
            .filter(|command| group(command) == name && matches(keymap, command, &needle))
            .collect();
        if commands.is_empty() {
            continue;
        }
        // Numbered commands ("Select tab 1"…) keep their order; the rest read alphabetically.
        commands.sort_by_key(|command| (!command.ends_with(|c: char| c.is_ascii_digit()), label(command)));
        section_label(ui, name);
        card(ui, |card| {
            for command in commands {
                let waiting = waiting_for == Some(command);
                let mut on_row = |ui: &mut Ui| match keyboard_row::controls(ui, keymap, command, waiting) {
                    Some(RowEvent::Change(made)) => change = Some((command, made)),
                    Some(RowEvent::Record) => start_recording(ui, command),
                    Some(RowEvent::Cancel) => set_recording(ui.ctx(), None),
                    None => {}
                };
                let shared: Vec<&str> = keymap.shared_with(command).into_iter().map(label).collect();
                match (&refused, waiting) {
                    (Some(text), true) => card.row_warning(label(command), text, &mut on_row),
                    (None, true) => {
                        card.row(label(command), "Press the new keys · Esc to cancel", &mut on_row)
                    }
                    _ if !shared.is_empty() => {
                        let text = format!("Same key as {}: only one of them runs", shared.join(", "));
                        card.row_warning(label(command), &text, &mut on_row);
                    }
                    _ => card.row(label(command), "", &mut on_row),
                }
            }
        });
    }
    change
}

fn start_recording(ui: &mut Ui, command: &'static str) {
    // A focused field would take the presses as typing.
    ui.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    set_recording(ui.ctx(), Some(command));
}

/// Whether `command` matches the filter, by its label or by its keys as shown ("⇧⌘K").
fn matches(keymap: &Keymap, command: &'static str, needle: &str) -> bool {
    let keys = || keymap.bindings(command).iter().map(keymap_hint::format).collect::<Vec<_>>().join(" ");
    needle.is_empty()
        || label(command).to_lowercase().contains(needle)
        || keys().to_lowercase().contains(needle)
}

enum Press {
    Keys(KeyboardShortcut),
    Cancel,
}

/// This frame's first key press that settles the recording: Esc cancels, a chord is the new key.
fn pressed(ui: &Ui) -> Option<Press> {
    ui.input(|i| {
        i.events.iter().find_map(|event| {
            let Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event else { return None };
            if *key == Key::Escape && modifiers.is_none() {
                return Some(Press::Cancel);
            }
            recordable(*key, *modifiers).map(Press::Keys)
        })
    })
}

fn apply(ctx: &Context, keymap: &Keymap, command: &'static str, change: Change) {
    let mut next = keymap.clone();
    match change {
        Change::Add(key) => {
            let mut keys = next.bindings(command).to_vec();
            keys.push(key);
            next.set(command, keys);
        }
        Change::RemoveOne(key) => {
            let keys = next.bindings(command).iter().copied().filter(|k| *k != key).collect();
            next.set(command, keys);
        }
        Change::Reset => next.reset(command),
        Change::ResetAll => next = Keymap::default(),
    }
    if let Err(err) = next.save() {
        log::warn!("Couldn't write keys.json: {err}");
        toast::error(ctx, format!("Couldn't save the keys: {err}"));
    }
    keymap_hint::install(next);
    #[cfg(target_os = "macos")]
    crate::app_menu::sync_keys();
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
