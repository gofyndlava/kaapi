mod dictation;
mod paste;
mod permissions;
mod recorder;

use dictation::{show_main, Dictation};
use kaapi_core::{
    lang::{self, Language},
    store::{HistoryEntry, Settings},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_opener::OpenerExt;

type Dict<'a> = State<'a, Arc<Dictation>>;

#[derive(Serialize)]
struct PackInfo {
    name: &'static str,
    installed: bool,
    downloading: bool,
    size_mb: u32,
}

#[derive(Serialize)]
struct AppState {
    version: String,
    settings: Settings,
    languages: &'static [Language],
    packs: Vec<PackInfo>,
    permissions: permissions::Status,
    history: Vec<HistoryEntry>,
    shortcut_error: Option<String>,
    data_dir: String,
}

fn build_state(d: &Arc<Dictation>, app: &AppHandle) -> AppState {
    let downloading = d.downloading();
    AppState {
        version: app.package_info().version.to_string(),
        settings: d.settings(),
        languages: lang::LANGUAGES,
        packs: lang::packs()
            .into_iter()
            .map(|p| PackInfo {
                name: p,
                installed: d.models.is_installed(p),
                downloading: downloading.iter().any(|x| x == p),
                size_mb: lang::pack_size_mb(p),
            })
            .collect(),
        permissions: permissions::status(),
        history: d.store.load_history(),
        shortcut_error: d.shortcut_error.lock().unwrap().clone(),
        data_dir: d.store.dir().display().to_string(),
    }
}

#[tauri::command]
fn get_state(d: Dict, app: AppHandle) -> AppState {
    build_state(&d, &app)
}

#[tauri::command]
fn save_settings(d: Dict, app: AppHandle, settings: Settings) -> Result<AppState, String> {
    if lang::find(&settings.language).is_none() {
        return Err(format!("unknown language '{}'", settings.language));
    }
    let old = d.settings();
    d.store.save_settings(&settings).map_err(|e| e.to_string())?;
    *d.settings.lock().unwrap() = settings.clone();
    d.set_mode(settings.mode);
    if settings.shortcut != old.shortcut {
        d.apply_shortcut();
    }
    if settings.launch_at_login != old.launch_at_login {
        let al = app.autolaunch();
        let r = if settings.launch_at_login { al.enable() } else { al.disable() };
        if let Err(e) = r {
            log::warn!("autostart: {e}");
        }
    }
    if settings.language != old.language {
        d.preload();
    }
    Ok(build_state(&d, &app))
}

#[tauri::command]
fn download_pack(d: Dict, pack: String) -> Result<(), String> {
    d.inner().download_pack(&pack)
}

#[tauri::command]
fn check_permissions() -> permissions::Status {
    permissions::status()
}

/// Show the OS prompt if there is one, and open the matching System Settings pane.
#[tauri::command]
fn request_permission(app: AppHandle, kind: String) {
    permissions::request(&kind);
    if let Some(url) = permissions::settings_url(&kind) {
        let _ = app.opener().open_url(url, None::<&str>);
    }
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only web links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_history(d: Dict) -> Result<(), String> {
    d.store.clear_history().map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_dictation(d: Dict) {
    d.inner().toggle();
}

#[tauri::command]
fn cancel_dictation(d: Dict) {
    d.cancel();
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Kaapi", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Start / stop dictation", true, None::<&str>)?;
    let cancel = MenuItem::with_id(app, "cancel", "Cancel recording", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Kaapi", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &cancel, &PredefinedMenuItem::separator(app)?, &quit])?;
    let mut tray = TrayIconBuilder::with_id("kaapi")
        .tooltip("Kaapi")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "toggle" => {
                if let Some(d) = app.try_state::<Arc<Dictation>>() {
                    d.inner().toggle();
                }
            }
            "cancel" => {
                if let Some(d) = app.try_state::<Arc<Dictation>>() {
                    d.cancel();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Kaapi")
        .inner_size(360.0, 56.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        .focusable(false) // must never take keyboard focus from the app you are typing into
        .visible(false)
        .build()?;
    let _ = w.set_ignore_cursor_events(true);
    Ok(())
}

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_log::Builder::new().level(log::LevelFilter::Info).build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if let Some(d) = app.try_state::<Arc<Dictation>>() {
                        d.inner().on_shortcut(event.state() == ShortcutState::Pressed);
                    }
                })
                .build(),
        );

    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_plugin_macos_permissions::init());

    let app = builder
        .setup(|app| {
            let handle = app.handle().clone();
            let dict = Dictation::new(handle.clone())?;
            app.manage(dict.clone());

            create_overlay(&handle)?;
            setup_tray(&handle)?;
            dict.apply_shortcut();
            dict.preload();

            // Show the window on first run or whenever something needs the user's attention.
            let s = dict.settings();
            let needs_attention = !s.onboarded
                || !dict.models.is_installed(dict.language().pack)
                || !permissions::microphone_granted()
                || !permissions::accessibility_granted();
            if needs_attention {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window keeps Kaapi running in the tray / menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_settings,
            download_pack,
            check_permissions,
            request_permission,
            open_url,
            copy_text,
            clear_history,
            toggle_dictation,
            cancel_dictation,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Kaapi");

    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            show_main(_app);
        }
    });
}
