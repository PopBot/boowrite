//! Full shortcuts such as Control+Option+V, which work in every app.

use std::{sync::Mutex, time::Instant};

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut as Registered, ShortcutState};
use voice::{
    shortcut::{Purpose, Shortcuts},
    trigger::Input,
};

use crate::{
    controller::Event,
    mac::{context, keys},
    state, ui,
    writer::Job,
};

static ACTIVE: Mutex<Vec<(u32, Purpose)>> = Mutex::new(vec![]);
/// Escape cancels while recording, and must not also reach the app you are in. Push to talk may
/// hold modifiers down at the same time.
const CANCEL: [&str; 4] = ["Escape", "Alt+Escape", "Control+Escape", "Control+Alt+Escape"];

/// Start using these shortcuts instead of the current ones.
pub fn apply(app: &AppHandle, shortcuts: &Shortcuts) {
    pause(app);
    for (purpose, shortcut) in shortcuts.all() {
        let Some(shortcut) = shortcut else { continue };
        if shortcut.key.is_none() {
            keys::set_talk(shortcut.modifiers.clone());
            continue;
        }
        let registered = shortcut.to_string().parse::<Registered>();
        let done = registered.map_err(|error| error.to_string()).and_then(|registered| {
            app.global_shortcut().register(registered).map_err(|error| error.to_string())?;
            ACTIVE.lock().unwrap().push((registered.id(), purpose));
            Ok(())
        });
        if let Err(error) = done {
            eprintln!("shortcut {shortcut}: {error}");
        }
    }
}

/// Stop reacting to all shortcuts, so you can press a new one to choose it.
pub fn pause(app: &AppHandle) {
    keys::set_talk(vec![]);
    ACTIVE.lock().unwrap().clear();
    if let Err(error) = app.global_shortcut().unregister_all() {
        eprintln!("shortcuts: {error}");
    }
}

pub fn guard_escape(app: &AppHandle, on: bool) {
    for key in CANCEL {
        let shortcuts = app.global_shortcut();
        // Failing here only means Escape also reaches the other app.
        let _ = if on { shortcuts.register(key) } else { shortcuts.unregister(key) };
    }
}

pub fn pressed(app: &AppHandle, shortcut: &Registered, state: ShortcutState) {
    let id = shortcut.id();
    let purpose = ACTIVE.lock().unwrap().iter().find(|(known, _)| *known == id).map(|(_, p)| *p);
    let key = |input| state::send_event(app, Event::Key(input, Instant::now()));
    match (purpose, state) {
        (Some(Purpose::Talk), ShortcutState::Pressed) => key(Input::KeyDown),
        (Some(Purpose::Talk), ShortcutState::Released) => key(Input::KeyUp),
        (_, ShortcutState::Released) => {}
        (Some(Purpose::HandsFree), _) => key(Input::Toggle),
        (Some(Purpose::PasteLast), _) => {
            state::send_job(app, Job::PasteLast { target: context::front_app() });
        }
        (Some(Purpose::OpenSettings), _) => ui::show_window(app, None),
        (None, _) => key(Input::Escape),
    }
}
