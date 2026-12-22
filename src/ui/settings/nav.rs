//! The settings' left column: back to the app, the search, and the pages in groups with the
//! sections of the one on screen under it.

use eframe::egui::{
    Align, FontId, Id, Key, Label, Layout, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, Ui, UiBuilder, pos2, vec2,
};

use super::Page;
use super::index::{self, Entry};
use crate::ui::chrome::window_drag_area;
use crate::ui::design::{self, RADIUS_CHIP, TEXT_BODY, TEXT_CAPTION, TEXT_SECONDARY, space};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::muted;

const TRAFFIC_LIGHTS_HEIGHT: f32 = 40.0;
const ITEM_HEIGHT: f32 = 34.0;
const SECTION_HEIGHT: f32 = 26.0;
const RESULT_HEIGHT: f32 = 46.0;
const ICON_SIZE: f32 = 16.0;
const RADIUS: u8 = 8;
const FOOTER_HEIGHT: f32 = 24.0;

const GROUPS: &[(&str, &[Page])] = &[
    (
        "App",
        &[
            Page::General,
            Page::Appearance,
            Page::Typography,
            Page::Terminal,
            Page::Editor,
            Page::Notifications,
            Page::Keyboard,
        ],
    ),
    ("AI", &[Page::Agents, Page::Launch]),
    ("Git & worktrees", &[Page::Git]),
];

/// `everything` lists what all pages hold; it is asked for once a search starts.
pub fn show(ui: &mut Ui, page: &mut Page, open: &mut bool, everything: impl FnOnce(&mut Ui) -> Vec<Entry>) {
    let strip = ui.max_rect().with_max_y(ui.max_rect().top() + TRAFFIC_LIGHTS_HEIGHT);
    window_drag_area(ui, strip);
    ui.add_space(TRAFFIC_LIGHTS_HEIGHT);
    ui.spacing_mut().item_spacing.y = 2.0;

    if back_row(ui) {
        *open = false;
    }
    ui.add_space(space::S);
    let query = search_field(ui);
    ui.add_space(space::S);
    let height = ui.available_height() - FOOTER_HEIGHT;
    ScrollArea::vertical().max_height(height).auto_shrink(false).show(ui, |ui| {
        if query.trim().is_empty() {
            ui.data_mut(|d| d.remove::<Vec<Entry>>(entries_id()));
            pages(ui, page);
        } else {
            results(ui, page, &query, everything);
        }
    });
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        let version = concat!("Repodeck ", env!("CARGO_PKG_VERSION"));
        ui.label(RichText::new(version).size(TEXT_CAPTION).color(muted(ui)));
    });
}

fn entries_id() -> Id {
    Id::unique("settings-search-entries")
}

fn query_id() -> Id {
    Id::unique("settings-search")
}

fn pages(ui: &mut Ui, page: &mut Page) {
    for (index, (group, pages)) in GROUPS.iter().enumerate() {
        ui.add_space(if index == 0 { space::XS } else { space::L });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new(group.to_uppercase()).font(design::medium(TEXT_CAPTION)).color(muted(ui)));
        });
        ui.add_space(space::XS);
        for &p in *pages {
            if item(ui, p, *page == p) {
                *page = p;
            }
            if *page == p {
                sections(ui, p);
            }
        }
    }
}

/// The sections of `page`, joined by a line down from its icon; a click scrolls to one.
fn sections(ui: &mut Ui, page: Page) {
    let sections = index::sections(ui.ctx());
    if sections.len() < 2 {
        return;
    }
    let top = ui.cursor().top() + space::XS;
    ui.add_space(space::XS);
    for section in sections {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), SECTION_HEIGHT), Sense::click());
        let color = if response.hovered() { ui.visuals().strong_text_color() } else { muted(ui) };
        let mut text = row_ui(ui, rect.with_min_x(rect.left() + 26.0));
        text.add(
            Label::new(RichText::new(&section).size(TEXT_SECONDARY).color(color))
                .selectable(false)
                .truncate(),
        );
        if response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked() {
            index::go_to(ui.ctx(), Entry { page, section, title: None });
        }
    }
    let x = ui.max_rect().left() + 10.0 + ICON_SIZE / 2.0;
    ui.painter().vline(x, top..=ui.cursor().top(), Stroke::new(1.0, design::hairline(ui)));
    ui.add_space(space::S);
}

