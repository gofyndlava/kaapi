//! Put text where the cursor is: copy to the clipboard, send the paste keystroke, restore the clipboard.
//!
//! macOS needs the Accessibility permission to send keystrokes. Without it (or if the keystroke fails) the text
//! stays on the clipboard so the user can paste it by hand, and the caller is told.

use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};
use std::sync::mpsc;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

#[derive(Debug)]
pub enum Outcome {
    Pasted,
    /// Text is on the clipboard but could not be pasted automatically.
    CopiedOnly(String),
}

pub fn paste(app: &AppHandle, text: &str) -> Outcome {
    let saved = app.clipboard().read_text().ok();
    if let Err(e) = app.clipboard().write_text(text.to_string()) {
        return Outcome::CopiedOnly(format!("could not use the clipboard: {e}"));
    }
    if !crate::permissions::accessibility_granted() {
        return Outcome::CopiedOnly("Accessibility permission is missing".into());
    }
    // Let the pasteboard settle before the target app reads it.
    std::thread::sleep(Duration::from_millis(60));

    // Keystrokes must be sent from the main thread on macOS (keyboard-layout APIs).
    let (tx, rx) = mpsc::sync_channel::<Result<(), String>>(1);
    if app.run_on_main_thread(move || {
        let _ = tx.send(send_paste_keys());
    })
    .is_err()
    {
        return Outcome::CopiedOnly("app is shutting down".into());
    }
    match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Outcome::CopiedOnly(e),
        Err(_) => return Outcome::CopiedOnly("paste keystroke timed out".into()),
    }

    // Give the target app time to read our text, then put the user's previous clipboard back.
    if let Some(prev) = saved {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            let _ = app.clipboard().write_text(prev);
        });
    }
    Outcome::Pasted
}

fn send_paste_keys() -> Result<(), String> {
    let mut enigo = Enigo::new(&EnigoSettings { open_prompt_to_get_permissions: false, ..EnigoSettings::default() })
        .map_err(|e| format!("cannot send keystrokes: {e}"))?;

    // Virtual key codes, so the shortcut works on any keyboard layout.
    #[cfg(target_os = "macos")]
    let (modifier, v) = (Key::Meta, Key::Other(9)); // kVK_ANSI_V
    #[cfg(target_os = "windows")]
    let (modifier, v) = (Key::Control, Key::Other(0x56)); // VK_V
    #[cfg(all(unix, not(target_os = "macos")))]
    let (modifier, v) = (Key::Control, Key::Unicode('v'));

    let err = |e: enigo::InputError| format!("keystroke failed: {e}");
    enigo.key(modifier, Direction::Press).map_err(err)?;
    std::thread::sleep(Duration::from_millis(25));
    let click = enigo.key(v, Direction::Click);
    std::thread::sleep(Duration::from_millis(25));
    // always release the modifier, even if the click failed
    let release = enigo.key(modifier, Direction::Release);
    click.map_err(err)?;
    release.map_err(err)
}
