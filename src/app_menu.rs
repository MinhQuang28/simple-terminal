//! The macOS application menu. winit builds one named after the process ("repodeck"); this
//! renames its items to the app and adds "Settings…" where macOS apps keep it, on the key the
//! keymap gives `settings.open` (⌘, by default).

use std::cell::RefCell;
use std::sync::mpsc::Sender;

use eframe::egui;
use eframe::egui::{Key, KeyboardShortcut};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenuItem};
use objc2_foundation::{NSString, ns_string};

use crate::app::Job;

thread_local! {
    /// The "Settings…" item, whose key follows the keymap; AppKit objects stay on the main thread.
    static SETTINGS_ITEM: RefCell<Option<Retained<NSMenuItem>>> = const { RefCell::new(None) };
}

/// What the Settings item needs to reach the app: its job queue and a way to wake the frame.
struct Ivars {
    jobs: Sender<Job>,
    ctx: egui::Context,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and MenuTarget doesn't implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RepodeckMenuTarget"]
    #[ivars = Ivars]
    struct MenuTarget;

    impl MenuTarget {
        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&AnyObject>) {
            let Ivars { jobs, ctx } = self.ivars();
            let _ = jobs.send(Box::new(|app| app.settings_open = true));
            ctx.request_repaint();
        }
    }

    unsafe impl NSObjectProtocol for MenuTarget {}
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker, jobs: Sender<Job>, ctx: egui::Context) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { jobs, ctx });
        unsafe { msg_send![super(this), init] }
    }
}

/// Renames the menu items after `app_name` and inserts "Settings…" after "About". Call once
/// from the main thread after the window exists.
pub fn install(app_name: &str, jobs: Sender<Job>, ctx: egui::Context) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let Some(app_menu) = app.mainMenu().and_then(|m| m.itemAtIndex(0)).and_then(|i| i.submenu()) else {
        log::warn!("No application menu to add Settings to");
        return;
    };
    let process = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    if !process.is_empty() && process != app_name {
        for item in app_menu.itemArray().iter() {
            let title = item.title().to_string();
            if title.contains(&process) {
                item.setTitle(&NSString::from_str(&title.replace(&process, app_name)));
            }
        }
    }

    let target = MenuTarget::new(mtm, jobs, ctx);
    // SAFETY: the selector is implemented on MenuTarget, which lives for the whole process.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            ns_string!("Settings…"),
            Some(sel!(openSettings:)),
            ns_string!(""),
        )
    };
    let any: &AnyObject = &target;
    unsafe { item.setTarget(Some(any)) };
    // About, separator, Settings…, separator, Services… as in every macOS app menu.
    app_menu.insertItem_atIndex(&item, 2);
    app_menu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), 3);
    // The menu item only holds a weak reference to its target.
    std::mem::forget(target);
    SETTINGS_ITEM.with(|slot| *slot.borrow_mut() = Some(item));
    sync_keys();
}

/// Puts the keymap's key for `settings.open` on the "Settings…" item, or none when it has no
/// key a menu can show. Call on the main thread after the keymap changes.
pub fn sync_keys() {
    let keys = crate::keymap_hint::active();
    let shortcut = keys.first("settings.open");
    let (key, mask) = shortcut.and_then(menu_key).unwrap_or((String::new(), NSEventModifierFlags::empty()));
    SETTINGS_ITEM.with(|slot| {
        if let Some(item) = slot.borrow().as_ref() {
            item.setKeyEquivalent(&NSString::from_str(&key));
            item.setKeyEquivalentModifierMask(mask);
        }
    });
}

/// `shortcut` as AppKit spells a key equivalent: the key's character and the modifier mask.
fn menu_key(shortcut: &KeyboardShortcut) -> Option<(String, NSEventModifierFlags)> {
    let function = |offset: u32| char::from_u32(0xF700 + offset).map(String::from);
    let key = match shortcut.logical_key {
        Key::ArrowUp => function(0)?,
        Key::ArrowDown => function(1)?,
        Key::ArrowLeft => function(2)?,
        Key::ArrowRight => function(3)?,
        Key::Enter => "\r".into(),
        Key::Tab => "\t".into(),
        Key::Escape => "\u{1b}".into(),
        Key::Space => " ".into(),
        key => match key.name().strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
            Some(n) if (1..=35).contains(&n) => function(4 + n - 1)?,
            _ => {
                let symbol = key.symbol_or_name();
                (symbol.chars().count() == 1).then(|| symbol.to_lowercase())?
            }
        },
    };
    let m = shortcut.modifiers;
    let mut mask = NSEventModifierFlags::empty();
    for (on, flag) in [
        (m.command || m.mac_cmd, NSEventModifierFlags::Command),
        (m.ctrl, NSEventModifierFlags::Control),
        (m.alt, NSEventModifierFlags::Option),
        (m.shift, NSEventModifierFlags::Shift),
    ] {
        if on {
            mask |= flag;
        }
    }
    Some((key, mask))
}
