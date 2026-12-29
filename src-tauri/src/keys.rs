//! The global dictation shortcut, Hex-style, on a low-level keyboard listener (handy-keys, the keyboard layer
//! of Handy; MIT).
//!
//! One thread owns the listener (a CGEventTap on macOS, a low-level hook on Windows, evdev on Linux) and turns
//! key events into [`Signal`]s with [`Matcher`]: pressed, released, "another key while a modifier-only shortcut
//! was held" and Esc. This is what makes "hold Option to talk" possible; Tauri's global-shortcut API can't see
//! a modifier on its own.
//!
//! The listener needs Accessibility on macOS (the same permission pasting needs) and read access to
//! `/dev/input` on Linux. Until it can start, the thread retries every few seconds and the app falls back to
//! Tauri's global shortcut for shortcuts that have a key (see `Dictation::apply_shortcut`).
//!
//! While the settings window records a new shortcut, events go to a [`Capture`] instead of the matcher.

use handy_keys::{BlockingHotkeys, Hotkey, KeyboardListener};
use kaapi_core::shortcut::{self, Capture, CaptureStep, Matcher, Signal};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a shortcut is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Dictate,
    /// Paste the last dictation again (Hex: ⌥⇧V).
    PasteLast,
}

pub enum KeyMsg {
    /// Something happened to one of the shortcuts.
    Shortcut(Binding, Signal),
    /// A step of "press your new shortcut" for one of the shortcuts.
    Capture(Binding, CaptureStep),
    /// The listener just started (true) or stopped (false): re-apply the shortcut / fallback.
    Listening(bool),
}

pub type KeyFn = Arc<dyn Fn(KeyMsg) + Send + Sync>;

struct Shared {
    matchers: Mutex<Vec<(Binding, Matcher)>>,
    capture: Mutex<Option<(Binding, Capture)>>,
    blocking: BlockingHotkeys,
    listening: AtomicBool,
    error: Mutex<Option<String>>,
    /// Set to drop and reopen the listener (a permission was just granted).
    restart: AtomicBool,
}

/// Reopen a listener that has seen no key at all for this long, quietly. macOS can disable an event tap without
/// telling the app (after sleep, Secure Input, a permission change), which leaves the shortcut dead; Hex checks
/// its taps every 5 s for the same reason. handy-keys doesn't expose the tap, so an idle reopen stands in.
const IDLE_REOPEN: Duration = Duration::from_secs(300);

pub struct Keys {
    shared: Arc<Shared>,
}

impl Keys {
    /// Start the listener thread. `on_msg` runs on that thread: keep it short.
    pub fn start(bindings: Vec<(Binding, Hotkey)>, on_msg: KeyFn) -> Keys {
        let blocking: BlockingHotkeys = Arc::new(Mutex::new(HashSet::new()));
        let shared = Arc::new(Shared {
            matchers: Mutex::new(Vec::new()),
            capture: Mutex::new(None),
            blocking,
            listening: AtomicBool::new(false),
            error: Mutex::new(None),
            restart: AtomicBool::new(false),
        });
        set_all(&shared, bindings);
        let s = shared.clone();
        let _ = std::thread::Builder::new().name("kaapi-keys".into()).spawn(move || run(s, on_msg));
        Keys { shared }
    }

    /// Whether the low-level listener is running (false: waiting for permission, or unsupported).
    pub fn listening(&self) -> bool {
        self.shared.listening.load(SeqCst)
    }

    /// Why the listener isn't running, if it isn't.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    /// Drop and reopen the listener, e.g. right after a permission was granted (a tap opened before the grant
    /// can stay deaf).
    pub fn restart(&self) {
        self.shared.restart.store(true, SeqCst);
    }

    /// Replace all shortcuts (dictation first, then the others).
    pub fn set_hotkeys(&self, bindings: Vec<(Binding, Hotkey)>) {
        set_all(&self.shared, bindings);
    }

    /// Begin "press your new shortcut". Fails if the listener isn't running.
    pub fn start_capture(&self, binding: Binding) -> Result<(), String> {
        if !self.listening() {
            return Err(self.error().unwrap_or_else(|| "The keyboard listener isn't running yet".into()));
        }
        *self.shared.capture.lock().map_err(|e| e.to_string())? = Some((binding, Capture::new()));
        Ok(())
    }

    pub fn cancel_capture(&self) {
        if let Ok(mut c) = self.shared.capture.lock() {
            *c = None;
        }
    }
}

/// Only shortcuts with a key are kept from reaching other apps (Ctrl+Space must not also type a space).
/// Modifier-only shortcuts are never blocked: Option must keep working for Option+E and friends.
fn set_all(s: &Shared, bindings: Vec<(Binding, Hotkey)>) {
    if let Ok(mut b) = s.blocking.lock() {
        b.clear();
        for (_, h) in &bindings {
            if !shortcut::is_modifier_only(h) {
                b.insert(h.clone());
            }
        }
    }
    if let Ok(mut m) = s.matchers.lock() {
        *m = bindings.into_iter().map(|(b, h)| (b, Matcher::new(h))).collect();
    }
}

