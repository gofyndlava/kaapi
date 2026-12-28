//! Tap / hold / toggle decision logic, identical on every platform. Platform code only reports raw
//! "shortcut pressed" / "shortcut released" events (with a timestamp); this decides what they mean.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Tap to start, tap again to stop — or hold to talk and release to stop. (Like Hex / Wispr Flow.)
    #[default]
    Both,
    /// Tap to start, tap again to stop. Release does nothing.
    Toggle,
    /// Hold to talk; release stops.
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Start,
    Stop,
}

/// Held longer than this = "hold to talk" (release stops); shorter = a tap (recording continues).
pub const HOLD_THRESHOLD_SECS: f64 = 0.45;

#[derive(Debug, Default)]
pub struct Logic {
    pub mode: Mode,
    recording: bool,
    pressed_at: f64,
}

impl Logic {
    pub fn new(mode: Mode) -> Self {
        Logic { mode, recording: false, pressed_at: 0.0 }
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn on_press(&mut self, now: f64) -> Action {
        self.pressed_at = now;
        if self.recording {
            // a second press ends a tap-started recording (never reached in hold mode: release already stopped it)
            self.recording = false;
            Action::Stop
        } else {
            self.recording = true;
            Action::Start
        }
    }

    pub fn on_release(&mut self, now: f64) -> Action {
        if !self.recording {
            return Action::None;
        }
        let held = now - self.pressed_at;
        let stop = match self.mode {
            Mode::Hold => true,
            Mode::Both => held >= HOLD_THRESHOLD_SECS,
            Mode::Toggle => false,
        };
        if stop {
            self.recording = false;
            Action::Stop
        } else {
            Action::None
        }
    }

    /// Another key was struck while a modifier-only shortcut (e.g. Right ⌘) was down: the user was typing a
    /// normal shortcut such as ⌘C, not dictating. Discards a just-started recording. Returns true if it did.
    pub fn on_chord(&mut self, now: f64) -> bool {
        if self.recording && now - self.pressed_at < 1.0 {
            self.recording = false;
            true
        } else {
            false
        }
    }

    /// Esc, an error, or the window closing: stop without transcribing.
    pub fn cancel(&mut self) -> bool {
        std::mem::replace(&mut self.recording, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_tap_in_both_mode() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(0.1), Action::None); // quick tap: keep recording
        assert!(l.is_recording());
        assert_eq!(l.on_press(5.0), Action::Stop); // second tap stops
        assert_eq!(l.on_release(5.1), Action::None);
        assert!(!l.is_recording());
    }

    #[test]
    fn hold_to_talk_in_both_mode() {
        let mut l = Logic::new(Mode::Both);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(2.0), Action::Stop);
    }

    #[test]
    fn toggle_ignores_release_even_when_held() {
        let mut l = Logic::new(Mode::Toggle);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(3.0), Action::None);
        assert_eq!(l.on_press(4.0), Action::Stop);
    }

    #[test]
    fn hold_mode_stops_on_any_release() {
        let mut l = Logic::new(Mode::Hold);
        assert_eq!(l.on_press(0.0), Action::Start);
        assert_eq!(l.on_release(0.05), Action::Stop);
    }

    #[test]
    fn chord_discards_quick_recording_only() {
        let mut l = Logic::new(Mode::Both);
        l.on_press(0.0);
        assert!(l.on_chord(0.3)); // Right-⌘ + C
        assert!(!l.is_recording());
        assert_eq!(l.on_release(0.4), Action::None);

        // a recording that has been going for a while is not discarded by typing
        l.on_press(10.0);
        l.on_release(10.1);
        assert!(!l.on_chord(15.0));
        assert!(l.is_recording());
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
