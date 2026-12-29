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
        return Outcome::CopiedOnly("allow Kaapi under Accessibility and, on macOS 27.3+, System & App Protection Override".into());
    }
    // Transcription often finishes (0.1–0.2 s) before you have let go of the shortcut. Pressing ⌘V while
    // Ctrl / Shift / Option are still down sends ⌃⇧⌘V or ⌥⌘V, which is not paste. Wait for them, like Hex.
    let waited = wait_for_modifiers_released(Duration::from_secs(2));
    if waited > Duration::from_millis(5) {
        log::info!("waited {} ms for the shortcut keys to be released before pasting", waited.as_millis());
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

    // The key that types "v" in the active layout (Dvorak, Indic and other layouts move it), as Handy does.
    #[cfg(target_os = "macos")]
    let (modifier, v) = (Key::Meta, Key::Other(u32::from(mac::command_v_keycode())));
    #[cfg(target_os = "windows")]
    let (modifier, v) = (Key::Control, Key::Other(0x56)); // VK_V
    #[cfg(all(unix, not(target_os = "macos")))]
    let (modifier, v) = (Key::Control, Key::Unicode('v'));

    let err = |e: enigo::InputError| format!("keystroke failed: {e}");
    enigo.key(modifier, Direction::Press).map_err(err)?;
    let click = enigo.key(v, Direction::Click);
    // hold the modifier a moment: busy apps read modifier state late (Handy uses the same 100 ms)
    std::thread::sleep(Duration::from_millis(100));
    // always release the modifier, even if the click failed
    let release = enigo.key(modifier, Direction::Release);
    click.map_err(err)?;
    release.map_err(err)
}

/// Wait (up to `max`) until no Shift / Ctrl / Option / Command / Fn key is physically held. Returns how long
/// it waited.
fn wait_for_modifiers_released(max: Duration) -> Duration {
    let start = std::time::Instant::now();
    while modifiers_held() && start.elapsed() < max {
        std::thread::sleep(Duration::from_millis(10));
    }
    start.elapsed()
}

#[cfg(target_os = "macos")]
fn modifiers_held() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }
    const HID_SYSTEM_STATE: i32 = 1;
    // Shift, Control, Option, Command, Fn
    const MASK: u64 = 0x0002_0000 | 0x0004_0000 | 0x0008_0000 | 0x0010_0000 | 0x0080_0000;
    // SAFETY: reads the current keyboard modifier state; no pointers involved.
    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & MASK != 0 }
}

#[cfg(target_os = "windows")]
fn modifiers_held() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vk: i32) -> i16;
    }
    // VK_SHIFT, VK_CONTROL, VK_MENU (Alt), VK_LWIN, VK_RWIN
    // SAFETY: GetAsyncKeyState only reads key state.
    [0x10, 0x11, 0x12, 0x5B, 0x5C].iter().any(|&vk| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn modifiers_held() -> bool {
    false // no portable way to read it; the paste delay above covers the common case
}

/// Which key code types "v" with Command held in the current keyboard layout. Ported from Handy
/// (github.com/cjpais/Handy, src-tauri/src/input.rs, MIT). Must run on the main thread (TIS APIs).
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    const ANSI_V_KEYCODE: u16 = 9;
    const KEYCODE_COUNT: u16 = 128;
    const UC_KEY_ACTION_DISPLAY: u16 = 3;
    const UC_KEY_TRANSLATE_NO_DEAD_KEYS_MASK: u32 = 1;
    const COMMAND_MODIFIER_STATE: u32 = 1;

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(input_source: *const c_void, property_key: *const c_void) -> *const c_void;
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn UCKeyTranslate(
            key_layout: *const u8,
            virtual_key_code: u16,
            key_action: u16,
            modifier_key_state: u32,
            keyboard_type: u32,
            key_translate_options: u32,
            dead_key_state: *mut u32,
            max_string_length: usize,
            actual_string_length: *mut usize,
            unicode_string: *mut u16,
        ) -> i32;
        fn LMGetKbdType() -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
        fn CFRelease(value: *const c_void);
    }

    struct Source(*const c_void);
    impl Drop for Source {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: we own the reference returned by the Copy function.
                unsafe { CFRelease(self.0) };
            }
        }
    }

    pub fn command_v_keycode() -> u16 {
        // SAFETY: TIS / UCKeyTranslate read the current layout; all pointers are checked before use, and the
        // layout data stays valid while `source` is alive.
        unsafe {
            let source = Source(TISCopyCurrentKeyboardLayoutInputSource());
            if source.0.is_null() {
                return ANSI_V_KEYCODE;
            }
            let data = TISGetInputSourceProperty(source.0, kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                return ANSI_V_KEYCODE;
            }
            let layout = CFDataGetBytePtr(data);
            if layout.is_null() {
                return ANSI_V_KEYCODE;
            }
            let kbd = LMGetKbdType() as u32;
            (0..KEYCODE_COUNT)
                .find(|&code| {
                    let mut dead = 0u32;
                    let mut chars = [0u16; 4];
                    let mut len = 0usize;
                    let status = UCKeyTranslate(
                        layout,
                        code,
                        UC_KEY_ACTION_DISPLAY,
                        COMMAND_MODIFIER_STATE,
                        kbd,
                        UC_KEY_TRANSLATE_NO_DEAD_KEYS_MASK,
                        &mut dead,
                        chars.len(),
                        &mut len,
                        chars.as_mut_ptr(),
                    );
                    status == 0 && len == 1 && chars[0] == u16::from(b'v')
                })
                .unwrap_or(ANSI_V_KEYCODE)
        }
    }
}
