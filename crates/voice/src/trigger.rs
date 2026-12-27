//! Decides what the push-to-talk key means.
//!
//! - Hold it: record, and finish on release.
//! - Double-tap it: hands-free. Tap once more to finish.
//! - Use it with another key or a click: that is a normal shortcut, so do nothing.
//!
//! Times are milliseconds from any fixed starting point. Nothing here touches the system, so
//! every rule can be tested.

/// How long the key must be held alone before recording starts. Keeps the microphone from
/// switching on every time you press Option+Arrow.
pub const HOLD_DELAY: u64 = 120;
/// A press shorter than this is a tap, not push to talk.
pub const TAP_MAX: u64 = 300;
/// The second tap of a double-tap must start within this time.
pub const DOUBLE_TAP_GAP: u64 = 400;
/// A click this early in a hold means Option+Click, not dictation.
pub const CLICK_GRACE: u64 = 500;
/// One dictation can last this long. Then it finishes by itself.
pub const MAX_RECORDING: u64 = 20 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The push-to-talk key went down, with no other modifier held.
    KeyDown,
    KeyUp,
    /// Any other key or modifier was pressed.
    OtherKey,
    Click,
    Escape,
    /// The hands-free shortcut was pressed.
    Toggle,
    /// Time passed. Send this when `deadline` is reached.
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Finish,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    /// Key is down. `recording` turns true after `HOLD_DELAY`.
    Held {
        since: u64,
        recording: bool,
    },
    /// One tap happened. Waiting to see if a second follows.
    Tapped {
        until: u64,
    },
    /// Recording with no key held. `press` is true while a clean finishing tap is in progress.
    HandsFree {
        since: u64,
        press: bool,
    },
    /// The key is down but belongs to something else. Wait for release.
    Ignore,
}

#[derive(Debug)]
pub struct Trigger {
    state: State,
}

impl Default for Trigger {
    fn default() -> Self {
        Self { state: State::Idle }
    }
}

impl Trigger {
    pub fn recording(&self) -> bool {
        matches!(self.state, State::Held { recording: true, .. } | State::HandsFree { .. })
    }

    pub fn hands_free(&self) -> bool {
        matches!(self.state, State::HandsFree { .. })
    }

    /// When to send the next `Tick`, if nothing else happens first.
    pub fn deadline(&self) -> Option<u64> {
        match self.state {
            State::Held { since, recording: false } => Some(since + HOLD_DELAY),
            State::Held { since, .. } | State::HandsFree { since, .. } => {
                Some(since + MAX_RECORDING)
            }
            State::Tapped { until } => Some(until),
            State::Idle | State::Ignore => None,
        }
    }

    /// Recording stopped for an outside reason, such as a microphone error.
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    pub fn on(&mut self, input: Input, now: u64) -> Option<Action> {
        use Input::*;
        use State::*;
        let (next, action) = match (self.state, input) {
            (Idle, KeyDown) => (Held { since: now, recording: false }, None),
            (Tapped { until }, KeyDown) if now <= until => {
                (HandsFree { since: now, press: false }, Some(Action::Start))
            }
            (Tapped { .. }, KeyDown) => (Held { since: now, recording: false }, None),
            (Tapped { until }, Tick) if now >= until => (Idle, None),
            (Tapped { .. }, OtherKey | Click | Escape) => (Idle, None),

            (Held { since, recording: false }, Tick) if now >= since + HOLD_DELAY => {
                (Held { since, recording: true }, Some(Action::Start))
            }
            (Held { since, recording: true }, Tick) if now >= since + MAX_RECORDING => {
                (Ignore, Some(Action::Finish))
            }
            (Held { since, recording }, KeyUp) if now < since + TAP_MAX => {
                (Tapped { until: now + DOUBLE_TAP_GAP }, recording.then_some(Action::Cancel))
            }
            // The release can arrive before the tick that would have started recording.
            (Held { recording: false, .. }, KeyUp) => (Idle, None),
            (Held { .. }, KeyUp) => (Idle, Some(Action::Finish)),
            (Held { since, .. }, Click) if now >= since + CLICK_GRACE => (self.state, None),
            (Held { recording, .. }, OtherKey | Click | Escape) => {
                (Ignore, recording.then_some(Action::Cancel))
            }

            (HandsFree { .. }, Escape) => (Idle, Some(Action::Cancel)),
            (HandsFree { since, .. }, Tick) if now >= since + MAX_RECORDING => {
                (Idle, Some(Action::Finish))
            }
            (HandsFree { since, .. }, KeyDown) => (HandsFree { since, press: true }, None),
            (HandsFree { press: true, .. }, KeyUp) => (Idle, Some(Action::Finish)),
            // Option+Arrow while hands-free is just editing. Keep listening.
            (HandsFree { since, .. }, OtherKey | Click) => {
                (HandsFree { since, press: false }, None)
            }

            (HandsFree { .. }, Toggle) => (Idle, Some(Action::Finish)),
            // The shortcut may share keys with push to talk, which then already started recording.
            (Held { recording: true, .. }, Toggle) => {
                (HandsFree { since: now, press: false }, None)
            }
            (_, Toggle) => (HandsFree { since: now, press: false }, Some(Action::Start)),

            (Ignore, KeyUp) => (Idle, None),
            (state, _) => (state, None),
        };
        self.state = next;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, Input::*, *};

