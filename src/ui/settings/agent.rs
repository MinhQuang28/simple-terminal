use eframe::egui::{ComboBox, Ui};

use super::controls::{card, section_label, segmented};
use super::fields::{picker_visuals, text_field};
use crate::model::{AgentRenderer, Settings};
use crate::new_tab::{AGENTS, known_agent};

const COMMAND_WIDTH: f32 = 280.0;
const PROVIDER_WIDTH: f32 = 160.0;

pub fn show(ui: &mut Ui, settings: &mut Settings) {
    section_label(ui, "Default agent");
    card(ui, |card| {
        card.row("Provider", "Choosing one fills in the two commands below.", |ui| {
            let current = known_agent(&settings.agent_command);
            picker_visuals(ui);
            ComboBox::from_id_salt("agent-provider")
                .selected_text(current.map_or("Custom", |agent| agent.name))
                .width(PROVIDER_WIDTH)
                .show_ui(ui, |ui| {
                    for agent in AGENTS {
                        // One without hooks has nothing to report or resume by.
                        let Some(resume) = agent.resume else { continue };
                        if ui.selectable_label(current == Some(agent), agent.name).clicked() {
                            settings.agent_command = agent.program.into();
                            settings.agent_resume_command = resume.into();
                        }
                    }
                });
        });
        card.row("New session command", "Runs in tabs opened with “New Claude session”.", |ui| {
            text_field(ui, &mut settings.agent_command, "claude", COMMAND_WIDTH, true);
        });
        card.row("Restored session command", "Resumes the conversation after Repodeck restarts.", |ui| {
            text_field(ui, &mut settings.agent_resume_command, "claude --continue", COMMAND_WIDTH, true);
        });
    });

    section_label(ui, "Display");
    card(ui, |card| {
        card.row(
            "Renderer",
            "Classic keeps the conversation in the pane's scrollback: smooth scrolling, searchable, still \
             there after Claude exits. Fullscreen lets Claude scroll its own transcript. For new sessions.",
            |ui| {
                segmented(
                    ui,
                    &mut settings.agent_renderer,
                    &[(AgentRenderer::Classic, "Classic"), (AgentRenderer::Fullscreen, "Fullscreen")],
                );
            },
        );
        card.switch(
            "Prompt at the bottom",
            "With the Classic renderer, keep the prompt box at the pane's bottom edge.",
            &mut settings.agent_prompt_at_bottom,
        );
    });

    section_label(ui, "Claude account");
    card(ui, |card| {
        card.switch(
            "Use subscription",
            "Hide ANTHROPIC_API_KEY and ANTHROPIC_AUTH_TOKEN from Claude, so it uses your subscription \
             instead of billing per token. Kept when ANTHROPIC_BASE_URL points elsewhere. For new sessions.",
            &mut settings.agent_hide_api_keys,
        );
    });
}
