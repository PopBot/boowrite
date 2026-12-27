//! Collects audio and turns it into text. Long dictations are transcribed in pieces, cut at
//! pauses, while you are still talking. That keeps the wait after you stop short.

use std::{ops::Range, sync::mpsc::Receiver};

use anyhow::{Result, bail};

use crate::speech::Speech;

pub enum Command {
    Begin {
        rate: u32,
    },
    /// Mono audio at the rate given in `Begin`.
    Audio(Vec<f32>),
    /// `target` says where the text belongs. It is handed back with the text.
    Finish {
        target: i32,
    },
    Cancel,
}

/// Start looking for a pause once this much audio is waiting.
const CUT_AFTER: f32 = 25.0;
/// Cut here even without a clear pause.
const CUT_BY: f32 = 40.0;
/// Never make a piece shorter than this.
const CUT_FROM: f32 = 12.0;
const PAUSE: f32 = 0.3;

/// Handle commands until the sending side is gone. `deliver` gets each finished dictation.
pub fn run(
    speech: &Speech,
    commands: Receiver<Command>,
    mut deliver: impl FnMut(i32, Result<String>),
) {
    let mut session: Option<Session> = None;
    for command in commands {
        match command {
            Command::Begin { rate } => session = Some(Session::new(rate)),
            Command::Audio(audio) => {
                if let Some(session) = &mut session {
                    session.add(speech, &audio);
                }
            }
            Command::Cancel => session = None,
            Command::Finish { target } => {
                if let Some(session) = session.take() {
                    deliver(target, session.finish(speech));
                }
            }
        }
    }
}

struct Session {
    rate: u32,
    waiting: Vec<f32>,
    /// Look for a pause again when this many samples are waiting.
    next_look: usize,
    text: Result<Vec<String>>,
    heard_anything: bool,
}

impl Session {
    fn new(rate: u32) -> Self {
        Self { rate, waiting: vec![], next_look: 0, text: Ok(vec![]), heard_anything: false }
    }

    fn add(&mut self, speech: &Speech, audio: &[f32]) {
        self.heard_anything |= audio.iter().any(|s| *s != 0.0);
        self.waiting.extend_from_slice(audio);
        if self.waiting.len() < self.next_look {
            return;
        }
        self.next_look = self.waiting.len() + self.rate as usize / 2;
        if let Some(cut) = cut_point(&self.waiting, self.rate) {
            let piece: Vec<f32> = self.waiting.drain(..cut).collect();
            self.next_look = 0;
            self.write(speech, &piece);
        }
    }

    fn write(&mut self, speech: &Speech, audio: &[f32]) {
        let Ok(text) = &mut self.text else { return };
        match speech.transcribe(self.rate, audio) {
            Ok(piece) if piece.is_empty() => {}
            Ok(piece) => text.push(piece),
            Err(error) => self.text = Err(error),
        }
    }

    fn finish(mut self, speech: &Speech) -> Result<String> {
        if !self.heard_anything {
            bail!("The microphone sent only silence. Check that it is allowed and not muted.");
        }
        let rest = std::mem::take(&mut self.waiting);
        // The model invents a word when given almost no audio.
        if rest.len() >= self.rate as usize / 4 {
            self.write(speech, &rest);
        }
        Ok(end_sentence(self.text?.join(" ")))
    }
}

/// The speech model sometimes forgets the last full stop.
fn end_sentence(mut text: String) -> String {
    if text.ends_with(char::is_alphanumeric) && text.split_whitespace().count() > 2 {
        text.push('.');
    }
    text
}

/// Where to split waiting audio: the middle of the quietest moment, if it is really a pause.
fn cut_point(audio: &[f32], rate: u32) -> Option<usize> {
    let at = |seconds: f32| (seconds * rate as f32) as usize;
    if audio.len() < at(CUT_AFTER) {
        return None;
    }
    let power = |range: Range<usize>| {
        let len = range.len().max(1) as f32;
        audio[range].iter().map(|s| s * s).sum::<f32>() / len
    };
    let (window, end) = (at(PAUSE), audio.len() - at(0.5));
    let (quietest, start) = (at(CUT_FROM)..end - window)
        .step_by(at(0.05).max(1))
        .map(|start| (power(start..start + window), start))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let is_pause = quietest < power(0..audio.len()) * 0.01;
    (is_pause || audio.len() >= at(CUT_BY)).then_some(start + window / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;

    fn tone(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|i| if i % 2 == 0 { 0.1 } else { -0.1 }).collect()
    }

    #[test]
    fn short_audio_is_never_cut() {
        assert_eq!(cut_point(&tone(24.0), RATE), None);
    }

    #[test]
    fn cuts_in_the_middle_of_a_pause() {
        let mut audio = tone(26.0);
        audio[18_000..18_400].fill(0.0);
        let cut = cut_point(&audio, RATE).unwrap();
        assert!((18_100..18_300).contains(&cut), "{cut}");
    }

    #[test]
    fn waits_for_a_pause_but_not_forever() {
        assert_eq!(cut_point(&tone(30.0), RATE), None);
        assert!(cut_point(&tone(40.0), RATE).is_some());
    }

    #[test]
    fn adds_a_missing_full_stop_only_to_sentences() {
        let end = |s: &str| end_sentence(s.into());
        assert_eq!(end("Don't touch the tests"), "Don't touch the tests.");
        assert_eq!(end("Is it passing?"), "Is it passing?");
        assert_eq!(end("Weather today"), "Weather today");
        assert_eq!(end(""), "");
    }
}
