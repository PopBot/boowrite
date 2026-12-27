// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod controller;
mod hotkeys;
mod mac;
mod models;
mod settings;
mod state;
mod ui;
mod writer;

use std::sync::mpsc;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use voice::history::History;

fn main() {
    let shortcuts = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| hotkeys::pressed(app, shortcut, event.state()))
        .build();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| ui::show_window(app, None)))
        .plugin(shortcuts)
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::download_models,
            commands::stop_download,
            commands::ask_microphone,
            commands::ask_accessibility,
            commands::settings,
            commands::change_settings,
            commands::starts_at_login,
            commands::start_at_login,
            commands::microphones,
            commands::shortcut_label,
            commands::check_shortcut,
            commands::pause_shortcuts,
            commands::history,
            commands::delete_history,
            commands::copy,
            commands::pick_folder,
        ])
        .setup(|app| {
            let handle = app.handle();
            let (events, inbox) = mpsc::channel();
            let (jobs, queue) = mpsc::channel();
            let settings = settings::load(handle);
            let history =
                open_history(handle).inspect_err(|error| eprintln!("history: {error:#}")).ok();
            app.manage(state::Shared::new(settings, history, events.clone(), jobs.clone()));
            ui::create(handle)?;
            controller::start(handle.clone(), (events, inbox), (jobs, queue))?;
            hotkeys::apply(handle, &state::settings(handle).shortcuts);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing a window must not quit the app. It lives in the menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("BooWrite could not start");
    app.run(|app, event| match event {
        // Clicking the Dock icon.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => ui::show_window(app, None),
        RunEvent::Exit => mac::sound::unmute_others(),
        _ => {}
    });
}

fn open_history(app: &AppHandle) -> anyhow::Result<History> {
    let folder = app.path().app_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    History::open(&folder.join("history.db"))
}
