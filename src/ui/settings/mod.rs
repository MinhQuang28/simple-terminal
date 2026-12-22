mod agent;
mod agent_detail;
mod agent_status;
mod appearance;
mod controls;
mod editor;
pub(super) mod fields;
mod general;
mod git;
mod index;
mod keyboard;
mod keyboard_row;
mod layouts;
mod nav;
mod notifications;
mod presets;
mod terminal;
mod typography;

use eframe::egui::{
    self, CentralPanel, CornerRadius, Frame, Key, Margin, Panel, ScrollArea, Ui, UiBuilder,
};

use crate::font_catalog::FontCatalog;
use crate::model::Settings;
use crate::notification_permission::NotificationPermission;
use crate::ui::icons::Icon;

const CONTENT_MAX_WIDTH: f32 = 820.0;
const CONTENT_MARGIN: f32 = 36.0;
/// Corners of the fields and pickers, squarer than the app's pills.
const FIELD_RADIUS: u8 = 8;
const FIELD_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Typography,
    Keyboard,
    Notifications,
    Terminal,
    Editor,
    Git,
    Agents,
    Launch,
}

impl Page {
    const ALL: [Self; 10] = [
        Self::General,
        Self::Appearance,
        Self::Typography,
        Self::Terminal,
        Self::Editor,
        Self::Notifications,
        Self::Keyboard,
        Self::Agents,
        Self::Launch,
        Self::Git,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Appearance => "Appearance",
            Page::Typography => "Typography",
            Page::Keyboard => "Keyboard shortcuts",
            Page::Notifications => "Notifications",
            Page::Terminal => "Terminal",
            Page::Editor => "Editor",
            Page::Git => "Git",
            Page::Agents => "Agents",
            Page::Launch => "Presets & layouts",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::General => Icon::Settings,
            Page::Appearance => Icon::Palette,
            Page::Typography => Icon::Type,
            Page::Keyboard => Icon::Keyboard,
            Page::Notifications => Icon::Bell,
            Page::Terminal => Icon::Terminal,
            Page::Editor => Icon::Edit,
            Page::Git => Icon::Branch,
            Page::Agents => Icon::Agent,
            Page::Launch => Icon::Layout,
        }
    }
}

/// What the user changed this frame, so the app only redoes the expensive work needed.
#[derive(Default)]
pub struct Changes {
    pub theme: bool,
    /// Cursor shape or scrollback, which running terminals must be told about.
    pub terminal: bool,
    pub any: bool,
}

/// Shows settings as a full-window page; edits apply live to `settings`. Sets `open` to false when
/// the user goes back to the app.
pub fn show(
    ui: &mut Ui,
    open: &mut bool,
    page: &mut Page,
    settings: &mut Settings,
    fonts: &FontCatalog,
    permission: &NotificationPermission,
) -> Changes {
    let before = settings.clone();
    let window_bg = settings.theme.window_background();
    let content_bg = controls::page_fill(ui.visuals());

    // While the Keyboard page waits for a command's new keys, Esc cancels that instead.
    let recording = recording_key(ui.ctx());
    if !recording && ui.input(|i| i.key_pressed(Key::Escape)) && ui.memory(|m| m.focused().is_none()) {
        *open = false;
    }

    Panel::left("settings-nav")
        .resizable(false)
        .exact_size(250.0)
        .show_separator_line(false)
        .frame(Frame::new().fill(window_bg).inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 12 }))
        .show(ui, |ui| {
            // Drawn on a copy where nobody sees it, each page tells the search what it holds.
            let mut copy = settings.clone();
            nav::show(ui, page, open, |ui| {
                let hidden = UiBuilder::new().id_salt("settings-index").invisible();
                let mut hidden = ui.new_child(hidden);
                let mut entries = Vec::new();
                for page in Page::ALL {
                    let draw = |ui: &mut Ui| page_content(ui, page, &mut copy, fonts, permission);
                    entries.extend(index::collect(&mut hidden, page, draw));
                }
                entries
            });
        });

    CentralPanel::default().frame(Frame::new().fill(content_bg)).show(ui, |ui| {
        // Each page keeps its own place.
        ScrollArea::vertical().id_salt(page.title()).auto_shrink(false).show(ui, |ui| {
            let width = (ui.available_width() - 2.0 * CONTENT_MARGIN).min(CONTENT_MAX_WIDTH);
            let left = (ui.available_width() - width) / 2.0;
            ui.horizontal(|ui| {
                ui.add_space(left);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    let widgets = &mut ui.visuals_mut().widgets;
                    for state in [
                        &mut widgets.inactive,
                        &mut widgets.hovered,
                        &mut widgets.active,
                        &mut widgets.open,
                    ] {
                        state.corner_radius = CornerRadius::same(FIELD_RADIUS);
                    }
                    ui.spacing_mut().interact_size.y = FIELD_HEIGHT;
                    ui.add_space(12.0);
                    let shown = *page;
                    index::on_screen(ui, shown, |ui| page_content(ui, shown, settings, fonts, permission));
                    ui.add_space(40.0);
                });
            });
        });
    });

    Changes {
        theme: settings.theme != before.theme,
        terminal: settings.cursor_shape != before.cursor_shape
            || settings.scrollback_lines != before.scrollback_lines,
        any: *settings != before,
    }
}

/// Whether the Keyboard page is waiting for a command's new keys, which must reach it instead
/// of running the commands they are bound to.
pub fn recording_key(ctx: &egui::Context) -> bool {
    keyboard::recording(ctx).is_some()
}

fn page_content(
    ui: &mut Ui,
    page: Page,
    settings: &mut Settings,
    fonts: &FontCatalog,
    permission: &NotificationPermission,
) {
    match page {
        Page::General => general::show(ui, settings),
        Page::Appearance => appearance::show(ui, settings),
        Page::Typography => typography::show(ui, settings, fonts),
        Page::Notifications => notifications::show(ui, settings, permission),
        Page::Keyboard => keyboard::show(ui),
        Page::Terminal => terminal::show(ui, settings),
        Page::Editor => editor::show(ui, settings),
        Page::Git => git::show(ui, settings),
        Page::Agents => agent::show(ui, settings),
        Page::Launch => {
            presets::show(ui, settings);
            layouts::show(ui, settings);
        }
    }
}
