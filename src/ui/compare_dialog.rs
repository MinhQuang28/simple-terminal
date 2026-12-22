//! Asks for one task and the two agents to give it to, each in a worktree of its own.

use eframe::egui::{ComboBox, RichText, Ui};
use uuid::Uuid;

use super::design::{TEXT_CAPTION, space};
use super::dialog_kit::{self as kit, Tone};
use super::settings::fields::picker_visuals;
use super::widgets::muted;

/// An agent a side can run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// `None` for the agent command of Settings.
    pub command: Option<String>,
}

pub struct CompareDialog {
    pub repo: Uuid,
    /// What both sides start from: a branch, or "the current commit".
    from: String,
    choices: Vec<Choice>,
    picks: [usize; 2],
    prompt: String,
}

impl CompareDialog {
    pub fn new(repo: Uuid, from: String, choices: Vec<Choice>) -> Self {
        // Two different agents when there are two: the comparison most often wanted.
        let picks = [0, usize::from(choices.len() > 1)];
        Self { repo, from, choices, picks, prompt: String::new() }
    }
}

#[derive(Default)]
pub struct Outcome {
    pub close: bool,
    pub start: Option<(String, [Choice; 2])>,
}

pub fn show(ui: &mut Ui, dialog: &mut CompareDialog) -> Outcome {
    let mut outcome = Outcome::default();
    kit::title(ui, "Compare two agents");
    let about = format!(
        "Both get this task, each in a new worktree from {}, without your uncommitted changes. \
         Then you keep the better one. It uses twice as much of your limits.",
        dialog.from
    );
    kit::description(ui, &about);
    let (field, entered) = kit::prompt_area(ui, &mut dialog.prompt, "Task for both agents…", 4);
    kit::focus_initially(ui, &field);
    ui.columns(2, |columns| {
        for (index, ui) in columns.iter_mut().enumerate() {
            ui.spacing_mut().item_spacing.y = space::XS;
            let caption = ["First agent", "Second agent"][index];
            ui.label(RichText::new(caption).size(TEXT_CAPTION).color(muted(ui)));
            picker_visuals(ui);
            let pick = &mut dialog.picks[index];
            ComboBox::from_id_salt(("compare-agent", index))
                .selected_text(&dialog.choices[*pick].label)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (choice, option) in dialog.choices.iter().enumerate() {
                        ui.selectable_value(pick, choice, &option.label);
                    }
                });
        }
    });
    if dialog.choices.len() == 1 {
        let hint = "Add others, such as Codex or another model, in Settings → Presets & layouts.";
        ui.label(RichText::new(hint).size(TEXT_CAPTION).color(muted(ui)));
    }
    kit::actions_row(ui, |ui| {
        let prompt = dialog.prompt.trim();
        let ready = !prompt.is_empty();
        let clicked =
            ui.add_enabled_ui(ready, |ui| kit::button(ui, "Start both", Tone::Primary).clicked()).inner;
        if (clicked || entered) && ready {
            let agents = dialog.picks.map(|pick| dialog.choices[pick].clone());
            outcome.start = Some((prompt.to_string(), agents));
        }
        outcome.close = kit::button(ui, "Cancel", Tone::Secondary).clicked();
    });
    outcome
}
