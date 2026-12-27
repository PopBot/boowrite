//! The AI models: which ones are here, and downloading the rest.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};

use anyhow::{Context, Result};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use voice::download::{Download, GENERAL, LIGHT, Model, Problem, SPEECH, Step};

use crate::{mac::disk, state, writer::Job};

/// Leave some room for everything else on the disk.
const SPARE: u64 = 1_000_000_000;

#[derive(Serialize)]
pub struct Here {
    speech: bool,
    light: bool,
    general: bool,
}

/// How a download is going.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "lowercase", tag = "state")]
pub enum News {
    Idle,
    Fetching { done: u64, total: u64 },
    Checking { done: u64, total: u64 },
    Failed { why: String },
}

struct Now {
    news: News,
    /// Only one download runs at a time.
    running: Option<Arc<Download>>,
}

static NOW: Mutex<Now> = Mutex::new(Now { news: News::Idle, running: None });

pub fn folder(app: &AppHandle) -> Result<PathBuf> {
    Ok(match std::env::var_os("BOOWRITE_MODELS") {
        Some(folder) => folder.into(),
        None => app.path().app_data_dir().context("no folder for app data")?.join("models"),
    })
}

pub fn here(app: &AppHandle) -> Here {
    let folder = folder(app).unwrap_or_default();
    let here = |model: Model| model.here(&folder);
    Here { speech: here(SPEECH), light: here(LIGHT), general: here(GENERAL) }
}

pub fn news() -> News {
    NOW.lock().unwrap().news.clone()
}

pub fn stop() {
    let running = NOW.lock().unwrap().running.clone();
    if let Some(download) = running {
        download.stop();
    }
}

/// Start getting the missing models. Each one is put to use as soon as it is here.
pub fn download(app: &AppHandle, everything: bool) -> Result<(), String> {
    let folder = folder(app).map_err(|error| error.to_string())?;
    fs::create_dir_all(&folder).map_err(|error| format!("The models have no place: {error}"))?;
    let mut wanted = vec![SPEECH, LIGHT];
    if everything {
        wanted.push(GENERAL);
    }
    wanted.retain(|model| !model.here(&folder));

    let mut now = NOW.lock().unwrap();
    if now.running.is_some() {
        return Ok(());
    }
    let need = SPARE + wanted.iter().map(|model| model.room_needed(&folder)).sum::<u64>();
    if let Some(short) = disk::free(&folder).and_then(|free| need.checked_sub(free))
        && short > 0
    {
        return Err(format!("Not enough space. Free up {:.1} GB, then try again.", gb_up(short)));
    }
    let download = Arc::new(Download::default());
    let total = wanted.iter().map(Model::bytes).sum();
    *now = Now { news: News::Fetching { done: 0, total }, running: Some(download.clone()) };
    drop(now);

    let app = app.clone();
    thread::spawn(move || {
        let mut before = 0;
        let result = wanted.iter().try_for_each(|model| {
            download.fetch(&folder, model, |step| {
                NOW.lock().unwrap().news = match step {
                    Step::Fetching(bytes) => News::Fetching { done: before + bytes, total },
                    Step::Checking => News::Checking { done: before + model.bytes(), total },
                }
            })?;
            before += model.bytes();
            // The speech engine looks for its own model.
            state::send_job(&app, Job::Prepare);
            Ok(())
        });
        let news = match result {
            Ok(()) | Err(Problem::Stopped) => News::Idle,
            Err(problem) => {
                eprintln!("download: {problem:?}");
                News::Failed { why: problem.to_string() }
            }
        };
        *NOW.lock().unwrap() = Now { news, running: None };
    });
    Ok(())
}

/// Gigabytes, rounded up to one decimal, so freeing that much is always enough.
fn gb_up(bytes: u64) -> f64 {
    bytes.div_ceil(100_000_000) as f64 / 10.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn asks_for_enough_room() {
        assert_eq!(super::gb_up(1), 0.1);
        assert_eq!(super::gb_up(2_700_000_000), 2.7);
        assert_eq!(super::gb_up(2_700_000_001), 2.8);
    }
}
