//! The right-hand panel, toggled with ⌘B in every view: the folder tree, search across files, or
//! the skills, prompts and MCP servers library, picked from a row of icons across its top.

use eframe::egui::{Align, Layout, RichText, ScrollArea, Stroke, Ui, UiBuilder};

use super::Action;
use super::activity_bar;
use super::design::TEXT_CAPTION;
use super::file_explorer;
use super::library_panel;
use super::search_panel;
use crate::file_tree::FileTree;
use crate::library_cache::LibraryCache;
use crate::model::{AppState, Repo, SidePanel};
use crate::text_search_runner::TextSearch;

/// What the sidebar draws from besides the app state.
pub struct Sources<'a> {
    pub tree: &'a mut FileTree,
    pub search: &'a mut TextSearch,
    pub library: &'a LibraryCache,
}

pub fn show(ui: &mut Ui, state: &AppState, repo: &Repo, sources: Sources<'_>, actions: &mut Vec<Action>) {
    let Sources { tree, search, library } = sources;
    let panel = state.code_panel;
    // The icons across the top.
    let area = ui.available_rect_before_wrap();
    // The bar and the view are child UIs, which don't grow this one: claim the width here, or the
    // panel snaps back to its minimum size and can't be resized.
    ui.expand_to_include_rect(area);
    let bar = area.with_max_y(area.top() + activity_bar::HEIGHT);
    let mut bar_ui =
        ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)));
    bar_ui.spacing_mut().item_spacing.x = 2.0;
    activity_bar::show(&mut bar_ui, panel, actions);
    ui.painter().hline(area.x_range(), bar.bottom(), Stroke::new(1.0, state.settings.theme.border()));
    let content = area.with_min_y(bar.bottom() + 8.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
    let ui = &mut ui;
    match panel {
        SidePanel::Files => explorer(ui, state, repo, tree, actions),
        SidePanel::Search => search_panel::show(ui, search, repo, actions),
        SidePanel::Library => {
            ScrollArea::vertical()
                .id_salt("library-panel")
                .auto_shrink(false)
                .show(ui, |ui| library_panel::show(ui, repo, &state.settings, library, actions));
        }
    }
}

fn explorer(ui: &mut Ui, state: &AppState, repo: &Repo, tree: &mut FileTree, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(RichText::new(repo.name.to_uppercase()).size(TEXT_CAPTION).strong());
    });
    ui.add_space(2.0);
    let open_file = repo.active_tab.and_then(|id| repo.tabs.iter().find(|t| t.id == id)?.file.clone());
    tree.set_show_ignored(state.show_ignored_files);
    ScrollArea::vertical().id_salt("code-explorer").auto_shrink(false).show(ui, |ui| {
        file_explorer::directory(ui, tree, repo, &repo.path, 0, open_file.as_deref(), actions);
    });
}
