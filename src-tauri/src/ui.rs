//! The menu bar icon and its menu, the pill and the window.

use std::sync::OnceLock;

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Wry,
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{TrayIcon, TrayIconBuilder},
};
use voice::{cleanup::Level, style::Formality};

use crate::{
    mac::{overlay, paste, permissions, sound},
    settings::{Settings, Theme},
    state::{self, Transcript},
};

const PILL: &str = "pill";
const WINDOW: &str = "main";

const LEVELS: [(Level, &str, &str); 4] = [
    (Level::None, "level-none", "None: exactly what I say"),
    (Level::Light, "level-light", "Light: fix mistakes"),
    (Level::Medium, "level-medium", "Medium: also reword"),
    (Level::High, "level-high", "High: rewrite heavily"),
];
const FORMALITIES: [(Formality, &str, &str); 3] = [
    (Formality::Formal, "formal", "Formal"),
    (Formality::Casual, "casual", "Casual: fewer commas and full stops"),
    (Formality::VeryCasual, "very-casual", "Very casual: no capitals either"),
];

#[derive(Clone, Debug, Serialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "detail",
    rename_all_fields = "camelCase"
)]
pub enum Mood {
    Idle,
    Listening { hands_free: bool },
    Writing,
    Problem(String),
}

struct Tray {
    icon: TrayIcon,
    status: MenuItem<Wry>,
    copy_last: MenuItem<Wry>,
    copy_said: MenuItem<Wry>,
    levels: Vec<CheckMenuItem<Wry>>,
    formalities: Vec<CheckMenuItem<Wry>>,
}

static TRAY: OnceLock<Tray> = OnceLock::new();

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let pill = WebviewWindowBuilder::new(app, PILL, WebviewUrl::App("pill.html".into()))
        .title("BooWrite pill")
        .inner_size(420.0, 64.0)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .focusable(false)
        .focused(false)
        .skip_taskbar(true)
        .visible(false)
        .build()?;
    overlay::float(&pill);
    overlay::follow_focus(&pill);

    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("main.html".into()))
        .title("BooWrite")
        .inner_size(860.0, 680.0)
        .min_inner_size(640.0, 480.0)
        .visible(false)
        .build()?;

    create_tray(app)?;
    show_settings(app, &state::settings(app));
    let ready = permissions::accessibility_allowed()
        && permissions::microphone() == permissions::Microphone::Allowed;
    if !ready {
        show_window(app, None);
    }
    Ok(())
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let item =
        |id: &str, text: &str, enabled| MenuItem::with_id(app, id, text, enabled, None::<&str>);
    let check =
        |id: &str, text: &str| CheckMenuItem::with_id(app, id, text, true, false, None::<&str>);

    let status = item("status", "Loading the speech model…", false)?;
    let levels =
        LEVELS.iter().map(|(_, id, text)| check(id, text)).collect::<tauri::Result<Vec<_>>>()?;
    let formalities = FORMALITIES
        .iter()
        .map(|(_, id, text)| check(id, text))
        .collect::<tauri::Result<Vec<_>>>()?;
    let level_menu = Submenu::new(app, "Cleanup", true)?;
    levels.iter().try_for_each(|item| level_menu.append(item))?;
    let formality_menu = Submenu::new(app, "Formality", true)?;
    formalities.iter().try_for_each(|item| formality_menu.append(item))?;
    let has_last = state::last(app).is_some();
    let copy_last = item("copy", "Copy last transcript", has_last)?;
    let copy_said = item("copy-said", "Copy last, exactly as spoken", has_last)?;
    let history = item("history", "History", true)?;
    let settings = item("settings", "Settings", true)?;
    let quit = item("quit", "Quit BooWrite", true)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &line()?,
            &level_menu,
            &formality_menu,
            &line()?,
            &copy_last,
            &copy_said,
            &line()?,
            &history,
            &settings,
            &quit,
        ],
    )?;
    let icon = TrayIconBuilder::with_id("main")
        .icon_templated(picture(&Mood::Idle)?)
        .tooltip("BooWrite")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "copy" => copy(app, |last| last.written),
            "copy-said" => copy(app, |last| last.said),
            "history" => show_window(app, Some("history")),
            "settings" => show_window(app, None),
            "quit" => app.exit(0),
            id => choose(app, id),
        })
        .build(app)?;
    let _ = TRAY.set(Tray { icon, status, copy_last, copy_said, levels, formalities });
    Ok(())
}

