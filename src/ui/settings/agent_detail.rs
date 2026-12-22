//! What can be set for the agent picked in Settings → Agents.

use eframe::egui::{Align, Layout, RichText, Ui, UiBuilder, vec2};

use super::controls::{action, caption, inner_card, segmented};
use super::fields::text_field;
use super::index;
use crate::agent_commands::AgentCommands;
use crate::agent_launch::{Agent, agent_of};
use crate::model::{AgentRenderer, Settings};
use crate::new_tab::{NewTab, known_agent};
use crate::ui::design::{self, TEXT_SECONDARY, TEXT_TITLE, space};
use crate::ui::program_icon;
use crate::ui::widgets::muted;

const ICON_SIZE: f32 = 34.0;
const RENDERER: &str = "Renderer";
const SUBSCRIPTION: &str = "Use subscription";
/// Rows only Claude has.
pub const CLAUDE_ONLY: [&str; 2] = [RENDERER, SUBSCRIPTION];

pub fn show(ui: &mut Ui, settings: &mut Settings, what: NewTab, next: &mut NewTab) {
    let agent = match what {
        NewTab::Agent(agent) => Some(agent),
        _ => known_agent(&settings.agent_command),
    };
    let is_default = what == NewTab::DefaultAgent;
    let has_hooks = agent.is_none_or(|agent| agent.resume.is_some());
    header(ui, settings, what, |ui, settings| {
        if is_default {
            ui.label(RichText::new("Default agent").size(TEXT_SECONDARY).color(muted(ui)));
        } else if has_hooks && action(ui, "Make default").clicked() {
            settings.make_default(agent);
            *next = NewTab::DefaultAgent;
        }
    });

    ui.add_space(space::L);
    caption(ui, "Commands");
    let mut commands = match agent {
        Some(agent) => settings.typed_commands(agent),
        None => settings.default_commands(),
    };
    let before = commands.clone();
    let hints = agent.map(AgentCommands::built_in).unwrap_or_default();
    // Each agent's fields are its own, so undo can't bring another's text in.
    let salt = agent.filter(|_| !is_default).map_or("default", |agent| agent.program);
    ui.push_id(salt, |ui| {
        inner_card(ui, |card| {
            card.block(|ui| {
                command(ui, "New session", "Runs in a new tab.", &mut commands.start, &hints.start);
            });
            if has_hooks {
                let about = "Picks the conversation up after Repodeck restarts.";
                card.block(|ui| command(ui, "Restored session", about, &mut commands.resume, &hints.resume));
            }
        });
    });
    let is_claude =
        agent_of(&commands.start) == Some(Agent::Claude) || agent.is_some_and(|a| a.program == "claude");
    if commands != before {
        match agent {
            Some(agent) if !is_default => settings.set_commands(agent, commands),
            _ => settings.set_default_commands(commands),
        }
    }
    if is_claude {
        claude(ui, settings);
    }
}

/// The agent's icon, name and what it is here, with `control` at the right.
fn header(ui: &mut Ui, settings: &mut Settings, what: NewTab, control: impl FnOnce(&mut Ui, &mut Settings)) {
    let about = match what {
        NewTab::Agent(agent) if agent.resume.is_none() => "Runs as a plain program in a terminal tab.",
        NewTab::DefaultAgent if known_agent(&settings.agent_command).is_none() => "A command of your own.",
        _ => "Tells Repodeck when it works, asks or is done.",
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), eframe::egui::Sense::hover());
    let mut row = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    control(&mut row, settings);
    row.with_layout(Layout::left_to_right(Align::Center), |ui| {
        program_icon::icon(ui, ICON_SIZE, what.icon(settings));
        ui.add_space(space::XS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let name = RichText::new(what.label(settings)).font(design::medium(TEXT_TITLE));
            ui.add(eframe::egui::Label::new(name.color(ui.visuals().strong_text_color())).truncate());
            let about = RichText::new(about).size(TEXT_SECONDARY).color(muted(ui));
            ui.add(eframe::egui::Label::new(about).truncate());
        });
    });
}

/// A command with its title above it, as wide as the card.
fn command(ui: &mut Ui, title: &str, about: &str, text: &mut String, hint: &str) {
    index::row(ui, title);
    ui.label(RichText::new(title).font(design::medium(14.0)).color(ui.visuals().strong_text_color()));
    ui.label(RichText::new(about).size(TEXT_SECONDARY).color(muted(ui)));
    ui.add_space(space::XS);
    text_field(ui, text, hint, ui.available_width(), true);
}

fn claude(ui: &mut Ui, settings: &mut Settings) {
    ui.add_space(space::L);
    caption(ui, "Display");
    inner_card(ui, |card| {
        card.row(
            RENDERER,
            "Classic keeps the conversation in the pane's scrollback, still there after Claude exits. \
             Fullscreen lets Claude scroll its own transcript. For new sessions.",
            |ui| {
                let options =
                    [(AgentRenderer::Classic, "Classic"), (AgentRenderer::Fullscreen, "Fullscreen")];
                segmented(ui, &mut settings.agent_renderer, &options);
            },
        );
    });
    ui.add_space(space::L);
    caption(ui, "Account");
    inner_card(ui, |card| {
        card.switch(
            SUBSCRIPTION,
            "Hide ANTHROPIC_API_KEY and ANTHROPIC_AUTH_TOKEN from Claude, so it uses your subscription \
             instead of billing per token. Kept when ANTHROPIC_BASE_URL points elsewhere. For new sessions.",
            &mut settings.agent_hide_api_keys,
        );
    });
}
