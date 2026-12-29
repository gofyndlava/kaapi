//! The dictation shortcut on top of `handy-keys` (MIT, the keyboard layer of Handy): which key events mean
//! "pressed", "released", "another key while held" and "Esc", plus the "press your new shortcut" recorder.
//!
//! Shortcuts are strings handy-keys parses: `option` (hold Option alone, Hex's default on macOS),
//! `option_right`, `fn`, `ctrl+space`, `cmd+shift+d` … Modifier-only shortcuts are what make "hold Option to
//! talk" possible; ordinary global-shortcut APIs can't do them.

use handy_keys::{Hotkey, Key, KeyEvent, Modifiers};

/// The default shortcut on this platform, as in Hex: hold Option on a Mac, Ctrl+Space elsewhere.
pub fn default_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "option"
    } else {
        "ctrl+space"
    }
}

/// Pastes the last dictation again, as in Hex: ⌥⇧V on a Mac, Ctrl+Alt+V elsewhere.
pub fn default_paste_last() -> &'static str {
    if cfg!(target_os = "macos") {
        "option+shift+v"
    } else {
        "ctrl+alt+v"
    }
}

/// Kaapi 0.1's default. Settings still holding it are moved to [`default_shortcut`] once.
pub const OLD_DEFAULT: &str = "Ctrl+Shift+Space";

pub fn parse(s: &str) -> Result<Hotkey, String> {
    let h = s.parse::<Hotkey>().map_err(|e| format!("\"{s}\" is not a shortcut Kaapi understands ({e})"))?;
    if h.key.is_some_and(is_mouse) {
        // a blocked mouse button would stop that button working everywhere
        return Err(format!("\"{s}\" uses a mouse button; pick keys instead"));
    }
    Ok(h)
}

/// handy-keys also reports mouse buttons. Kaapi never uses them as shortcuts.
pub fn is_mouse(k: Key) -> bool {
    matches!(k, Key::MouseLeft | Key::MouseRight | Key::MouseMiddle | Key::MouseX1 | Key::MouseX2)
}

/// The canonical string to store for a hotkey (`option`, `ctrl+space`, `cmd_right` …).
pub fn to_setting(h: &Hotkey) -> String {
    h.to_handy_string()
}

/// True for shortcuts made only of modifiers (`option`, `fn`, `ctrl+shift`).
pub fn is_modifier_only(h: &Hotkey) -> bool {
    h.key.is_none()
}

/// The same shortcut in the format of Tauri's global-shortcut plugin (`Ctrl+Space`), used when the low-level
/// listener is unavailable. `None` for modifier-only shortcuts, which that API cannot express.
pub fn to_accelerator(h: &Hotkey) -> Option<String> {
    let key = h.key?;
    let m = h.modifiers;
    let mut parts: Vec<String> = Vec::new();
    if m.intersects(Modifiers::CTRL) {
        parts.push("Ctrl".into());
    }
    if m.intersects(Modifiers::OPT) {
        parts.push("Alt".into());
    }
    if m.intersects(Modifiers::SHIFT) {
        parts.push("Shift".into());
    }
    if m.intersects(Modifiers::CMD) {
        parts.push("Super".into());
    }
    let k = key.to_string();
    parts.push(match k.as_str() {
        "Escape" => "Esc".into(),
        _ => k,
    });
    Some(parts.join("+"))
}

/// What a raw key event means for the dictation shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Pressed,
    Released,
    /// Another key went down while a modifier-only shortcut was held (Option+E: typing, not dictating).
    Chord,
    /// Esc went down (and Esc is not itself the shortcut).
    Escape,
}

/// Turns the stream of all key events into shortcut signals. Mirrors handy-keys' own `HotkeyManager` matching,
/// and adds the chord and Esc signals that Hex-style dictation needs.
#[derive(Debug)]
pub struct Matcher {
    hotkey: Hotkey,
    down: bool,
}

