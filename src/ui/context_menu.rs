//! The rows of right-click and "⋯" menus: an icon, the label and the command's keys at the right,
//! in groups split by hairlines, with what removes something in red at the end.

use eframe::egui::containers::menu::SubMenuButton;
use eframe::egui::{Button, Color32, CornerRadius, FontId, Response, RichText, Sense, Stroke, Ui, vec2};

use super::design::{self, RADIUS_ROW, ROW_HEIGHT, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, space};
use super::icons::{self, Icon};
use super::widgets::muted;

const ICON_SIZE: f32 = 16.0;
/// Narrowest a menu gets, so one with short labels still reads as a menu.
const MIN_WIDTH: f32 = 200.0;

/// One row, shown by [`Item::clicked`].
pub struct Item<'a> {
    /// `None` leaves the icon's place empty, keeping labels in line.
    icon: Option<Icon>,
    label: &'a str,
    keys: String,
    danger: bool,
    enabled: bool,
}

impl<'a> Item<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self { icon: Some(icon), label, keys: String::new(), danger: false, enabled: true }
    }

    /// One of several options, ticked when `on`.
    pub fn option(on: bool, label: &'a str) -> Self {
        Self { icon: on.then_some(Icon::Check), ..Self::new(Icon::Check, label) }
    }

    /// Shows the keys bound to the keymap's `command`.
    pub fn command(self, command: &str) -> Self {
        self.keys(crate::keymap_hint::hint(command))
    }

    pub fn keys(mut self, keys: impl Into<String>) -> Self {
        self.keys = keys.into();
        self
    }

    /// Removes something: drawn in red.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Adds the row; true when it was picked.
    pub fn clicked(self, ui: &mut Ui) -> bool {
        let enabled = self.enabled;
        styled(ui, |ui| {
            let button = self.button(ui);
            ui.add_enabled(enabled, button).clicked()
        })
    }

    fn button(self, ui: &Ui) -> Button<'a> {
        let ink = if self.danger { design::danger(ui) } else { ui.visuals().text_color() };
        let tint = if self.icon.is_some() { ink } else { Color32::TRANSPARENT };
        let icon = icons::image(self.icon.unwrap_or(Icon::Check), ICON_SIZE).tint(tint);
        let button = Button::new((icon, RichText::new(self.label).size(TEXT_BODY).color(ink)))
            .gap(space::M)
            .corner_radius(CornerRadius::same(RADIUS_ROW))
            .min_size(vec2(MIN_WIDTH, ROW_HEIGHT));
        if self.keys.is_empty() {
            return button;
        }
        button.shortcut_text(RichText::new(self.keys).size(TEXT_SECONDARY).color(muted(ui)))
    }
}

/// A row opening a further menu beside it.
pub fn submenu(ui: &mut Ui, icon: Icon, label: &str, add_contents: impl FnOnce(&mut Ui)) -> Response {
    styled(ui, |ui| {
        let arrow = SubMenuButton::arrow_atom(Some(muted(ui)));
        let button = Item::new(icon, label).button(ui).right_text(arrow);
        SubMenuButton::from_button(button).ui(ui, add_contents).0
    })
}

/// A caption over the rows below it.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(space::S);
        ui.label(RichText::new(text).font(FontId::proportional(TEXT_CAPTION)).color(muted(ui)));
    });
}

/// Splits groups of rows, as wide as they make the menu.
pub fn divider(ui: &mut Ui) {
    // While egui measures the menu, the width available is the most it could take.
    let width = if ui.is_sizing_pass() { MIN_WIDTH } else { ui.available_width() };
    ui.add_space(space::XS);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, design::hairline(ui)));
    ui.add_space(space::XS);
}

/// Adds a row with the spacing rows have, leaving that of the contents of a submenu alone.
fn styled<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let spacing = ui.spacing_mut();
    spacing.item_spacing.y = 0.0;
    let padding = std::mem::replace(&mut spacing.button_padding, vec2(space::S, 0.0));
    let result = add(ui);
    ui.spacing_mut().button_padding = padding;
    result
}
