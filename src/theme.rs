use eframe::egui::{self, Color32};

use crate::contrast::{self, TEXT_MIN};
use crate::field_outline::FieldOutline;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use crate::theme_presets::presets;

/// An sRGB color stored as `#rrggbb` in the state file so it stays hand-editable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hex(pub [u8; 3]);

impl Hex {
    pub const fn rgb(value: u32) -> Self {
        Self([(value >> 16) as u8, (value >> 8) as u8, value as u8])
    }

    pub fn color(self) -> Color32 {
        let [r, g, b] = self.0;
        Color32::from_rgb(r, g, b)
    }

    fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        (hex.len() == 6).then_some(())?;
        u32::from_str_radix(hex, 16).ok().map(Self::rgb)
    }
}

impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let [r, g, b] = self.0;
        s.serialize_str(&format!("#{r:02x}{g:02x}{b:02x}"))
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Hex::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("invalid color {text:?}")))
    }
}

/// Where the applied theme's success color is kept; egui's visuals have no slot for one.
const SUCCESS: &str = "repodeck-success-color";

/// The applied theme's [`Theme::success`].
pub fn success(ctx: &egui::Context) -> Color32 {
    ctx.data(|d| d.get_temp(egui::Id::unique(SUCCESS))).unwrap_or(Color32::from_rgb(0x4f, 0xb8, 0x6e))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub background: Hex,
    pub foreground: Hex,
    pub cursor: Hex,
    pub selection: Hex,
    /// Normal colors 0-7 followed by bright colors 8-15.
    pub ansi: [Hex; 16],
}

impl Default for Theme {
    fn default() -> Self {
        presets().into_iter().next().expect("at least one preset")
    }
}

impl Theme {
    pub fn is_light(&self) -> bool {
        let [r, g, b] = self.background.0;
        0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 140.0
    }

    pub fn accent(&self) -> Color32 {
        self.ansi[4].color()
    }

    /// Color for uncommitted-change counts and warnings.
    pub fn modified(&self) -> Color32 {
        self.readable(self.ansi[3])
    }

    /// Color for failures and anything about to be lost.
    pub fn danger(&self) -> Color32 {
        self.readable(self.ansi[1])
    }

    /// Color for healthy states: checks passing, permission granted, quota left.
    pub fn success(&self) -> Color32 {
        self.readable(self.ansi[2])
    }

    /// Secondary text: the foreground faded toward the background, but never past readable.
    /// Themes whose own foreground is low in contrast keep three quarters of what they have.
    pub fn muted(&self) -> Color32 {
        let (bg, fg) = (self.background.color(), self.foreground.color());
        let min = TEXT_MIN.min(contrast::ratio(fg, bg) * 0.75);
        contrast::readable(fg.lerp_to_gamma(bg, 0.4), bg, fg, min)
    }

    /// Selected text: the foreground, pushed to white or black as far as it takes to be readable
    /// on the selection.
    pub fn selected_text(&self) -> Color32 {
        let selection = self.selection.color();
        let against = |color| contrast::ratio(color, selection);
        let target =
            if against(Color32::WHITE) >= against(Color32::BLACK) { Color32::WHITE } else { Color32::BLACK };
        contrast::readable(self.foreground.color(), selection, target, TEXT_MIN)
    }

    /// A palette color as text on the chrome, nudged toward the foreground where the theme's own
    /// is too faint on its background (a pastel green on a white theme).
    fn readable(&self, color: Hex) -> Color32 {
        let (bg, fg) = (self.background.color(), self.foreground.color());
        contrast::readable(color.color(), bg, fg, TEXT_MIN.min(contrast::ratio(fg, bg)))
    }

    /// Text of the sidebar: the foreground pushed most of the way to white (black on a light
    /// theme), so a list of names stands out from a soft terminal foreground instead of
    /// matching it.
    pub fn sidebar_text(&self) -> Color32 {
        let target = if self.is_light() { Color32::BLACK } else { Color32::WHITE };
        self.foreground.color().lerp_to_gamma(target, 0.6)
    }

    /// Chrome behind the rounded content card: a shade darker than the terminal background.
    pub fn window_background(&self) -> Color32 {
        let amount = if self.is_light() { 0.05 } else { 0.25 };
        self.background.color().lerp_to_gamma(Color32::BLACK, amount)
    }

    pub fn border(&self) -> Color32 {
        let target = if self.is_light() { Color32::BLACK } else { Color32::WHITE };
        self.background.color().lerp_to_gamma(target, 0.1)
    }