    /// Feed inputs at set times, sending ticks when they fall due like the app does.
    fn run(steps: &[(u64, Input)]) -> Vec<(u64, Action)> {
        let mut trigger = Trigger::default();
        let mut out = vec![];
        for &(time, input) in steps {
            while let Some(due) = trigger.deadline().filter(|due| *due < time) {
                out.extend(trigger.on(Tick, due).map(|a| (due, a)));
            }
            out.extend(trigger.on(input, time).map(|a| (time, a)));
        }
        out
    }

    #[test]
    fn hold_records_until_release() {
        assert_eq!(run(&[(0, KeyDown), (2000, KeyUp)]), [(120, Start), (2000, Finish)]);
    }

    #[test]
    fn option_arrow_never_opens_the_microphone() {
        assert_eq!(run(&[(0, KeyDown), (80, OtherKey), (90, OtherKey), (900, KeyUp)]), []);
    }

    #[test]
    fn slow_shortcut_cancels_the_recording() {
        assert_eq!(
            run(&[(0, KeyDown), (400, OtherKey), (900, KeyUp)]),
            [(120, Start), (400, Cancel)]
        );
    }

    #[test]
    fn option_click_is_ignored_but_a_late_click_is_fine() {
        assert_eq!(run(&[(0, KeyDown), (100, Click), (900, KeyUp)]), []);
        assert_eq!(
            run(&[(0, KeyDown), (900, Click), (2000, KeyUp)]),
            [(120, Start), (2000, Finish)]
        );
    }

    #[test]
    fn one_tap_does_nothing() {
        assert_eq!(run(&[(0, KeyDown), (80, KeyUp), (5000, OtherKey)]), []);
        assert_eq!(
            run(&[(0, KeyDown), (200, KeyUp), (5000, OtherKey)]),
            [(120, Start), (200, Cancel)]
        );
    }

    #[test]
    fn double_tap_is_hands_free_until_the_next_tap() {
        let steps = [
            (0, KeyDown),
            (80, KeyUp),
            (200, KeyDown),
            (280, KeyUp),
            (9000, KeyDown),
            (9080, KeyUp),
        ];
        assert_eq!(run(&steps), [(200, Start), (9080, Finish)]);
    }

    #[test]
    fn two_slow_taps_are_not_a_double_tap() {
        assert_eq!(
            run(&[(0, KeyDown), (80, KeyUp), (700, KeyDown), (780, KeyUp), (5000, Escape)]),
            []
        );
    }

    #[test]
    fn typing_shortcuts_while_hands_free_keeps_listening() {
        let steps = [
            (0, KeyDown),
            (80, KeyUp),
            (200, KeyDown),
            (280, KeyUp),
            (1000, KeyDown),
            (1100, OtherKey),
            (1200, KeyUp),
            (3000, KeyDown),
            (3080, KeyUp),
        ];
        assert_eq!(run(&steps), [(200, Start), (3080, Finish)]);
    }

    #[test]
    fn the_hands_free_shortcut_starts_and_stops() {
        assert_eq!(run(&[(0, Toggle), (5000, Toggle)]), [(0, Start), (5000, Finish)]);
        // Option+Space while Option alone is push to talk.
        let shared = [(0, KeyDown), (300, Toggle), (500, KeyUp), (5000, Toggle)];
        assert_eq!(run(&shared), [(120, Start), (5000, Finish)]);
    }

    #[test]
    fn escape_cancels_both_modes() {
        assert_eq!(
            run(&[(0, KeyDown), (1000, Escape), (1500, KeyUp)]),
            [(120, Start), (1000, Cancel)]
        );
        let hands_free = [(0, KeyDown), (80, KeyUp), (200, KeyDown), (280, KeyUp), (1000, Escape)];
        assert_eq!(run(&hands_free), [(200, Start), (1000, Cancel)]);
    }

    #[test]
    fn very_long_recordings_finish_by_themselves() {
        let end = 120 + MAX_RECORDING + 5000;
        assert_eq!(run(&[(0, KeyDown), (end, KeyUp)]), [(120, Start), (MAX_RECORDING, Finish)]);
    }
}
