//! Connects the key, the microphone, the speech engine and pasting.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use anyhow::Result;
use tauri::AppHandle;
use voice::{
    download::SPEECH,
    recorder::Recorder,
    scribe::{self, Command},
    speech::Speech,
    trigger::{Action, Input, Trigger},
};

use crate::{
    hotkeys::guard_escape,
    mac::{
        context, keys, permissions,
        sound::{self, Cue},
    },
    models,
    state::{self, Engine},
    ui::{self, Mood},
    writer::{self, Job},
};

/// Keep listening briefly after release, so the last word is not clipped.
const TAIL: Duration = Duration::from_millis(150);
/// How often the waveform moves.
const FRAME: Duration = Duration::from_millis(33);
/// How long an error stays on the pill.
const ERROR_TIME: Duration = Duration::from_secs(4);
/// How often to look for a speech model that is still being downloaded.
const LOOK: Duration = Duration::from_millis(500);
/// Let the start sound finish before muting everything.
const MUTE_AFTER: Duration = Duration::from_millis(260);

pub enum Event {
    Key(Input, Instant),
    /// A dictation is done and on its way to the app you are in.
    Written(Result<()>),
    PasteFailed(String),
    /// Something to tell the person.
    Trouble(String),
    /// A different microphone was chosen.
    Microphone(Option<String>),
}

type Pipe<T> = (Sender<T>, Receiver<T>);

pub fn start(app: AppHandle, (events, inbox): Pipe<Event>, (jobs, queue): Pipe<Job>) -> Result<()> {
    let (commands, work) = mpsc::channel();

    let keys = events.clone();
    keys::watch(move |input| drop(keys.send(Event::Key(input, Instant::now()))));

    let models = models::folder(&app)?;
    let folder = models.clone();
    let _ = jobs.send(Job::Prepare);
    let engine_app = app.clone();
    thread::spawn(move || {
        if !SPEECH.here(&folder) {
            state::set_speech(&engine_app, Engine::Missing);
            let why = "Download the speech model to start.";
            ui::set_mood(&engine_app, &Mood::Problem(why.into()));
            ui::show_window(&engine_app, None);
            while !SPEECH.here(&folder) {
                thread::sleep(LOOK);
            }
            state::set_speech(&engine_app, Engine::Loading);
        }
        match Speech::load(&folder.join(SPEECH.name)) {
            Ok(speech) => {
                state::set_speech(&engine_app, Engine::Ready);
                ui::set_mood(&engine_app, &Mood::Idle);
                scribe::run(&speech, work, move |target, text| {
                    drop(jobs.send(Job::Write { target, text }))
                });
            }
            Err(error) => {
                eprintln!("speech model: {error:#}");
                state::set_speech(&engine_app, Engine::Failed(format!("{error:#}")));
                let why = "The speech model could not be loaded.";
                ui::set_mood(&engine_app, &Mood::Problem(why.into()));
                ui::show_window(&engine_app, None);
            }
        }
    });

    let writer_app = app.clone();
    thread::spawn(move || writer::run(&writer_app, models, queue, &events));

    thread::spawn(move || {
        let recorder =
            Recorder::new(std::env::var("BOOWRITE_MIC").ok().or(state::settings(&app).microphone));
        let mut controller = Controller {
            app,
            commands,
            recorder,
            trigger: Trigger::default(),
            start: Instant::now(),
            writing: 0,
            error_until: None,
            mute_at: None,
        };
        controller.warm_up();
        controller.run(&inbox);
    });
    Ok(())
}

struct Controller {
    app: AppHandle,
    commands: Sender<Command>,
    recorder: Recorder,
    trigger: Trigger,
    start: Instant,
    /// Dictations still being turned into text.
    writing: usize,
    error_until: Option<Instant>,
    mute_at: Option<Instant>,
}

impl Controller {
    /// Open the microphone early, if allowed, so the first dictation starts fast.
    fn warm_up(&mut self) {
        if permissions::microphone() == permissions::Microphone::Allowed
            && let Err(error) = self.recorder.prepare()
        {
            eprintln!("microphone: {error:#}");
        }
    }