impl Matcher {
    pub fn new(hotkey: Hotkey) -> Self {
        Matcher { hotkey, down: false }
    }

    pub fn hotkey(&self) -> &Hotkey {
        &self.hotkey
    }

    pub fn set(&mut self, hotkey: Hotkey) {
        self.hotkey = hotkey;
        self.down = false;
    }

    pub fn feed(&mut self, ev: &KeyEvent) -> Option<Signal> {
        if ev.key.is_some_and(is_mouse) {
            return None; // clicking while holding Option is not typing
        }
        let h = &self.hotkey;
        if ev.is_key_down {
            if !self.down && h.modifiers.matches(ev.modifiers) && h.key == ev.key {
                self.down = true;
                return Some(Signal::Pressed);
            }
            if self.down && h.key.is_none() && ev.key.is_some() {
                return Some(Signal::Chord);
            }
            if ev.key == Some(Key::Escape) && h.key != Some(Key::Escape) {
                return Some(Signal::Escape);
            }
            None
        } else {
            let released = self.down
                && ((ev.key.is_some() && h.key == ev.key) || (ev.key.is_none() && !h.modifiers.matches(ev.modifiers)));
            if released {
                self.down = false;
                return Some(Signal::Released);
            }
            None
        }
    }
}

/// "Press your new shortcut": collects key events until a combination is complete.
///
/// * A key with or without modifiers (`ctrl+space`, `f5`) is taken as soon as the key goes down.
/// * Modifiers alone (`option`, `option_right+cmd_right`, `fn`) are taken when they are all let go, using the
///   largest set held, so you can press Right Option alone, or Ctrl then Shift.
/// * Esc on its own cancels.
#[derive(Debug)]
pub struct Capture {
    widest: Modifiers,
}