fn open(blocking: &BlockingHotkeys) -> Result<KeyboardListener, String> {
    match KeyboardListener::new_with_blocking(blocking.clone()) {
        Ok(l) => Ok(l),
        // Linux without /dev/uinput: still detect the shortcut, just don't swallow it
        Err(blocking_err) => KeyboardListener::new().map_err(|e| {
            log::debug!("keyboard listener: {e} / with blocking: {blocking_err}");
            if cfg!(target_os = "macos") {
                "Allow Accessibility for Kaapi (System Settings › Privacy & Security › Accessibility) so it can see your shortcut.".to_string()
            } else if cfg!(target_os = "linux") {
                "Kaapi can't read the keyboard yet. The .deb and .rpm set this up; otherwise run `sudo usermod -aG input $USER` and log in again.".to_string()
            } else {
                format!("Cannot watch the keyboard: {e}")
            }
        }),
    }
}

fn run(s: Arc<Shared>, on_msg: KeyFn) {
    let mut logged_error = false;
    let mut announce = true; // false after a quiet idle reopen: nothing changed for the app
    loop {
        let listener = match open(&s.blocking) {
            Ok(l) => l,
            Err(e) => {
                if !logged_error {
                    log::warn!("shortcut listener not available yet: {e}");
                    logged_error = true;
                }
                *s.error.lock().unwrap() = Some(e);
                if s.listening.swap(false, SeqCst) {
                    on_msg(KeyMsg::Listening(false));
                }
                announce = true;
                // permission may be granted any moment (macOS asks once); retry quietly
                std::thread::sleep(Duration::from_secs(3));
                continue;
            }
        };
        logged_error = false;
        let mut seen_keys = !announce;
        let mut last_event = std::time::Instant::now();
        let mut quiet = false;
        *s.error.lock().unwrap() = None;
        if announce {
            s.listening.store(true, SeqCst);
            log::info!("shortcut listener running");
            on_msg(KeyMsg::Listening(true));
        }
        announce = true;

        loop {
            if s.restart.swap(false, SeqCst) {
                log::info!("keyboard listener: reopening (permissions changed)");
                break;
            }
            let idle_capture = s.capture.lock().map(|c| c.is_none()).unwrap_or(true);
            if idle_capture && last_event.elapsed() >= IDLE_REOPEN {
                log::debug!("keyboard listener: idle for {} s, reopening", IDLE_REOPEN.as_secs());
                quiet = true;
                break;
            }
            let ev = match listener.recv_timeout(Duration::from_millis(500)) {
                Ok(ev) => {
                    last_event = std::time::Instant::now();
                    ev
                }
                Err(handy_keys::Error::Timeout) => continue,
                Err(e) => {
                    log::warn!("shortcut listener stopped: {e}");
                    break;
                }
            };
            if !seen_keys {
                // proof that macOS delivers key presses to Kaapi (if this never appears, a permission is missing)
                log::info!("keyboard listener: key presses are arriving");
                seen_keys = true;
            }
            // recording a new shortcut takes every key
            let step = {
                let mut cap = s.capture.lock().unwrap();
                match cap.as_mut() {
                    Some((binding, c)) => {
                        let binding = *binding;
                        let step = c.feed(&ev);
                        if matches!(step, CaptureStep::Done(_) | CaptureStep::Cancelled) {
                            *cap = None;
                        }
                        Some((binding, step))
                    }
                    None => None,
                }
            };
            if let Some((binding, step)) = step {
                on_msg(KeyMsg::Capture(binding, step));
                continue;
            }
            let mut signals: Vec<(Binding, Signal)> = Vec::new();
            if let Ok(mut ms) = s.matchers.lock() {
                for (b, m) in ms.iter_mut() {
                    if let Some(sig) = m.feed(&ev) {
                        // Esc and "another key" only matter for dictation
                        if *b == Binding::Dictate || matches!(sig, Signal::Pressed | Signal::Released) {
                            signals.push((*b, sig));
                        }
                    }
                }
            }
            // Esc is reported by every matcher; pass it on once
            signals.dedup_by(|a, b| a.1 == Signal::Escape && b.1 == Signal::Escape);
            for (b, sig) in signals {
                log::debug!("shortcut {b:?} {sig:?}");
                on_msg(KeyMsg::Shortcut(b, sig));
            }
        }

        drop(listener);
        if quiet {
            announce = false; // reopen at once, without telling the app
            continue;
        }
        s.listening.store(false, SeqCst);
        on_msg(KeyMsg::Listening(false));
        std::thread::sleep(Duration::from_millis(300));
    }
}