fn results(ui: &mut Ui, page: &mut Page, query: &str, everything: impl FnOnce(&mut Ui) -> Vec<Entry>) {
    let known: Option<Vec<Entry>> = ui.data(|d| d.get_temp(entries_id()));
    let entries = known.unwrap_or_else(|| {
        let entries = everything(ui);
        ui.data_mut(|d| d.insert_temp(entries_id(), entries.clone()));
        entries
    });
    let found = index::search(&entries, query);
    if found.is_empty() {
        design::empty_state(ui, "No matching settings");
        return;
    }
    let mut picked = ui.input(|i| i.key_pressed(Key::Enter)).then(|| found[0].clone());
    for entry in found {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), RESULT_HEIGHT), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, RADIUS, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let inner = rect.shrink2(vec2(10.0, 5.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
        child.spacing_mut().item_spacing.y = 1.0;
        let title = entry.title.as_ref().unwrap_or(&entry.section);
        child.add(Label::new(RichText::new(title).size(TEXT_BODY)).selectable(false).truncate());
        let place = match &entry.title {
            Some(_) => format!("{} › {}", entry.page.title(), entry.section),
            None => entry.page.title().to_string(),
        };
        let place = RichText::new(place).size(TEXT_CAPTION).color(muted(ui));
        child.add(Label::new(place).selectable(false).truncate());
        if response.clicked() {
            picked = Some(entry.clone());
        }
    }
    if let Some(entry) = picked {
        *page = entry.page;
        index::go_to(ui.ctx(), entry);
    }
}

/// The search box; returns what is typed in it.
fn search_field(ui: &mut Ui) -> String {
    let mut query: String = ui.data(|d| d.get_temp(query_id())).unwrap_or_default();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), Sense::hover());
    let field = TextEdit::singleline(&mut query)
        .hint_text("Type to search")
        .frame(eframe::egui::Frame::NONE)
        .desired_width(f32::INFINITY);
    let text = rect.with_min_x(rect.left() + 34.0).shrink2(vec2(0.0, 8.0)).with_max_x(rect.right() - 8.0);
    let response = ui.place(text, field);
    let stroke = if response.has_focus() {
        Stroke::new(1.0, ui.visuals().hyperlink_color)
    } else {
        Stroke::new(1.0, design::hairline(ui).gamma_multiply(1.4))
    };
    ui.painter().rect_stroke(rect, RADIUS, stroke, StrokeKind::Inside);
    let icon = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(15.0, 15.0));
    icons::paint(ui, icon, Icon::Search, muted(ui));
    ui.data_mut(|d| d.insert_temp(query_id(), query.clone()));
    query
}

/// "‹ Back to app" with an `esc` key hint; returns whether it was clicked.
fn back_row(ui: &mut Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), Sense::click());
    highlight(ui, &response, false);
    let mut child = row_ui(ui, rect);
    // Selectable labels would be interactive and steal the row's hover where the text is.
    child.add(Label::new(RichText::new("‹").size(16.0).color(muted(ui))).selectable(false));
    child.add(Label::new(RichText::new("Back to app").size(TEXT_BODY)).selectable(false));
    let galley = ui.painter().layout_no_wrap("esc".into(), FontId::monospace(TEXT_CAPTION), muted(ui));
    let badge = Rect::from_center_size(
        pos2(rect.right() - 10.0 - galley.size().x / 2.0 - 6.0, rect.center().y),
        galley.size() + vec2(12.0, 6.0),
    );
    let stroke = Stroke::new(1.0, design::hairline(ui).gamma_multiply(1.4));
    let fill = ui.visuals().text_color().gamma_multiply(0.06);
    ui.painter().rect(badge, RADIUS_CHIP, fill, stroke, StrokeKind::Inside);
    ui.painter().galley(badge.center() - galley.size() / 2.0, galley, muted(ui));
    response.clicked()
}

fn item(ui: &mut Ui, page: Page, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), Sense::click());
    highlight(ui, &response, selected);
    let ink = if selected { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let mut child = row_ui(ui, rect);
    child.add(icons::image(page.icon(), ICON_SIZE).tint(ink.gamma_multiply(0.85)));
    let title = RichText::new(page.title()).font(design::medium(TEXT_BODY)).color(ink);
    child.add(Label::new(title).selectable(false));
    response.clicked()
}

fn highlight(ui: &Ui, response: &Response, selected: bool) {
    let ink = ui.visuals().text_color();
    if selected {
        ui.painter().rect_filled(response.rect, RADIUS, ink.gamma_multiply(0.10));
    } else if response.hovered() {
        ui.painter().rect_filled(response.rect, RADIUS, ink.gamma_multiply(0.05));
    }
    design::focus_ring(ui, response, RADIUS);
}

/// Lays a row's content out in `rect`, from the left and centred on its middle.
fn row_ui(ui: &mut Ui, rect: Rect) -> Ui {
    let inner = rect.shrink2(vec2(10.0, 0.0));
    let mut child =
        ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    child.spacing_mut().item_spacing.x = 10.0;
    child
}
