//! OS permissions. Only macOS gates these; Windows and Linux report everything granted.
//!
//! What Kaapi needs on macOS, and why:
//!   * Microphone     — to hear you.
//!   * Accessibility  — to send the ⌘V keystroke that pastes the text.
//! (No Input Monitoring: the global shortcut uses Carbon hot-keys, which need no permission.)

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub platform: &'static str,
    pub microphone: bool,
    pub accessibility: bool,
}

#[cfg(target_os = "macos")]
pub fn accessibility_granted() -> bool {
    tauri::async_runtime::block_on(tauri_plugin_macos_permissions::check_accessibility_permission())
}
#[cfg(not(target_os = "macos"))]
pub fn accessibility_granted() -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn microphone_granted() -> bool {
    tauri::async_runtime::block_on(tauri_plugin_macos_permissions::check_microphone_permission())
}
#[cfg(not(target_os = "macos"))]
pub fn microphone_granted() -> bool {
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
    }
}

/// Ask macOS to show its permission prompt (microphone) / add us to the Accessibility list.
#[cfg(target_os = "macos")]
pub fn request(kind: &str) {
    match kind {
        "microphone" => {
            let _ = tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_microphone_permission());
        }
        "accessibility" => {
            tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_accessibility_permission());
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
    match kind {
        "microphone" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"),
        "accessibility" => Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
        _ => None,
    }
}
