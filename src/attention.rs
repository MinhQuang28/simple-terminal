use std::sync::Once;
use std::thread;

use uuid::Uuid;

/// The system alert sound, as the macOS notification API names it.
#[cfg(target_os = "macos")]
const SOUND_NAME: &str = "NSUserNotificationDefaultSoundName";
#[cfg(not(target_os = "macos"))]
const SOUND_NAME: &str = "message-new-instant";

/// What a system notification is about, for a click on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub pane: Uuid,
    /// The permission request it asks to allow or deny.
    pub ticket: Option<Uuid>,
}

/// Takes back the notification asking about `target`'s request, once that is settled.
pub fn withdraw(target: &Target) {
    #[cfg(target_os = "macos")]
    if crate::notification_post::available() {
        crate::notification_post::withdraw(target);
    }
}

/// Posts a system notification, with the system alert sound when `sound`; the app's bundle
/// identity is used when it runs from a bundle. A click on it shows `target`'s pane.
pub fn notify(title: &str, body: &str, sound: bool, target: Option<Target>) {
    #[cfg(target_os = "macos")]
    if crate::notification_post::available() {
        crate::notification_post::post(title, body, sound, target);
        return;
    }
    static APP: Once = Once::new();
    APP.call_once(|| {
        let _ = notify_rust::set_application(crate::BUNDLE_ID);
    });
    let (title, body) = (title.to_string(), body.to_string());
    thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification.summary(&title).body(&body);
        if sound {
            notification.sound_name(SOUND_NAME);
        }
        if let Err(err) = notification.show() {
            log::warn!("Notification failed: {err}");
        }
    });
}
