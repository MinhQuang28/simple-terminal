/// The app bundle's identifier, as in Cargo.toml's bundle metadata; macOS keys permissions and
/// icon caches by it.
pub const BUNDLE_ID: &str = "co.egohub.repodeck";

mod agent_events;
mod agent_health;
mod agent_commands;
mod agent_launch;
mod agent_question;
mod agent_usage;
mod antigravity_hooks;
mod app;
mod app_actions;
mod app_add_project;
mod app_agent_sheets;
mod app_attach;
mod app_code;
mod app_commands;
mod app_comparison;
mod app_dock;
mod app_files;
mod app_git;
mod app_icon;
mod app_layout;
mod app_layouts;
#[cfg(target_os = "macos")]
mod app_menu;
mod app_notices;
mod app_notification_reply;
mod app_open_folder;
mod app_panes;
mod app_pr;
mod app_prompts;
mod app_questions;
mod app_resume_session;
mod app_shortcuts;
mod app_split;
mod app_turns;
mod app_worktree;
mod attention;
mod auto_fetch;
mod bench;
mod chat_files;
mod claude_endpoint;
mod claude_history;
mod claude_models;
mod claude_permissions;
mod claude_skill;
mod claude_status_line;
mod cli;
mod cli_agent_info;
mod cli_commands;
mod clipboard_image;
mod code_format;
mod comparison;
mod codex_launch;
mod contrast;
mod definitions;
mod detached;
mod diff;
mod editor;
mod event_log;
mod external_editor;
mod field_outline;
mod file_drag;
mod file_icon_files;
mod file_icons;
mod file_index;
mod file_tree;
mod find_box;
mod finder_service;
mod font_catalog;
mod font_install;
mod git_branch;
mod git_commit;
mod git_ignore;
mod git_plus;
mod git_status;
mod git_sync;
mod git_view_history;
mod git_view_merge;
mod git_view_store;
mod git_watcher;
mod inbox;
mod keymap;
mod keymap_edit;
mod keymap_hint;
mod keymap_labels;
mod layout_preset;
mod library;
mod library_cache;
mod model;
mod new_tab;
mod notification_permission;
#[cfg(target_os = "macos")]
mod notification_post;
mod pane_layout;
mod pasteboard_files;
mod plugin_skills;
mod port_probe;
mod pr_status;
mod program_icon_files;
mod programs;
mod prompt_queue;
mod prompt_text;
mod repo_view;
mod session_pool;
mod shell_env;
mod shell_events;
mod shell_integration;
mod socket_agent_info;
mod socket_agents;
mod socket_api;
mod socket_commands;
mod socket_control;
mod socket_queries;
mod socket_worktree;
mod store;
mod symbol_fallback_fonts;
mod tab_title;
mod task_brief;
mod terminal;
mod terminal_search;
mod text_search;
mod text_search_runner;
mod theme;
mod theme_presets;
mod trash;
mod turn_changes;
mod ui;
mod usage_limits;
mod usage_pace;
mod window_activity;
mod worktree;
mod worktree_branch_name;
mod worktree_discovery;
mod worktree_guard;
mod worktree_include;

use eframe::egui;

/// Drops variables a parent Claude Code session sets for its children. Otherwise, when Repodeck is
/// launched from such a session, agents in its terminals think they are nested and stop saving
/// transcripts (so `claude --continue` finds nothing). Settings the user exports in their shell
/// profile come back because terminals run login shells.
fn drop_parent_agent_env() {
    let inherited: Vec<_> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.to_str().is_some_and(|n| n.starts_with("CLAUDE") || n == "AI_AGENT"))
        .collect();
    for name in inherited {
        // SAFETY: called first in `main`, before any other thread exists to read the environment.
        unsafe { std::env::remove_var(name) };
    }
}

fn main() -> eframe::Result {
    if cli::run() {
        return Ok(());
    }
    if std::env::args_os().len() > 1 {
        eprintln!("{}", cli::USAGE);
        std::process::exit(2);
    }
    drop_parent_agent_env();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    claude_skill::install();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Repodeck")
            // An empty icon stops eframe from replacing the bundle's Dock icon with its own.
            .with_icon(egui::IconData::default())
            .with_app_id("dev.repodeck.app")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([760.0, 480.0])
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        persist_window: true,
        ..Default::default()
    };
    eframe::run_native("Repodeck", options, Box::new(|cc| Ok(Box::new(app::RepodeckApp::new(cc)))))
}
