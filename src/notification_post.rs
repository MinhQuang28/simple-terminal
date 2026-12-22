//! Posts notifications through the UserNotifications framework, the same one the permission
//! check reads. (The older NSUserNotificationCenter no longer delivers on current macOS.)

use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::mpsc::Sender;

use block2::{DynBlock, RcBlock};
use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSArray, NSError, NSObject, NSSet, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAction,
    UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions, UNNotificationRequest,
    UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use uuid::Uuid;

use crate::app::Job;
use crate::app_notification_reply::Reply;
use crate::attention::Target;
use crate::notification_permission::NotificationPermission;

/// The category of notifications that offer Allow and Deny.
const APPROVAL: &str = "approval";
const ALLOW: &str = "allow";
const DENY: &str = "deny";

/// The app's job queue and a way to wake its frame, for clicks on notifications.
static APP: OnceLock<(Sender<Job>, egui::Context)> = OnceLock::new();

define_class!(
    // SAFETY: NSObject has no subclassing requirements and Delegate doesn't implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RepodeckNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    // Without a delegate macOS shows nothing while the app is frontmost, which is where the
    // settings page's test button and agents in background tabs post from.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let options = UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound;
            completion.call((options,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            let id = response.notification().request().identifier().to_string();
            let reply = reply_of(&response.actionIdentifier());
            if let (Some(target), Some(reply), Some((jobs, ctx))) = (target_of(&id), reply, APP.get()) {
                let _ = jobs.send(Box::new(move |app| app.notification_reply(target, reply)));
                ctx.request_repaint();
            }
            completion.call(());
        }
    }
);

thread_local! {
    static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
}

/// True when the framework can be used: inside the app bundle, from the main thread.
pub fn available() -> bool {
    NotificationPermission::available() && MainThreadMarker::new().is_some()
}

/// Listens for clicks on notifications, those of an earlier run included. Call once at startup,
/// from the main thread.
pub fn install(jobs: Sender<Job>, ctx: egui::Context) {
    let _ = APP.set((jobs, ctx));
    let Some(mtm) = MainThreadMarker::new().filter(|_| available()) else { return };
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let delegate = DELEGATE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let delegate = slot.get_or_insert_with(|| {
            let this = Delegate::alloc(mtm).set_ivars(());
            // SAFETY: plain NSObject init on a class with no required initializer.
            unsafe { msg_send![super(this), init] }
        });
        delegate.clone()
    });
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    center.setNotificationCategories(&NSSet::from_retained_slice(&[approval_category()]));
}

fn approval_category() -> Retained<UNNotificationCategory> {
    let action = |id: &str, title: &str, options| {
        let (id, title) = (NSString::from_str(id), NSString::from_str(title));
        UNNotificationAction::actionWithIdentifier_title_options(&id, &title, options)
    };
    // Nobody passing a locked screen gets to allow anything.
    let allow = action(ALLOW, "Allow", UNNotificationActionOptions::AuthenticationRequired);
    let deny = action(DENY, "Deny", UNNotificationActionOptions::empty());
    UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
        &NSString::from_str(APPROVAL),
        &NSArray::from_retained_slice(&[allow, deny]),
        &NSArray::new(),
        UNNotificationCategoryOptions::empty(),
    )
}

/// A notification's identifier, which is what a click on it hands back: the pane, then the request
/// it asks about or, for any other notification, nothing but a number of its own.
fn identifier(target: Option<Target>) -> String {
    match target {
        Some(Target { pane, ticket: Some(ticket) }) => format!("{APPROVAL}/{pane}/{ticket}"),
        Some(Target { pane, ticket: None }) => format!("pane/{pane}/{}", Uuid::new_v4()),
        None => Uuid::new_v4().to_string(),
    }
}

fn target_of(identifier: &str) -> Option<Target> {
    let mut parts = identifier.split('/');
    let (kind, pane, id) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some(Target { pane, ticket: (kind == APPROVAL).then_some(id) })
}

fn reply_of(action: &NSString) -> Option<Reply> {
    // SAFETY: an immutable static of the framework.
    if action == unsafe { UNNotificationDefaultActionIdentifier } {
        return Some(Reply::Open);
    }
    match action.to_string().as_str() {
        ALLOW => Some(Reply::Allow),
        DENY => Some(Reply::Deny),
        _ => None,
    }
}

/// Removes the notification asking about `target`'s request.
pub fn withdraw(target: &Target) {
    let ids = NSArray::from_retained_slice(&[NSString::from_str(&identifier(Some(*target)))]);
    UNUserNotificationCenter::currentNotificationCenter().removeDeliveredNotificationsWithIdentifiers(&ids);
}

/// Posts a notification, asking macOS for permission first if it never has.
pub fn post(title: &str, body: &str, sound: bool, target: Option<Target>) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let id = identifier(target);
    let asks = target.is_some_and(|t| t.ticket.is_some());
    let (title, body) = (title.to_string(), body.to_string());
    // Granting (or an earlier answer) comes back on a background queue; the request itself may
    // be added from there.
    let then_post = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if !granted.as_bool() {
            log::info!("Notifications are not allowed by macOS");
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(&body));
        if sound {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        }
        if asks {
            content.setCategoryIdentifier(&NSString::from_str(APPROVAL));
        }
        let id = NSString::from_str(&id);
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
        let done = RcBlock::new(|error: *mut NSError| {
            // SAFETY: the framework passes either null or a live error for the handler's duration.
            if let Some(error) = unsafe { error.as_ref() } {
                log::warn!("Notification failed: {}", error.localizedDescription());
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&done));
    });
    let options =
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge;
    center.requestAuthorizationWithOptions_completionHandler(options, &then_post);
}

#[cfg(test)]
mod tests {
    use objc2::ClassType;

    use super::*;

    #[test]
    fn an_identifier_leads_back_to_its_pane_and_request() {
        let (pane, ticket) = (Uuid::new_v4(), Uuid::new_v4());
        let asks = Target { pane, ticket: Some(ticket) };
        assert_eq!(target_of(&identifier(Some(asks))), Some(asks));
        let plain = Target { pane, ticket: None };
        assert_eq!(target_of(&identifier(Some(plain))), Some(plain));
        assert_eq!(target_of(&identifier(None)), None);
        assert_eq!(target_of("approval/x/y"), None);
    }

    #[test]
    fn buttons_and_clicks_are_told_apart() {
        // Registering the class checks its methods against the framework's protocol.
        let _ = Delegate::class();
        let actions = approval_category().actions();
        let replies: Vec<_> = actions.iter().map(|a| reply_of(&a.identifier())).collect();
        assert_eq!(replies, [Some(Reply::Allow), Some(Reply::Deny)]);
        assert_eq!(reply_of(&NSString::from_str("com.apple.UNNotificationDefaultActionIdentifier")), Some(Reply::Open));
        assert_eq!(reply_of(&NSString::from_str("com.apple.UNNotificationDismissActionIdentifier")), None);
    }
}