impl Default for Capture {
    fn default() -> Self {
        Capture { widest: Modifiers::empty() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CaptureStep {
    /// Still collecting; what is held right now, for the UI ("⌥", "⌃⇧").
    Partial(Modifiers),
    Done(Hotkey),
    Cancelled,
}

impl Capture {
    pub fn new() -> Self {
        Capture::default()
    }

    pub fn feed(&mut self, ev: &KeyEvent) -> CaptureStep {
        if ev.key.is_some_and(is_mouse) {
            return CaptureStep::Partial(ev.modifiers); // a click (on Cancel, say) is never the new shortcut
        }
        if ev.is_key_down {
            if let Some(key) = ev.key {
                if key == Key::Escape && ev.modifiers.is_empty() {
                    return CaptureStep::Cancelled;
                }
                return match Hotkey::new(ev.modifiers, Some(key)) {
                    Ok(h) => CaptureStep::Done(h),
                    Err(_) => CaptureStep::Partial(ev.modifiers),
                };
            }
            self.widest |= ev.modifiers;
            CaptureStep::Partial(ev.modifiers)
        } else if ev.key.is_none() && ev.modifiers.is_empty() && !self.widest.is_empty() {
            let w = std::mem::replace(&mut self.widest, Modifiers::empty());
            match Hotkey::new(w, None) {
                Ok(h) => CaptureStep::Done(h),
                Err(_) => CaptureStep::Partial(Modifiers::empty()),
            }
        } else {
            CaptureStep::Partial(ev.modifiers)
        }
    }
}

/// Human-readable shortcut for the UI: `⌥` / `Right ⌥` / `⌃Space` on a Mac, `Ctrl+Space` elsewhere.
pub fn display(h: &Hotkey) -> String {
    display_parts(h.modifiers, h.key.map(|k| k.to_string()))
}

pub fn display_modifiers(m: Modifiers) -> String {
    display_parts(m, None)
}

fn display_parts(m: Modifiers, key: Option<String>) -> String {
    let mac = cfg!(target_os = "macos");
    // (left, right, symbol on mac, name elsewhere)
    let groups: [(Modifiers, Modifiers, &str, &str); 4] = [
        (Modifiers::CTRL_LEFT, Modifiers::CTRL_RIGHT, "⌃", "Ctrl"),
        (Modifiers::OPT_LEFT, Modifiers::OPT_RIGHT, "⌥", "Alt"),
        (Modifiers::SHIFT_LEFT, Modifiers::SHIFT_RIGHT, "⇧", "Shift"),
        (Modifiers::CMD_LEFT, Modifiers::CMD_RIGHT, "⌘", "Win"),
    ];
    let mut parts: Vec<String> = Vec::new();
    if m.contains(Modifiers::FN) {
        parts.push(if mac { "fn".into() } else { "Fn".into() });
    }
    for (left, right, sym, name) in groups {
        let label = if mac { sym } else { name };
        let (l, r) = (m.contains(left), m.contains(right));
        if l && r {
            parts.push(label.into());
        } else if l {
            parts.push(format!("Left {label}"));
        } else if r {
            parts.push(format!("Right {label}"));
        }
    }
    if let Some(k) = key {
        parts.push(k);
    }
    if mac {
        // "Right ⌥" reads better spaced; plain symbols run together like macOS menus
        if parts.iter().any(|p| p.contains(' ')) {
            parts.join(" ")
        } else {
            parts.concat()
        }
    } else {
        parts.join("+")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(m: Modifiers, k: Option<Key>) -> KeyEvent {
        KeyEvent { modifiers: m, key: k, is_key_down: true, changed_modifier: None }
    }
    fn up(m: Modifiers, k: Option<Key>) -> KeyEvent {
        KeyEvent { modifiers: m, key: k, is_key_down: false, changed_modifier: None }
    }

    #[test]
    fn defaults_parse() {
        assert!(parse(default_shortcut()).is_ok());
        assert!(parse(OLD_DEFAULT).is_ok(), "0.1 settings keep working");
        assert!(parse("option_right").is_ok());
        assert!(parse("fn").is_ok());
        assert!(parse("cmd+shift+d").is_ok());
        assert!(parse("").is_err());
    }

    #[test]
    fn setting_string_round_trips() {
        for s in ["option", "ctrl+space", "cmd+shift+d", "f5"] {
            let h = parse(s).unwrap();
            assert_eq!(parse(&to_setting(&h)).unwrap(), h, "{s}");
        }
    }

    #[test]
    fn accelerator_for_fallback() {
        assert_eq!(to_accelerator(&parse("ctrl+space").unwrap()).as_deref(), Some("Ctrl+Space"));
        assert_eq!(to_accelerator(&parse("Ctrl+Shift+Space").unwrap()).as_deref(), Some("Ctrl+Shift+Space"));
        assert_eq!(to_accelerator(&parse("option").unwrap()), None);
    }

    #[test]
    fn modifier_only_hold_and_release() {
        let mut m = Matcher::new(parse("option").unwrap());
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, None)), Some(Signal::Pressed));
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, None)), None, "repeat flagsChanged is not a second press");
        assert_eq!(m.feed(&up(Modifiers::empty(), None)), Some(Signal::Released));
    }

    #[test]
    fn typing_option_e_is_a_chord() {
        let mut m = Matcher::new(parse("option").unwrap());
        m.feed(&down(Modifiers::OPT_LEFT, None));
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, Some(Key::E))), Some(Signal::Chord));
        assert_eq!(m.feed(&up(Modifiers::OPT_LEFT, Some(Key::E))), None);
        assert_eq!(m.feed(&up(Modifiers::empty(), None)), Some(Signal::Released));
    }

    #[test]
    fn right_option_only_ignores_left() {
        let mut m = Matcher::new(parse("option_right").unwrap());
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, None)), None);
        assert_eq!(m.feed(&up(Modifiers::empty(), None)), None);
        assert_eq!(m.feed(&down(Modifiers::OPT_RIGHT, None)), Some(Signal::Pressed));
        assert_eq!(m.feed(&up(Modifiers::empty(), None)), Some(Signal::Released));
    }

    #[test]
    fn keyed_shortcut() {
        let mut m = Matcher::new(parse("ctrl+space").unwrap());
        assert_eq!(m.feed(&down(Modifiers::CTRL_LEFT, None)), None);
        assert_eq!(m.feed(&down(Modifiers::CTRL_LEFT, Some(Key::Space))), Some(Signal::Pressed));
        assert_eq!(m.feed(&down(Modifiers::CTRL_LEFT, Some(Key::Space))), None, "auto-repeat");
        assert_eq!(m.feed(&down(Modifiers::CTRL_LEFT, Some(Key::A))), None, "no chord for keyed shortcuts");
        assert_eq!(m.feed(&up(Modifiers::CTRL_LEFT, Some(Key::Space))), Some(Signal::Released));
    }

    #[test]
    fn escape_is_reported() {
        let mut m = Matcher::new(parse("option").unwrap());
        assert_eq!(m.feed(&down(Modifiers::empty(), Some(Key::Escape))), Some(Signal::Escape));
    }

    #[test]
    fn capture_keyed() {
        let mut c = Capture::new();
        assert_eq!(c.feed(&down(Modifiers::CTRL_LEFT, None)), CaptureStep::Partial(Modifiers::CTRL_LEFT));
        let step = c.feed(&down(Modifiers::CTRL_LEFT, Some(Key::Space)));
        let CaptureStep::Done(h) = step else { panic!("{step:?}") };
        assert_eq!(h.key, Some(Key::Space));
    }

    #[test]
    fn capture_modifier_only_takes_widest_on_release() {
        let mut c = Capture::new();
        c.feed(&down(Modifiers::CTRL_LEFT, None));
        c.feed(&down(Modifiers::CTRL_LEFT | Modifiers::SHIFT_LEFT, None));
        assert_eq!(c.feed(&up(Modifiers::SHIFT_LEFT, None)), CaptureStep::Partial(Modifiers::SHIFT_LEFT));
        let step = c.feed(&up(Modifiers::empty(), None));
        let CaptureStep::Done(h) = step else { panic!("{step:?}") };
        assert!(h.key.is_none());
        assert_eq!(h.modifiers, Modifiers::CTRL_LEFT | Modifiers::SHIFT_LEFT);
    }

    #[test]
    fn capture_right_option_alone() {
        let mut c = Capture::new();
        c.feed(&down(Modifiers::OPT_RIGHT, None));
        let CaptureStep::Done(h) = c.feed(&up(Modifiers::empty(), None)) else { panic!() };
        let mut m = Matcher::new(parse(&to_setting(&h)).unwrap());
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, None)), None, "left option must not trigger a right-option shortcut");
    }

    #[test]
    fn mouse_buttons_are_never_shortcuts() {
        assert!(parse("mouseleft").is_err());
        let mut c = Capture::new();
        assert_eq!(c.feed(&down(Modifiers::empty(), Some(Key::MouseLeft))), CaptureStep::Partial(Modifiers::empty()));
        let mut m = Matcher::new(parse("option").unwrap());
        m.feed(&down(Modifiers::OPT_LEFT, None));
        assert_eq!(m.feed(&down(Modifiers::OPT_LEFT, Some(Key::MouseLeft))), None, "Option-click is not a chord");
    }

    #[test]
    fn capture_escape_cancels() {
        let mut c = Capture::new();
        assert_eq!(c.feed(&down(Modifiers::empty(), Some(Key::Escape))), CaptureStep::Cancelled);
    }

    #[test]
    fn display_is_readable() {
        let s = display(&parse("ctrl+space").unwrap());
        assert!(s.contains("Space"), "{s}");
        let r = display(&parse("option_right").unwrap());
        assert!(r.starts_with("Right"), "{r}");
    }
}
