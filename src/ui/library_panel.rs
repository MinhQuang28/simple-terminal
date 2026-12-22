use std::path::Path;

use eframe::egui::{Align, Id, Label, Layout, RichText, TextEdit, Ui};

use super::Action;
use super::context_menu::{Item, divider};
use super::design::{self, TEXT_BODY, TEXT_CAPTION};
use super::icons::Icon;
use super::spinner::loading_spinner;
use super::widgets::{accent, glyph_button, muted, right_aligned, row, row_hovered, row_sized, tag};
use crate::library::{McpServer, Skill};
use crate::library_cache::LibraryCache;
use crate::model::{Repo, Settings};

/// Prompts, skills and MCP servers available to agents in the selected repo.
pub fn show(
    ui: &mut Ui,
    repo: &Repo,
    settings: &Settings,
    library: &LibraryCache,
    actions: &mut Vec<Action>,
) {
    section(ui, "Prompts", Some(Action::OpenEditPrompt(None)), actions);
    if settings.prompts.is_empty() {
        let keys = crate::keymap_hint::hint("palette.prompts");
        let text = match keys.as_str() {
            "" => "Reusable snippets to paste into a pane.".to_string(),
            keys => format!("Reusable snippets to paste into a pane. {keys} picks one from the keyboard."),
        };
        hint(ui, &text);
    }
    for (index, prompt) in settings.prompts.iter().enumerate() {
        let (response, ()) = row(ui, false, 0.0, |ui| {
            let first = prompt.text.lines().next().unwrap_or_default();
            ui.add(Label::new(RichText::new(&prompt.name).size(TEXT_BODY)).truncate().selectable(false));
            ui.add(
                Label::new(RichText::new(first).size(TEXT_CAPTION).color(muted(ui)))
                    .truncate()
                    .selectable(false),
            );
        });
        if response.clicked() {
            actions.push(Action::InsertPrompt(prompt.text.clone()));
        }
        response.on_hover_text(&prompt.text).context_menu(|ui| {
            if Item::new(Icon::Rename, "Edit…").clicked(ui) {
                actions.push(Action::OpenEditPrompt(Some(index)));
            }
            divider(ui);
            if Item::new(Icon::Trash, "Delete").danger().clicked(ui) {
                actions.push(Action::DeletePrompt(index));
            }
        });
    }

    // Scanned in the background: reading every SKILL.md and ~/.claude.json takes milliseconds.
    let Some(library) = library.get(&repo.path) else {
        section(ui, "Skills", None, actions);
        ui.horizontal(|ui| {
            loading_spinner(ui, 12.0);
            ui.label(RichText::new("Loading…").color(muted(ui)));
        });
        return;
    };
    section(ui, "Skills", None, actions);
    if library.skills.is_empty() {
        hint(ui, "No skills in ~/.claude/skills, this repo's .claude/skills or installed plugins.");
    }
    // A long list (plugins bring many) gets a filter.
    let filter = if library.skills.len() > 8 { filter_field(ui) } else { String::new() };
    for skill in matching(&library.skills, &filter) {
        ui.push_id(&skill.file, |ui| skill_row(ui, repo, skill, actions));
    }

    section(ui, "MCP servers", None, actions);
    if library.servers.is_empty() {
        hint(ui, "No servers in .mcp.json or ~/.claude.json.");
    }
    for server in &library.servers {
        server_row(ui, repo, server, actions);
    }
}

fn section(ui: &mut Ui, title: &str, add: Option<Action>, actions: &mut Vec<Action>) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        design::section_label(ui, title);
        if let Some(action) = add {
            right_aligned(ui, |ui| {
                ui.add_space(6.0);
                if glyph_button(ui, "+").on_hover_text("New prompt").clicked() {
                    actions.push(action);
                }
            });
        }
    });
    ui.add_space(2.0);
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(Label::new(RichText::new(text).size(TEXT_CAPTION).color(muted(ui))).wrap());
}

