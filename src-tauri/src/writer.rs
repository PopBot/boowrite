//! Cleans finished dictations and pastes them, one at a time and in order.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use tauri::AppHandle;
use voice::{
    cleanup::{Level, clean},
    download::{GENERAL, LIGHT},
    fit::Surroundings,
    polish::{Polisher, instructions},
    tags::{self, Files},
};

use crate::{
    controller::Event,
    mac::{context, paste},
    state::{self, Engine},
    ui,
};

pub enum Job {
    /// Type the last transcript again.
    PasteLast {
        target: i32,
    },
    /// Load the models the current level needs, before they are needed.
    Prepare,
    Write {
        target: i32,
        text: Result<String>,
    },
}

pub fn run(app: &AppHandle, models: PathBuf, jobs: Receiver<Job>, events: &Sender<Event>) {
    let mut ai = Ai { models, light: None, general: None };
    for job in jobs {
        let settings = state::settings(app);
        let taste = settings.writing;
        ai.prepare(app, taste.level);
        let (target, said) = match job {
            Job::Prepare => continue,
            Job::PasteLast { target } => {
                match state::last(app) {
                    Some(last) => insert(events, &last.written, target),
                    None => {
                        let why = "There is nothing to paste yet.".into();
                        let _ = events.send(Event::Trouble(why));
                    }
                }
                continue;
            }
            Job::Write { target, text: Ok(said) } => (target, said),
            Job::Write { text: Err(error), .. } => {
                let _ = events.send(Event::Written(Err(error)));
                continue;
            }
        };
        let secret = context::in_password_box(target);
        let around = if context::front_app() == target {
            context::around_cursor()
        } else {
            Surroundings::default()
        };
        let every = settings.tag_every_file && context::is_coding_app(target);
        let (marked, tags) = if !settings.projects.is_empty() && tags::may_tag(&said, every) {
            let files = Files::look(&settings.projects, &context::window_title(target));
            tags::mark(&said, &files, every)
        } else {
            (said.clone(), vec![])
        };
        let text = clean(&marked, &around, taste, &|level, text| {
            let new = ai.rewrite(level, text)?;
            ensure!(tags.is_empty() || tags::kept(text, &new), "a file tag was lost");
            Ok(new)
        });
        let text = tags::expand(&text, &tags);
        // Ask again, because you may have moved to a password box while the AI was busy.
        if !text.is_empty() && !secret && !context::in_password_box(target) {
            ui::remember(app, text.trim(), &said);
            let place = context::app_name(target);
            let saved =
                state::with_history(app, |history| history.add(now(), &place, &said, text.trim()));
            if let Err(error) = saved {
                eprintln!("history: {error:#}");
            }
        }
        let _ = events.send(Event::Written(Ok(())));
        if !text.is_empty() {
            insert(events, &text, target);
        }
    }
}

fn insert(events: &Sender<Event>, text: &str, target: i32) {
    if let Err(error) = paste::insert(text, target) {
        let _ = events.send(Event::PasteFailed(error.to_string()));
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

struct Ai {
    models: PathBuf,
    light: Option<Polisher>,
    general: Option<Polisher>,
}

impl Ai {
    fn prepare(&mut self, app: &AppHandle, level: Level) {
        if level == Level::None {
            return state::set_cleanup(app, Engine::Off);
        }
        if !LIGHT.here(&self.models) {
            return state::set_cleanup(app, Engine::Missing);
        }
        // Without its own model, a rewording level works like Light.
        let general = level.rewords() && GENERAL.here(&self.models);
        if self.light.is_none() || (general && self.general.is_none()) {
            state::set_cleanup(app, Engine::Loading);
        }
        let light = load(&self.models, LIGHT.name, &mut self.light);
        let general = if general {
            load(&self.models, GENERAL.name, &mut self.general)
        } else {
            // Only the rewording levels need this one. Free its memory.
            self.general = None;
            Ok(())
        };
        state::set_cleanup(
            app,
            match light.and(general) {
                Ok(()) => Engine::Ready,
                Err(error) => Engine::Failed(format!("{error:#}")),
            },
        );
    }

    fn rewrite(&self, level: Level, text: &str) -> Result<String> {
        let missing = "the cleanup model is not loaded";
        let model = if level.rewords() { &self.general } else { &self.light };
        model.as_ref().context(missing)?.rewrite(instructions(level), text)
    }
}

fn load(models: &std::path::Path, name: &str, slot: &mut Option<Polisher>) -> Result<()> {
    if slot.is_none() {
        let model = Polisher::load(&models.join(name))?;
        // The first run is slow while the graphics chip gets ready. Do it now, not mid-dictation.
        let _ = model.rewrite(None, "Hello.");
        *slot = Some(model);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voice::cleanup::Taste;

    /// Needs the models, and a window in front whose text box holds exactly "Thanks! Can you ".
    /// It stops before typing if anything else is in front.
    #[test]
    #[ignore = "types into the focused app"]
    fn finishes_the_sentence_at_the_cursor() {
        let models = std::env::var_os("BOOWRITE_MODELS").expect("the models folder").into();
        let mut ai = Ai { models, light: None, general: None };
        load(&ai.models, LIGHT.name, &mut ai.light).unwrap();
        let around = context::around_cursor();
        assert!(around.before == "Thanks! Can you ", "the test window is not in front");
        let said = "Um, send me the the report by Thursday, no, Friday.";
        let text = clean(said, &around, Taste::default(), &|level, text| ai.rewrite(level, text));
        assert_eq!(text, "send me the report by Friday?");
        paste::insert(&text, context::front_app()).unwrap();
    }
}
