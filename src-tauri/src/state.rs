//! What the whole app shares: your settings, the engines' state and the history.

use std::sync::{Mutex, MutexGuard, mpsc::Sender};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use voice::history::History;

use crate::{
    controller::Event,
    hotkeys,
    settings::{self, Settings},
    ui,
    writer::Job,
};

/// An AI engine: speech to text, or the cleanup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase", tag = "state", content = "why")]
pub enum Engine {
    #[default]
    Loading,
    Ready,
    Off,
    /// Its model is not downloaded yet.
    Missing,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Transcript {
    pub written: String,
    pub said: String,
}

pub struct Shared(Mutex<Inner>);

struct Inner {
    settings: Settings,
    speech: Engine,
    cleanup: Engine,
    last: Option<Transcript>,
    history: Option<History>,
    events: Sender<Event>,
    jobs: Sender<Job>,
}

impl Shared {
    pub fn new(
        settings: Settings,
        history: Option<History>,
        events: Sender<Event>,
        jobs: Sender<Job>,
    ) -> Self {
        let newest = history.as_ref().and_then(|history| history.find("", None, 1).ok()?.pop());
        let last = newest.map(|entry| Transcript { written: entry.written, said: entry.said });
        let (speech, cleanup) = Default::default();
        Self(Mutex::new(Inner { settings, speech, cleanup, last, history, events, jobs }))
    }
}

/// Never hold this while changing a menu or window. Those wait for the main thread, which may be
/// waiting for this same lock.
fn inner(app: &AppHandle) -> MutexGuard<'_, Inner> {
    app.state::<Shared>().inner().0.lock().unwrap()
}

pub fn settings(app: &AppHandle) -> Settings {
    inner(app).settings.clone()
}

/// Save new settings and put each change into effect right away.
pub fn change_settings(app: &AppHandle, new: Settings) -> anyhow::Result<()> {
    let old = std::mem::replace(&mut inner(app).settings, new.clone());
    if new.shortcuts != old.shortcuts {
        hotkeys::apply(app, &new.shortcuts);
    }
    if new.writing.level != old.writing.level {
        send_job(app, Job::Prepare);
    }
    if new.microphone != old.microphone {
        send_event(app, Event::Microphone(new.microphone.clone()));
    }
    ui::show_settings(app, &new);
    settings::save(app, &new)
}

pub fn send_event(app: &AppHandle, event: Event) {
    let _ = inner(app).events.send(event);
}

pub fn send_job(app: &AppHandle, job: Job) {
    let _ = inner(app).jobs.send(job);
}

pub fn speech(app: &AppHandle) -> Engine {
    inner(app).speech.clone()
}

pub fn cleanup(app: &AppHandle) -> Engine {
    inner(app).cleanup.clone()
}

pub fn set_speech(app: &AppHandle, engine: Engine) {
    inner(app).speech = engine;
}

/// Dictation works without the cleanup, just less tidily, so a failure here is not shown loudly.
pub fn set_cleanup(app: &AppHandle, engine: Engine) {
    if let Engine::Failed(why) = &engine {
        eprintln!("cleanup: {why}");
    }
    inner(app).cleanup = engine;
}

pub fn last(app: &AppHandle) -> Option<Transcript> {
    inner(app).last.clone()
}

pub fn set_last(app: &AppHandle, transcript: Transcript) {
    inner(app).last = Some(transcript);
}

/// Use the history, if its file could be opened.
pub fn with_history<T>(
    app: &AppHandle,
    action: impl FnOnce(&History) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    match &inner(app).history {
        Some(history) => action(history),
        None => Err(anyhow::anyhow!("The history file could not be opened.")),
    }
}

/// After deleting history, nothing deleted may come back through "Copy last transcript".
pub fn forget_last(app: &AppHandle) {
    inner(app).last = None;
}