/// A skill: whether it is on, its name and where it comes from, what it does under that; "Use"
/// types its command into the active pane, a click opens its SKILL.md.
fn skill_row(ui: &mut Ui, repo: &Repo, skill: &Skill, actions: &mut Vec<Action>) {
    let (response, ()) = row_sized(ui, false, 0.0, 40.0, |ui| {
        let hovered = row_hovered(ui);
        right_aligned(ui, |ui| {
            ui.add_space(4.0);
            if hovered && skill.enabled {
                let use_it = tag(ui, "Use", accent(ui))
                    .on_hover_text(format!("Type {} into the agent", skill.command()));
                if use_it.clicked() {
                    actions.push(Action::InsertPrompt(format!("{} ", skill.command())));
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                // Plugin skills stay as the plugin ships them.
                if skill.plugin.is_none() {
                    let mut enabled = skill.enabled;
                    if ui.checkbox(&mut enabled, "").on_hover_text("Enabled for Claude Code").changed() {
                        actions.push(Action::SetSkillEnabled { file: skill.file.clone(), enabled });
                    }
                } else {
                    ui.add_space(22.0);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let color = if skill.enabled { ui.visuals().text_color() } else { muted(ui) };
                        let name = RichText::new(&skill.name).size(TEXT_BODY).color(color);
                        ui.add(Label::new(name).truncate().selectable(false));
                        match (&skill.plugin, skill.project) {
                            (Some(plugin), _) => _ = tag(ui, plugin, muted(ui)),
                            (None, true) => _ = tag(ui, "repo", muted(ui)),
                            _ => {}
                        }
                    });
                    let about =
                        if skill.description.is_empty() { "No description" } else { &skill.description };
                    let about = RichText::new(about).size(TEXT_CAPTION).color(muted(ui));
                    ui.add(Label::new(about).truncate().selectable(false));
                });
            });
        });
    });
    let hover = if skill.description.is_empty() {
        skill.file.display().to_string()
    } else {
        skill.description.clone()
    };
    let response = response.on_hover_text(hover);
    if response.clicked() {
        actions.push(Action::OpenFile { repo: repo.id, path: skill.file.clone() });
    }
    response.context_menu(|ui| {
        if Item::new(Icon::Agent, &format!("Use in agent ({})", skill.command())).clicked(ui) {
            actions.push(Action::InsertPrompt(format!("{} ", skill.command())));
        }
        if Item::new(Icon::File, "Open SKILL.md").clicked(ui) {
            actions.push(Action::OpenFile { repo: repo.id, path: skill.file.clone() });
        }
        if Item::new(Icon::Copy, "Copy command").clicked(ui) {
            ui.ctx().copy_text(skill.command());
        }
    });
}

/// Skills whose name, plugin or description holds `filter`, case ignored.
fn matching<'a>(skills: &'a [Skill], filter: &str) -> Vec<&'a Skill> {
    let filter = filter.trim().to_lowercase();
    let holds = |s: &Skill| {
        [Some(&s.name), s.plugin.as_ref(), Some(&s.description)]
            .into_iter()
            .flatten()
            .any(|t| t.to_lowercase().contains(&filter))
    };
    skills.iter().filter(|s| filter.is_empty() || holds(s)).collect()
}

/// A filter over a long skills list, kept between frames.
fn filter_field(ui: &mut Ui) -> String {
    let id = Id::unique("library-skill-filter");
    let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let edit = TextEdit::singleline(&mut text).hint_text("Filter skills").desired_width(f32::INFINITY);
    if ui.add(edit).changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    text
}

fn server_row(ui: &mut Ui, repo: &Repo, server: &McpServer, actions: &mut Vec<Action>) {
    let (response, ()) = row(ui, false, 0.0, |ui| {
        ui.add(Label::new(RichText::new(&server.name).size(TEXT_BODY)).truncate().selectable(false));
        ui.add(
            Label::new(RichText::new(&server.target).size(TEXT_CAPTION).color(muted(ui)))
                .truncate()
                .selectable(false),
        );
        if server.project {
            tag(ui, "repo", muted(ui));
        }
    });
    let config: &Path = &server.config;
    if response.on_hover_text(format!("Open {}", config.display())).clicked() {
        actions.push(Action::OpenFile { repo: repo.id, path: config.to_path_buf() });
    }
}
