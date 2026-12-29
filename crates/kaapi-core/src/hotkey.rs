//! What a press or release of the dictation shortcut means, identical on every platform. Platform code only
//! reports raw "pressed" / "released" (with a timestamp), "another key was struck while the shortcut was held"
//! and "Esc"; this decides whether to start, stop, or throw a recording away.
//!
//! The behaviour follows Hex (github.com/anomalyco/hex):
//!
//! * **Hold** the shortcut, speak, let go: the recording is transcribed.
//! * **Double-tap** it to keep recording hands-free; press it once more to finish.
//! * A single quick tap does nothing (so brushing a lone Option key is harmless).
//! * Striking another key while a modifier-only shortcut is held (Option+E types é) means you were typing,
//!   not dictating: the recording is discarded.
//! * **Esc** discards the recording.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Hold to talk; double-tap to keep recording until the next press. (Hex's default.)
    #[default]
    Both,
    /// Tap to start, tap again to stop. Release does nothing.
    Toggle,
    /// Hold to talk; release stops. No double-tap lock.
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Start recording.
    Start,
    /// Stop and transcribe.
    Stop,
    /// Stop and throw the audio away, quietly.
    Cancel,
}

/// Released sooner than this after pressing = a tap, not "hold to talk".
pub const HOLD_THRESHOLD_SECS: f64 = 0.30;
/// A second press within this long after a tap's release locks recording on.
pub const DOUBLE_TAP_SECS: f64 = 0.40;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// Recording while the shortcut is held (or in Toggle mode, until the next press).
    Held { since: f64 },
    /// Recording hands-free after a double-tap; the next press stops it.
    Locked,
    /// A quick tap was just released; a second press before `until` locks recording.
    Armed { until: f64 },
}

#[derive(Debug)]
pub struct Logic {
    pub mode: Mode,
    state: State,
}

impl Default for Logic {
    fn default() -> Self {
        Logic::new(Mode::default())
    }
}

impl Logic {
    pub fn new(mode: Mode) -> Self {
        Logic { mode, state: State::Idle }
    }

    pub fn is_recording(&self) -> bool {
        matches!(self.state, State::Held { .. } | State::Locked)
    }

    /// True while hands-free recording (after a double-tap, or any recording in Toggle mode).
    pub fn is_locked(&self) -> bool {
        matches!(self.state, State::Locked) || (self.mode == Mode::Toggle && self.is_recording())
    }

    pub fn on_press(&mut self, now: f64) -> Action {
        match (self.mode, self.state) {
            (Mode::Toggle, State::Held { .. } | State::Locked) => {
                self.state = State::Idle;
                Action::Stop
            }
            (_, State::Locked) => {
                self.state = State::Idle;
                Action::Stop
            }
            (Mode::Both, State::Armed { until }) if now <= until => {
                self.state = State::Locked;
                Action::Start
            }
            (_, State::Held { .. }) => Action::None, // auto-repeat: already recording
            _ => {
                self.state = State::Held { since: now };
                Action::Start
            }
        }
    }

    pub fn on_release(&mut self, now: f64) -> Action {
        let State::Held { since } = self.state else { return Action::None };
        match self.mode {
            Mode::Toggle => Action::None,
            Mode::Hold => {
                self.state = State::Idle;
                Action::Stop
            }
            Mode::Both => {
                if now - since >= HOLD_THRESHOLD_SECS {
                    self.state = State::Idle;
                    Action::Stop
                } else {
                    // a tap: drop this sliver of audio and wait for a possible second tap
                    self.state = State::Armed { until: now + DOUBLE_TAP_SECS };
                    Action::Cancel
                }
            }
        }
    }

    /// Another key was struck while a modifier-only shortcut (e.g. Option) was held: the user is typing a
    /// normal key combination such as Option+E, not dictating. Discards a held recording. Hands-free
    /// recordings (double-tap, Toggle) are not affected: you may type while they run.
    pub fn on_chord(&mut self) -> Action {
        match (self.mode, self.state) {
            (Mode::Toggle, _) => Action::None,
            (_, State::Held { .. }) => {
                self.state = State::Idle;
                Action::Cancel
            }
            (_, State::Armed { .. }) => {
                self.state = State::Idle;
                Action::None
            }
            _ => Action::None,
        }
    }

    /// Start hands-free recording from the tray or the window's button (no key involved).
    pub fn start_locked(&mut self) {
        self.state = State::Locked;
    }

    /// Esc, an error, or the window closing: stop without transcribing. True if something was recording.
    pub fn cancel(&mut self) -> bool {
        let was = self.is_recording();
        self.state = State::Idle;
        was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_to_talk() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert!(l.is_recording());
        assert_eq!(l.on_release(2.0), Action::Stop);
        assert!(!l.is_recording());
    }

    #[test]
    fn single_quick_tap_does_nothing_lasting() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(0.1), Action::Cancel);
        assert!(!l.is_recording());
        // too late for a double-tap: a fresh press is a normal hold
        assert_eq!(l.on_press(1.0), Action::Start);
        assert!(!l.is_locked());
        assert_eq!(l.on_release(2.0), Action::Stop);
    }

    #[test]
    fn double_tap_locks_then_tap_stops() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(0.1), Action::Cancel);
        assert_eq!(l.on_press(0.3), Action::Start);
        assert!(l.is_locked());
        assert_eq!(l.on_release(0.35), Action::None); // releasing the second tap keeps recording
        assert!(l.is_recording());
        assert_eq!(l.on_press(8.0), Action::Stop);
        assert_eq!(l.on_release(8.1), Action::None);
        assert!(!l.is_recording());
    }

    #[test]
    fn auto_repeat_presses_are_ignored() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_press(0.5), Action::None);
        assert_eq!(l.on_press(0.6), Action::None);
        assert_eq!(l.on_release(1.0), Action::Stop);
    }

    #[test]
    fn toggle_mode() {
        let mut l = Logic::new(Mode::Toggle);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(3.0), Action::None);
        assert!(l.is_locked());
        assert_eq!(l.on_press(4.0), Action::Stop);
        assert_eq!(l.on_release(4.1), Action::None);
    }

    #[test]
    fn hold_mode_stops_on_any_release_and_never_locks() {
        let mut l = Logic::new(Mode::Hold);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(0.05), Action::Stop);
        assert_eq!(l.on_press(0.2), Action::Start);
        assert!(!l.is_locked());
    }

    #[test]
    fn typing_with_a_held_modifier_discards() {
        let mut l = Logic::new(Mode::Both);
        l.on_press(0.0);
        assert_eq!(l.on_chord(), Action::Cancel); // Option + E
        assert!(!l.is_recording());
        assert_eq!(l.on_release(0.4), Action::None);
    }

    #[test]
    fn typing_during_hands_free_recording_is_fine() {
        let mut l = Logic::new(Mode::Both);
        l.on_press(0.0);
        l.on_release(0.1);
        l.on_press(0.2); // locked
        assert_eq!(l.on_chord(), Action::None);
        assert!(l.is_recording());
    }

    #[test]
    fn button_started_recording_stops_on_next_press() {
        let mut l = Logic::new(Mode::Both);
        l.start_locked();
        assert!(l.is_recording());
        assert_eq!(l.on_press(1.0), Action::Stop);
    }

    #[test]
    fn cancel_resets() {
        let mut l = Logic::new(Mode::Both);
        l.on_press(0.0);
        assert!(l.cancel());
        assert!(!l.cancel());
        assert_eq!(l.on_press(1.0), Action::Start);
    }
}
