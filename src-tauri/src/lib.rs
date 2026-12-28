mod dictation;
mod meeting_capture;
mod meetings;
mod paste;
mod permissions;
mod recorder;

use dictation::{show_main, Dictation};
use meetings::{MeetingState, Meetings};
use kaapi_core::meeting::{Meeting, MeetingMeta};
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
type Meet<'a> = State<'a, Arc<Meetings>>;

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
    meetings_dir: String,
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
        meetings_dir: app.try_state::<Arc<Meetings>>().map(|m| m.root().display().to_string()).unwrap_or_default(),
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
        d.unload_engine(); // the new language's model loads on the next dictation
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

// ---- meetings -------------------------------------------------------------------------------------

#[tauri::command]
fn meeting_state(m: Meet) -> MeetingState {
    m.state()
}

#[tauri::command]
fn meeting_start(m: Meet, title: String) -> Result<MeetingState, String> {
    m.inner().start(&title)
}

#[tauri::command]
fn meeting_stop(m: Meet) -> MeetingState {
    m.stop()
}

#[tauri::command]
fn meeting_pause(m: Meet, paused: bool) -> MeetingState {
    m.set_paused(paused);
    m.state()
}

#[tauri::command]
fn meeting_mute(m: Meet, muted: bool) -> MeetingState {
    m.set_muted(muted);
    m.state()
}

#[tauri::command]
fn meetings_list(m: Meet) -> Vec<MeetingMeta> {
    m.list()
}

#[tauri::command]
fn meeting_get(m: Meet, id: String) -> Result<Meeting, String> {
    m.get(&id)
}

#[tauri::command]
fn meeting_delete(m: Meet, id: String) -> Result<Vec<MeetingMeta>, String> {
    m.delete(&id)?;
    Ok(m.list())
}

/// Show a meeting's folder (or the meetings folder when `id` is empty) in Finder / Explorer / Files.
#[tauri::command]
fn meeting_reveal(app: AppHandle, m: Meet, id: String) -> Result<(), String> {
    let path = if id.is_empty() {
        let root = m.root();
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        root
    } else {
        m.dir_of(&id).join("meeting.md")
    };
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

fn toggle_meeting(app: &AppHandle) {
    if let Some(m) = app.try_state::<Arc<Meetings>>() {
        if m.is_recording() {
            m.stop();
        } else if let Err(e) = m.inner().start("") {
            log::warn!("meeting: {e}");
            show_main(app);
            let _ = tauri::Emitter::emit(app, "meeting-error", serde_json::json!({ "message": e }));
        }
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Kaapi", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Start / stop dictation", true, None::<&str>)?;
    let cancel = MenuItem::with_id(app, "cancel", "Cancel recording", true, None::<&str>)?;
    let meeting = MenuItem::with_id(app, "meeting", "Start / stop meeting", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Kaapi", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&open, &toggle, &cancel, &PredefinedMenuItem::separator(app)?, &meeting, &PredefinedMenuItem::separator(app)?, &quit],
    )?;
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
            "meeting" => toggle_meeting(app),
            "quit" => {
                if let Some(m) = app.try_state::<Arc<Meetings>>() {
                    // never lose a meeting in progress: stop, then wait (up to 20 s) for the save
                    m.stop();
                    for _ in 0..200 {
                        if m.state().phase != "saving" {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
                app.exit(0)
            }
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
            let meetings = Meetings::new(handle.clone(), dict.clone());
            app.manage(meetings.clone());
            std::thread::spawn(move || meetings.sweep());

            create_overlay(&handle)?;
            setup_tray(&handle)?;
            dict.apply_shortcut();
            // The speech model is NOT loaded at startup: it loads when you start talking and is freed when idle,
            // so Kaapi waiting in the menu bar doesn't hold its 55 MB.
            dict.start_idle_unloader();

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
            // Closing the settings window destroys it (freeing its web view); Kaapi keeps running in the tray /
            // menu bar and opens a fresh window next time.
            if let WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    kaapi_core::mem::release_free_memory();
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
            meeting_state,
            meeting_start,
            meeting_stop,
            meeting_pause,
            meeting_mute,
            meetings_list,
            meeting_get,
            meeting_delete,
            meeting_reveal,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Kaapi");

    app.run(|_app, event| match event {
        // Closing the last window must not quit: Kaapi lives in the tray. Only "Quit Kaapi" (an explicit exit code)
        // ends the app.
        tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => show_main(_app),
        _ => {}
    });
}
