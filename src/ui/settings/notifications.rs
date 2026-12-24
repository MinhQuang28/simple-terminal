use eframe::egui::{RichText, Ui};

use super::controls::{action, card, section_label};
use crate::attention;
use crate::model::Settings;
use crate::notification_permission::{self, NotificationPermission, Permission};
use crate::ui::design;
use crate::ui::dialog_kit::{Tone, button};
use crate::ui::widgets::muted;

pub fn show(ui: &mut Ui, settings: &mut Settings, permission: &NotificationPermission) {
    section_label(ui, "System notifications");
    card(ui, |card| {
        card.switch(
            "Notifications",
            "Post to Notification Center when a pane you aren't watching needs you: an agent \
             finishes or asks, a long command ends, or a script calls `repodeck notify`.",
            &mut settings.notifications,
        );
        card.switch(
            "Sound",
            "Play the system alert sound with each notification.",
            &mut settings.notification_sound,
        );
        card.row("Test", "Posts a notification now, with the settings above.", |ui| {
            if action(ui, "Send test notification").clicked() {
                attention::notify("Repodeck", "Notifications are working.", settings.notification_sound, None);
            }
        });
    });

    section_label(ui, "In the sidebar");
    card(ui, |card| {
        card.switch(
            "Quick replies",
            "When an agent you aren't watching ends its turn with a question, show it at the foot \
             of the sidebar with short replies to send from there.",
            &mut settings.quick_replies,
        );
    });

    section_label(ui, "macOS permission");
    card(ui, |card| {
        let status = permission.status();
        card.row("Allowed by macOS", "Notifications only show when System Settings allows them.", |ui| {
            match status.map(|s| s.permission) {
                None if !NotificationPermission::available() => {
                    ui.label(RichText::new("Unavailable outside the app bundle").color(muted(ui)));
                }
                None => {
                    ui.label(RichText::new("Checking…").color(muted(ui)));
                }
                Some(Permission::Allowed) => {
                    if action(ui, "System Settings…").clicked() {
                        notification_permission::open_system_settings();
                    }
                    ui.label(RichText::new("● Allowed").color(design::success(ui)));
                }
                Some(Permission::Denied) => {
                    if button(ui, "Open System Settings…", Tone::Primary).clicked() {
                        notification_permission::open_system_settings();
                    }
                    ui.label(RichText::new("● Not allowed").color(ui.visuals().error_fg_color));
                }
                Some(Permission::NotAsked) => {
                    if button(ui, "Ask…", Tone::Primary).clicked() {
                        permission.request();
                    }
                    ui.label(RichText::new("● Not asked yet").color(muted(ui)));
                }
            }
        });
        if let Some(status) = status.filter(|s| s.permission == Permission::Allowed) {
            card.row("Sound allowed by macOS", "The sound switch for Repodeck in System Settings.", |ui| {
                let (text, color) = if status.sound_allowed {
                    ("● On", design::success(ui))
                } else {
                    ("● Off", ui.visuals().error_fg_color)
                };
                ui.label(RichText::new(text).color(color));
            });
        }
    });
}