    fn run(&mut self, inbox: &mpsc::Receiver<Event>) {
        let meter = self.recorder.meter();
        let mut focus_checked = Instant::now();
        loop {
            match inbox.recv_timeout(self.wait()) {
                Ok(Event::Key(input, at)) => self.input(input, at),
                Ok(Event::Written(text)) => self.written(text),
                // The words are safe: the menu can still copy them.
                Ok(Event::PasteFailed(why)) => {
                    self.fail(&format!("{why} Use the menu to copy your words."))
                }
                Ok(Event::Trouble(why)) => self.fail(&why),
                Ok(Event::Microphone(name)) => {
                    self.recorder.prefer(name);
                    if !self.trigger.recording() {
                        self.warm_up();
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            if self.trigger.deadline().is_some_and(|due| due <= self.millis(now)) {
                self.input(Input::Tick, now);
            }
            if self.mute_at.is_some_and(|at| at <= now) {
                self.mute_at = None;
                sound::mute_others();
            }
            if self.trigger.recording() {
                if self.recorder.failed() {
                    // Keep what was said before the microphone went away.
                    self.trigger.reset();
                    self.finish();
                    self.fail("The microphone disconnected.");
                } else {
                    ui::set_level(&self.app, meter.level());
                }
            } else if focus_checked.elapsed() > Duration::from_secs(1) {
                focus_checked = now;
                ui::move_pill(&self.app);
            }
            if self.error_until.is_some_and(|until| until <= now) {
                self.error_until = None;
                self.refresh();
            }
        }
    }

    fn wait(&self) -> Duration {
        let longest = if self.trigger.recording() { FRAME } else { Duration::from_secs(1) };
        let now = self.millis(Instant::now());
        let due = self.trigger.deadline().map(|due| Duration::from_millis(due.saturating_sub(now)));
        due.map_or(longest, |due| due.min(longest))
    }

    fn millis(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.start).as_millis() as u64
    }

    fn input(&mut self, input: Input, at: Instant) {
        match self.trigger.on(input, self.millis(at)) {
            Some(Action::Start) => {
                if let Err(reason) = self.begin() {
                    self.trigger.reset();
                    self.fail(&reason);
                }
            }
            Some(Action::Finish) => self.finish(),
            Some(Action::Cancel) => {
                self.recorder.stop();
                let _ = self.commands.send(Command::Cancel);
                self.quiet_end();
                self.refresh();
            }
            None => {}
        }
    }

    fn begin(&mut self) -> Result<(), String> {
        match state::speech(&self.app) {
            Engine::Ready => {}
            Engine::Loading => {
                return Err("Still loading the speech model. Try again in a moment.".into());
            }
            Engine::Missing => {
                ui::show_window(&self.app, None);
                return Err("Download the speech model first.".into());
            }
            Engine::Off | Engine::Failed(_) => {
                return Err("The speech model could not be loaded. See Home for help.".into());
            }
        }
        if permissions::microphone() != permissions::Microphone::Allowed {
            ui::show_window(&self.app, None);
            return Err("BooWrite needs permission to use the microphone.".into());
        }
        self.recorder.start(self.commands.clone()).map_err(|error| {
            eprintln!("microphone: {error:#}");
            format!("Microphone problem: {error}.")
        })?;
        ui::play(&self.app, Cue::Start);
        self.mute_at = state::settings(&self.app).mute_others.then(|| Instant::now() + MUTE_AFTER);
        self.error_until = None;
        guard_escape(&self.app, true);
        ui::move_pill(&self.app);
        self.refresh();
        Ok(())
    }

    fn finish(&mut self) {
        // The text belongs to the app you are in now, even if you switch while it is written.
        let target = context::front_app();
        self.writing += 1;
        self.refresh();
        thread::sleep(TAIL);
        self.recorder.stop();
        self.quiet_end();
        ui::play(&self.app, Cue::Stop);
        if self.commands.send(Command::Finish { target }).is_err() {
            self.writing -= 1;
            self.fail("The speech engine stopped. Please restart BooWrite.");
        }
    }

    fn written(&mut self, result: Result<()>) {
        self.writing = self.writing.saturating_sub(1);
        match result {
            Ok(()) => self.refresh(),
            Err(error) => self.fail(&error.to_string()),
        }
    }

    fn refresh(&mut self) {
        if self.error_until.is_some() {
            return;
        }
        let mood = if self.trigger.recording() {
            Mood::Listening { hands_free: self.trigger.hands_free() }
        } else if self.writing > 0 {
            Mood::Writing
        } else {
            Mood::Idle
        };
        ui::set_mood(&self.app, &mood);
    }

    fn fail(&mut self, message: &str) {
        ui::play(&self.app, Cue::Problem);
        self.error_until = Some(Instant::now() + ERROR_TIME);
        ui::set_mood(&self.app, &Mood::Problem(message.to_owned()));
    }

    /// Undo what recording changed outside this app.
    fn quiet_end(&mut self) {
        self.mute_at = None;
        sound::unmute_others();
        guard_escape(&self.app, false);
    }
}
