//! What the app's own window may ask for.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use voice::{
    history::Entry,
    recorder::{self, Microphone},
    shortcut::{self, Purpose, Shortcut, Verdict},
};

use crate::{
    hotkeys,
    mac::{clash, login, paste, permissions, system_keys},
    models,
    settings::Settings,
    state::{self, Engine},
};

/// Errors are shown in the window, so they are plain text.
type Answer<T> = Result<T, String>;

const PAGE: u32 = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    microphone: permissions::Microphone,
    accessibility: bool,
    accessibility_renamed: bool,
    speech: Engine,
    cleanup: Engine,
    clash: Option<&'static str>,
    models: models::Here,
    download: models::News,
}

#[tauri::command]
pub fn status(app: AppHandle) -> Status {
    Status {
        microphone: permissions::microphone(),
        accessibility: permissions::accessibility_allowed(),
        accessibility_renamed: permissions::accessibility_renamed(),
        speech: state::speech(&app),
        cleanup: state::cleanup(&app),
        clash: clash::running(),
        models: models::here(&app),
        download: models::news(),
    }
}

/// Get what None and Light need, or everything.
#[tauri::command]
pub async fn download_models(app: AppHandle, everything: bool) -> Answer<()> {
    models::download(&app, everything)
}

#[tauri::command]
pub async fn stop_download() {
    models::stop();
}

#[tauri::command]
pub fn ask_microphone() {
    permissions::ask_microphone();
}

#[tauri::command]
pub fn ask_accessibility() {
    permissions::ask_accessibility();
}

#[tauri::command]
pub fn settings(app: AppHandle) -> Settings {
    state::settings(&app)
}

#[tauri::command]
pub async fn change_settings(app: AppHandle, settings: Settings) -> Answer<()> {
    state::change_settings(&app, settings).map_err(|error| format!("Not saved: {error}"))
}

#[tauri::command]
pub fn starts_at_login() -> bool {
    login::enabled()
}

#[tauri::command]
pub async fn start_at_login(on: bool) -> Answer<()> {
    login::set(on).map_err(|error| error.to_string())
}

#[derive(Serialize)]
pub struct Microphones {
    automatic: Option<String>,
    all: Vec<Microphone>,
}

#[tauri::command]
pub async fn microphones() -> Answer<Microphones> {
    let (automatic, all) = recorder::microphones().map_err(|error| error.to_string())?;
    Ok(Microphones { automatic, all })
}

/// How to show a shortcut to a person.
#[tauri::command]
pub fn shortcut_label(shortcut: Shortcut) -> String {
    shortcut.label()
}

#[tauri::command]
pub fn check_shortcut(app: AppHandle, purpose: Purpose, shortcut: Shortcut) -> Verdict {
    let current = state::settings(&app).shortcuts;
    let verdict = shortcut::check(purpose, &shortcut, &current, &system_keys::list());
    match clash::running() {
        Some(other) if verdict == Verdict::Fine => {
            Verdict::Careful(format!("{other} is running. Make sure it uses a different shortcut."))
        }
        _ => verdict,
    }
}

/// Switch all shortcuts off while a new one is being pressed, then on again.
#[tauri::command]
pub async fn pause_shortcuts(app: AppHandle, on: bool) {
    if on {
        hotkeys::pause(&app);
    } else {
        hotkeys::apply(&app, &state::settings(&app).shortcuts);
    }
}

#[tauri::command]
pub async fn history(app: AppHandle, search: String, before: Option<i64>) -> Answer<Vec<Entry>> {
    state::with_history(&app, |history| history.find(&search, before, PAGE))
        .map_err(|error| error.to_string())
}

/// Delete one entry, or everything when `id` is missing.
#[tauri::command]
pub async fn delete_history(app: AppHandle, id: Option<i64>) -> Answer<()> {
    state::forget_last(&app);
    state::with_history(&app, |history| match id {
        Some(id) => history.delete(id),
        None => history.delete_all(),
    })
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn copy(text: String) -> Answer<()> {
    paste::copy(&text).map_err(|error| error.to_string())
}

/// Ask for a folder. Nothing is returned when the question is cancelled.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    let folder = app.dialog().file().set_title("Choose a project folder").blocking_pick_folder()?;
    Some(folder.into_path().ok()?.to_string_lossy().into_owned())
}