    /// Restyles the egui chrome (sidebar, buttons, dialogs) to match the terminal palette.
    pub fn apply_to(&self, ctx: &egui::Context) {
        let bg = self.window_background();
        let fg = self.foreground.color();
        let light = self.is_light();
        let mut visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
        let shift = |c: Color32, amount: f32| {
            let target = if light { Color32::BLACK } else { Color32::WHITE };
            c.lerp_to_gamma(target, amount)
        };

        visuals.panel_fill = bg;
        visuals.window_fill = shift(self.background.color(), 0.04);
        visuals.window_corner_radius = egui::CornerRadius::same(12);
        // Menus are floating surfaces like any popup: the same corners.
        visuals.menu_corner_radius = egui::CornerRadius::same(crate::ui::design::RADIUS_SURFACE);
        let shadow =
            egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) };
        visuals.window_shadow = shadow;
        visuals.popup_shadow = shadow;
        visuals.extreme_bg_color = self.background.color();
        visuals.faint_bg_color = shift(bg, 0.05);
        visuals.override_text_color = Some(fg);
        visuals.weak_text_color = Some(self.muted());
        visuals.error_fg_color = self.danger();
        visuals.warn_fg_color = self.modified();
        visuals.hyperlink_color = self.accent();
        visuals.selection.bg_fill = self.selection.color();
        visuals.selection.stroke = egui::Stroke::new(1.0, self.selected_text());
        // Focused fields get a thin accent outline rather than a bright full-strength one.
        ctx.replace_widget_theme(FieldOutline(self.accent()));
        visuals.widgets.noninteractive.bg_fill = visuals.panel_fill;
        visuals.widgets.noninteractive.bg_stroke.color = shift(bg, 0.12);
        visuals.widgets.inactive.weak_bg_fill = shift(bg, 0.08);
        visuals.widgets.inactive.bg_fill = shift(bg, 0.08);
        visuals.widgets.hovered.weak_bg_fill = shift(bg, 0.11);
        visuals.widgets.hovered.bg_fill = shift(bg, 0.11);
        visuals.widgets.active.weak_bg_fill = shift(bg, 0.15);
        visuals.widgets.active.bg_fill = shift(bg, 0.15);
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            // Half a button's height or more, so buttons are pills; taller boxes get soft corners.
            widget.corner_radius = egui::CornerRadius::same(14);
        }
        // Pin egui to the palette's own lightness. Left on "follow the system", the chrome falls
        // back to egui's stock style whenever macOS reports the other appearance (Auto mode, or
        // the appearance settling after wake), because `set_visuals` only styles the active one.
        ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark });
        ctx.set_visuals(visuals);
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(SUCCESS), self.success()));
        ctx.all_styles_mut(|style| {
            style.spacing.button_padding = egui::vec2(10.0, 4.0);
            style.spacing.menu_margin = egui::Margin::same(crate::ui::design::MENU_PADDING);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_through_json() {
        let json = serde_json::to_string(&Hex::rgb(0x1a2b3c)).unwrap();
        assert_eq!(json, "\"#1a2b3c\"");
        assert_eq!(serde_json::from_str::<Hex>(&json).unwrap(), Hex::rgb(0x1a2b3c));
        assert!(serde_json::from_str::<Hex>("\"1a2b3c\"").is_err());
    }

    #[test]
    fn every_preset_keeps_its_secondary_and_status_text_readable() {
        for theme in presets() {
            let (bg, fg) = (theme.background.color(), theme.foreground.color());
            let own = contrast::ratio(fg, bg);
            assert!(contrast::ratio(theme.muted(), bg) >= TEXT_MIN.min(own * 0.75) - 0.01, "{}", theme.name);
            for color in [theme.danger(), theme.success(), theme.modified()] {
                assert!(contrast::ratio(color, bg) >= TEXT_MIN.min(own) - 0.01, "{}", theme.name);
            }
        }
    }

    #[test]
    fn selected_text_is_readable_on_every_selection() {
        let custom =
            Theme { foreground: Hex::rgb(0xc9c9c9), selection: Hex::rgb(0x636565), ..Theme::default() };
        for theme in presets().into_iter().chain([custom]) {
            let ratio = contrast::ratio(theme.selected_text(), theme.selection.color());
            assert!(ratio >= TEXT_MIN - 0.01, "{}: {ratio}", theme.name);
        }
    }

    #[test]
    fn presets_have_unique_names() {
        let names: std::collections::HashSet<_> = presets().into_iter().map(|t| t.name).collect();
        assert_eq!(names.len(), presets().len());
    }
}
