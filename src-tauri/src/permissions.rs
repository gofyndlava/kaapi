//! OS permissions. Only macOS gates these; Windows and Linux report everything granted.
//!
//! What Kaapi needs on macOS, and why (the same set Hex asks for):
//!   * Microphone        — to hear you.
//!   * Accessibility     — for the keyboard listener (an event tap that can keep the shortcut from reaching
//!                         other apps) and to paste.
//!   * Keystrokes        — "post event access", the privilege behind sending ⌘V. Since macOS 27.3 it is granted
//!                         separately (System Settings › Privacy & Security › System & App Protection Override),
//!                         and an app only appears there after it asks with `CGRequestPostEventAccess`. Without it
//!                         Accessibility can look granted while ⌘V never lands.
//!   * Input Monitoring  — "listen event access", so the shortcut is seen in every app.
//!   * Screen Recording  — only for Meetings, to hear the other side of a call (ScreenCaptureKit audio).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub platform: &'static str,
    pub microphone: bool,
    /// Accessibility *and* keystroke (post event) access: what the shortcut listener and pasting need.
    pub accessibility: bool,
    /// The Accessibility switch alone.
    pub ax: bool,
    /// Keystroke (post event) access alone: on macOS 27.3+ the System & App Protection Override switch.
    pub keystrokes: bool,
    pub input_monitoring: bool,
    pub screen_recording: bool,
}

#[cfg(target_os = "macos")]
mod cg {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub fn CGPreflightPostEventAccess() -> bool;
        pub fn CGRequestPostEventAccess() -> bool;
        pub fn CGPreflightListenEventAccess() -> bool;
        pub fn CGRequestListenEventAccess() -> bool;
    }
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        pub fn AXIsProcessTrusted() -> bool;
    }
}

/// Accessibility switch on (AX trusted), from macOS itself.
#[cfg(target_os = "macos")]
pub fn ax_trusted() -> bool {
    // SAFETY: plain status query.
    unsafe { cg::AXIsProcessTrusted() }
}

/// May this process post key events (⌘V)? macOS 27.3+ grants this separately from Accessibility.
#[cfg(target_os = "macos")]
pub fn post_events_granted() -> bool {
    // SAFETY: plain status query.
    unsafe { cg::CGPreflightPostEventAccess() }
}

/// May this process listen to key events in other apps (Input Monitoring)?
#[cfg(target_os = "macos")]
pub fn input_monitoring_granted() -> bool {
    // SAFETY: plain status query.
    unsafe { cg::CGPreflightListenEventAccess() }
}
#[cfg(not(target_os = "macos"))]
pub fn input_monitoring_granted() -> bool {
    true
}

#[cfg(target_os = "macos")]
fn ax_ok() -> bool {
    ax_trusted()
}
#[cfg(target_os = "macos")]
fn keystrokes_ok() -> bool {
    post_events_granted()
}
#[cfg(not(target_os = "macos"))]
fn ax_ok() -> bool {
    true
}
#[cfg(not(target_os = "macos"))]
fn keystrokes_ok() -> bool {
    true
}

/// What the keyboard listener and pasting need: Accessibility plus keystroke access.
#[cfg(target_os = "macos")]
pub fn accessibility_granted() -> bool {
    ax_trusted() && post_events_granted()
}
#[cfg(not(target_os = "macos"))]
pub fn accessibility_granted() -> bool {
    true
}

/// One line for the log, so a "shortcut does nothing" report shows what macOS said.
pub fn describe() -> String {
    #[cfg(target_os = "macos")]
    {
        format!(
            "macOS permissions: accessibility={} keystrokes={} input_monitoring={} microphone={}",
            ax_trusted(),
            post_events_granted(),
            input_monitoring_granted(),
            microphone_granted()
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        "no permissions to check on this OS".to_string()
    }
}

#[cfg(target_os = "macos")]
pub fn microphone_granted() -> bool {
    tauri::async_runtime::block_on(tauri_plugin_macos_permissions::check_microphone_permission())
}
#[cfg(not(target_os = "macos"))]
pub fn microphone_granted() -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn screen_recording_granted() -> bool {
    tauri::async_runtime::block_on(tauri_plugin_macos_permissions::check_screen_recording_permission())
}
#[cfg(not(target_os = "macos"))]
pub fn screen_recording_granted() -> bool {
    true
}

pub fn status() -> Status {
    Status {
        platform: if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "linux"
        },
        microphone: microphone_granted(),
        accessibility: accessibility_granted(),
        ax: ax_ok(),
        keystrokes: keystrokes_ok(),
        input_monitoring: input_monitoring_granted(),
        screen_recording: screen_recording_granted(),
    }
}

/// Ask macOS for a permission. Asking is what puts Kaapi into the System Settings list (Accessibility, the
/// macOS 27.3 System & App Protection Override list, Input Monitoring), so every request also asks.
#[cfg(target_os = "macos")]
pub fn request(kind: &str) {
    match kind {
        "microphone" => {
            let _ = tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_microphone_permission());
        }
        "accessibility" => {
            if !ax_trusted() {
                tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_accessibility_permission());
            }
            // SAFETY: shows macOS's request; returns whether access is already granted.
            unsafe {
                cg::CGRequestPostEventAccess();
            }
        }
        "keystrokes" => {
            // SAFETY: shows macOS's request (adds Kaapi to System & App Protection Override on 27.3+).
            unsafe {
                cg::CGRequestPostEventAccess();
            }
        }
        "input-monitoring" => {
            // SAFETY: shows macOS's request; returns whether access is already granted.
            unsafe {
                cg::CGRequestListenEventAccess();
            }
        }
        "screen-recording" => {
            tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_screen_recording_permission());
        }
        _ => {}
    }
}
#[cfg(not(target_os = "macos"))]
pub fn request(_kind: &str) {}

/// URL of the System Settings pane for a permission (macOS), so users land on the right switch.
pub fn settings_url(kind: &str) -> Option<&'static str> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    #[cfg(target_os = "macos")]
    if kind == "accessibility" && ax_trusted() && !post_events_granted() {
        // Accessibility is on but keystrokes aren't: on macOS 27.3+ that switch lives under
        // Privacy & Security › System & App Protection Override.
        return Some("x-apple.systempreferences:com.apple.preference.security?Privacy");
    }
    match kind {
        "keystrokes" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy"),
        "microphone" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"),
        "accessibility" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
        "input-monitoring" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"),
        "screen-recording" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"),
        _ => None,
    }
}

/// Clear every permission entry macOS keeps for Kaapi, for all builds at once, plus the old Swift prototype
/// (`dev.kaapi.voice`), then ask again. Each differently signed build is a separate entry ("Kaapi · 5 apps" in
/// System Settings); switches can look on while they belong to an older copy. Hex clears retired identities the
/// same way. `All` also covers the macOS 27.3 keystroke switch, whatever its internal service name.
#[cfg(target_os = "macos")]
pub fn reset_keyboard_permissions(bundle_id: &str) -> Result<(), String> {
    for id in [bundle_id, "dev.kaapi.voice"] {
        let out = std::process::Command::new("/usr/bin/tccutil")
            .args(["reset", "All", id])
            .output()
            .map_err(|e| format!("tccutil: {e}"))?;
        log::info!("tccutil reset All {id}: {}", if out.status.success() { "ok" } else { "failed" });
    }
    request("microphone");
    request("accessibility");
    request("input-monitoring");
    Ok(())
}
#[cfg(not(target_os = "macos"))]
pub fn reset_keyboard_permissions(_bundle_id: &str) -> Result<(), String> {
    Ok(())
}