fn copy(app: &AppHandle, pick: fn(Transcript) -> String) {
    if let Some(last) = state::last(app)
        && let Err(error) = paste::copy(&pick(last))
    {
        eprintln!("copy: {error:#}");
    }
}

/// A cleanup level or formality was picked in the menu.
fn choose(app: &AppHandle, id: &str) {
    let mut settings = state::settings(app);
    if let Some((level, ..)) = LEVELS.iter().find(|(_, known, _)| *known == id) {
        settings.writing.level = *level;
    } else if let Some((formality, ..)) = FORMALITIES.iter().find(|(_, known, _)| *known == id) {
        settings.writing.formality = *formality;
    } else {
        return;
    }
    if let Err(error) = state::change_settings(app, settings) {
        eprintln!("settings: {error:#}");
    }
}

/// Make everything you can see match the settings.
pub fn show_settings(app: &AppHandle, settings: &Settings) {
    if let Some(tray) = TRAY.get() {
        for (item, (level, ..)) in tray.levels.iter().zip(LEVELS) {
            let _ = item.set_checked(level == settings.writing.level);
        }
        for (item, (formality, ..)) in tray.formalities.iter().zip(FORMALITIES) {
            let _ = item.set_checked(formality == settings.writing.formality);
        }
    }
    app.set_theme(match settings.theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    });
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(if settings.show_in_dock {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    });
    // The pill and the window listen for this.
    let _ = app.emit("settings", settings);
}

fn picture(mood: &Mood) -> tauri::Result<Image<'static>> {
    Image::from_bytes(match mood {
        Mood::Listening { .. } => include_bytes!("../icons/tray-listening.png"),
        Mood::Problem(_) => include_bytes!("../icons/tray-problem.png"),
        Mood::Idle | Mood::Writing => include_bytes!("../icons/tray-idle.png"),
    })
}

/// Bring up the window, at a certain page if given.
pub fn show_window(app: &AppHandle, page: Option<&str>) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    if let Some(page) = page {
        let _ = app.emit_to(WINDOW, "page", page);
    }
}

/// Keep the last dictation, so it is never lost: cleaned, and exactly as spoken.
pub fn remember(app: &AppHandle, written: &str, said: &str) {
    state::set_last(app, Transcript { written: written.to_owned(), said: said.to_owned() });
    if let Some(tray) = TRAY.get() {
        let _ = tray.copy_last.set_enabled(true);
        let _ = tray.copy_said.set_enabled(true);
    }
    let _ = app.emit_to(WINDOW, "history", ());
}

pub fn set_mood(app: &AppHandle, mood: &Mood) {
    let _ = app.emit_to(PILL, "mood", mood);
    let talk = state::settings(app).shortcuts.talk;
    let words = match mood {
        Mood::Idle => match talk {
            Some(talk) => format!("Ready. Hold {} and talk.", talk.label()),
            None => "Ready.".to_owned(),
        },
        Mood::Listening { hands_free: true } => "Listening. Press again to finish.".to_owned(),
        Mood::Listening { .. } => "Listening. Let go to finish.".to_owned(),
        Mood::Writing => "Writing…".to_owned(),
        Mood::Problem(why) => why.clone(),
    };
    if let Some(tray) = TRAY.get() {
        let _ = tray.status.set_text(words);
        if let Ok(picture) = picture(mood) {
            let _ = tray.icon.set_icon_templated(Some(picture));
        }
    }
}

pub fn play(app: &AppHandle, cue: sound::Cue) {
    if state::settings(app).sounds {
        sound::play(app, cue);
    }
}

pub fn set_level(app: &AppHandle, level: f32) {
    let _ = app.emit_to(PILL, "level", level);
}

pub fn move_pill(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(pill) = handle.get_webview_window(PILL) {
            overlay::follow_focus(&pill);
        }
    });
}
