//! The dictation pipeline: shortcut → record → transcribe → paste, plus the overlay and model management.

use crate::keys::{Binding, KeyMsg, Keys};
use crate::recorder::MicChoice;
use crate::{paste, permissions, recorder::Recorder};
use kaapi_core::{
    asr::Engine,
    hotkey::{Action, Logic},
    lang::{self, Language},
    models::ModelStore,
    shortcut::{self, CaptureStep, Signal},
    store::{HistoryEntry, Settings, Store},
    vocabulary,
};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

const OVERLAY_W: f64 = 360.0;

/// Free the speech model (about 55 MB) after this long without use. It reloads in 0.2–0.3 s, and loading starts
/// the moment the shortcut is pressed, while you are still talking, so the next dictation is not slower.
const IDLE_UNLOAD_SECS: u64 = 120;

#[derive(Serialize, Clone)]
struct OverlayMsg {
    kind: &'static str,
    text: String,
}

pub struct Dictation {
    app: AppHandle,
    pub store: Store,
    pub models: ModelStore,
    pub settings: Mutex<Settings>,
    pub shortcut_error: Mutex<Option<String>>,
    engine: Mutex<Option<Engine>>,
    recorder: Recorder,
    logic: Mutex<Logic>,
    held: AtomicBool,
    busy: AtomicBool,
    overlay_gen: AtomicU64,
    started: Instant,
    downloading: Mutex<Vec<String>>,
    /// Seconds since `started` when the model was last used.
    last_used: AtomicU64,
    /// Set while a meeting records: keep the model loaded through quiet stretches.
    pinned: AtomicBool,
    /// The low-level shortcut listener (hold Option, double-tap, Esc …).
    keys: OnceLock<Keys>,
    /// Names and terms to spell your way (biases recognition, fixes mishearings).
    vocabulary: Mutex<Vec<vocabulary::Entry>>,
    /// Seconds of audio of the clip being transcribed (for History).
    last_secs: Mutex<f32>,
}

/// Open the settings window, creating it if needed. It is created on demand and destroyed when closed, so
/// while Kaapi waits in the menu bar / tray no web view is held in memory for it.
pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
        .title("Kaapi")
        .inner_size(900.0, 660.0)
        .min_inner_size(720.0, 520.0)
        .center()
        .focused(true)
        .build();
    match built {
        Ok(w) => {
            let _ = w.set_focus();
        }
        Err(e) => log::error!("cannot open the Kaapi window: {e}"),
    }
}

impl Dictation {
    pub fn new(app: AppHandle) -> Result<Arc<Dictation>, String> {
        let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        let store = Store::new(&data);
        let settings = store.load_settings();
        let vocab = store.load_vocabulary();
        if let Ok(n) = store.prune_history(settings.history_retention) {
            if n > 0 {
                log::info!("history: retention removed {n} old dictation(s)");
            }
        }

        let mut models = ModelStore::new(data.join("models"));
        if let Ok(res) = app.path().resource_dir() {
            models = models.with_search_dir(res.join("resources").join("models")).with_search_dir(res.join("models"));
        }
        if let Ok(extra) = std::env::var("KAAPI_MODELS_DIR") {
            models = models.with_search_dir(extra);
        }

        Ok(Arc::new(Dictation {
            logic: Mutex::new(Logic::new(settings.mode)),
            app,
            store,
            models,
            settings: Mutex::new(settings),
            shortcut_error: Mutex::new(None),
            engine: Mutex::new(None),
            recorder: Recorder::new(),
            held: AtomicBool::new(false),
            busy: AtomicBool::new(false),
            overlay_gen: AtomicU64::new(0),
            started: Instant::now(),
            downloading: Mutex::new(Vec::new()),
            last_used: AtomicU64::new(0),
            pinned: AtomicBool::new(false),
            keys: OnceLock::new(),
            vocabulary: Mutex::new(vocab),
            last_secs: Mutex::new(0.0),
        }))
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn language(&self) -> &'static Language {
        lang::find(&self.settings().language).unwrap_or_else(lang::default_language)
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    // ---- shortcut -------------------------------------------------------------------------------

    /// Start the low-level shortcut listener (call once, at startup).
    pub fn start_keys(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let keys = Keys::start(
            self.bindings(),
            Arc::new(move |msg| {
                if let Some(me) = weak.upgrade() {
                    me.on_key_msg(msg);
                }
            }),
        );
        let _ = self.keys.set(keys);
    }

    /// Both shortcuts from settings (an unreadable dictation shortcut falls back to the default).
    fn bindings(&self) -> Vec<(Binding, handy_keys::Hotkey)> {
        let s = self.settings();
        let mut out = Vec::new();
        if let Ok(h) = shortcut::parse(&s.shortcut).or_else(|_| shortcut::parse(shortcut::default_shortcut())) {
            out.push((Binding::Dictate, h));
        }
        if !s.paste_last_shortcut.trim().is_empty() {
            if let Ok(h) = shortcut::parse(&s.paste_last_shortcut) {
                out.push((Binding::PasteLast, h));
            }
        }
        out
    }

    pub fn paste_last_display(&self) -> String {
        let sc = self.settings().paste_last_shortcut;
        if sc.trim().is_empty() {
            return String::new();
        }
        shortcut::parse(&sc).map(|h| shortcut::display(&h)).unwrap_or(sc)
    }

    /// The shortcut as people should see it: "⌥", "Right ⌥", "⌃Space", "Ctrl+Space".
    pub fn shortcut_display(&self) -> String {
        let sc = self.settings().shortcut;
        shortcut::parse(&sc).map(|h| shortcut::display(&h)).unwrap_or(sc)
    }

    /// Reopen the keyboard listener (after a permission was granted or reset).
    pub fn restart_keys(&self) {
        if let Some(k) = self.keys.get() {
            k.restart();
        }
    }

    pub fn shortcut_listening(&self) -> bool {
        self.keys.get().map(|k| k.listening()).unwrap_or(false)
    }

    /// (Re)apply the shortcut from settings. The low-level listener handles it when it runs; otherwise Tauri's
    /// global shortcut stands in for shortcuts that have a key. Errors are kept for the UI, never fatal.
    pub fn apply_shortcut(&self) {
        let sc = self.settings().shortcut;
        let gs = self.app.global_shortcut();
        let _ = gs.unregister_all();
        let hotkey = match shortcut::parse(&sc) {
            Ok(h) => h,
            Err(e) => {
                *self.shortcut_error.lock().unwrap() = Some(format!("{e}. Pick another shortcut."));
                return;
            }
        };
        if let Some(keys) = self.keys.get() {
            keys.set_hotkeys(self.bindings());
            if keys.listening() {
                log::info!("shortcut {sc} active (keyboard listener)");
                *self.shortcut_error.lock().unwrap() = None;
                return;
            }
        }
        // fallback while the listener waits for permission, or where it can't run
        let listener_err = self.keys.get().and_then(|k| k.error());
        let error = match shortcut::to_accelerator(&hotkey) {
            Some(acc) => match gs.register(acc.as_str()) {
                Ok(()) => {
                    log::info!("shortcut {acc} active (system shortcut; keyboard listener unavailable)");
                    None
                }
                Err(e) => {
                    log::warn!("cannot register shortcut {acc}: {e}");
                    Some(format!("Cannot use \"{}\": {e}. Pick another shortcut.", shortcut::display(&hotkey)))
                }
            },
            None => Some(listener_err.unwrap_or_else(|| {
                format!("{} on its own needs the keyboard listener, which isn't running.", shortcut::display(&hotkey))
            })),
        };
        *self.shortcut_error.lock().unwrap() = error;
    }

    /// Begin "press your new shortcut" in the settings window.
    pub fn start_shortcut_capture(&self, which: &str) -> Result<(), String> {
        let keys = self.keys.get().ok_or("The keyboard listener hasn't started")?;
        if self.logic.lock().unwrap().is_recording() {
            return Err("Finish the current dictation first".into());
        }
        keys.start_capture(if which == "paste_last" { Binding::PasteLast } else { Binding::Dictate })
    }

    pub fn cancel_shortcut_capture(&self) {
        if let Some(k) = self.keys.get() {
            k.cancel_capture();
        }
    }

    fn on_key_msg(self: &Arc<Self>, msg: KeyMsg) {
        match msg {
            KeyMsg::Shortcut(Binding::PasteLast, Signal::Pressed) => {
                let me = self.clone();
                std::thread::spawn(move || me.paste_last());
            }
            KeyMsg::Shortcut(Binding::PasteLast, _) => {}
            KeyMsg::Shortcut(_, Signal::Pressed) => self.on_shortcut(true),
            KeyMsg::Shortcut(_, Signal::Released) => self.on_shortcut(false),
            KeyMsg::Shortcut(_, Signal::Chord) => {
                let action = self.logic.lock().unwrap().on_chord();
                if action != Action::None {
                    log::info!("shortcut: another key while held (typing, not dictating) → {action:?}");
                }
                self.run(action);
            }
            KeyMsg::Shortcut(_, Signal::Escape) => {
                if self.logic.lock().unwrap().is_recording() {
                    log::info!("shortcut: Esc → cancel");
                    self.cancel();
                }
            }
            KeyMsg::Capture(binding, step) => self.on_capture(binding, step),
            KeyMsg::Listening(on) => {
                log::info!("keyboard listener {} ({})", if on { "started" } else { "stopped" }, permissions::describe());
                self.held.store(false, SeqCst); // a release may have been lost while switching
                self.apply_shortcut();
                let _ = self.app.emit("shortcut-changed", ());
            }
        }
    }

    fn on_capture(&self, binding: Binding, step: CaptureStep) {
        use serde_json::json;
        let which = if binding == Binding::PasteLast { "paste_last" } else { "dictate" };
        match step {
            CaptureStep::Partial(m) => {
                let _ = self.app.emit("shortcut-capture", json!({ "which": which, "held": shortcut::display_modifiers(m) }));
            }
            CaptureStep::Cancelled => {
                let _ = self.app.emit("shortcut-capture", json!({ "which": which, "cancelled": true }));
            }
            CaptureStep::Done(h) => {
                let setting = shortcut::to_setting(&h);
                log::info!("new {which} shortcut recorded: {setting}");
                let mut s = self.settings();
                if binding == Binding::PasteLast {
                    s.paste_last_shortcut = setting;
                } else {
                    s.shortcut = setting;
                }
                if let Err(e) = self.store.save_settings(&s) {
                    let _ = self.app.emit("shortcut-capture", json!({ "error": e.to_string() }));
                    return;
                }
                *self.settings.lock().unwrap() = s;
                *self.logic.lock().unwrap() = Logic::new(self.settings().mode);
                self.apply_shortcut();
                let _ = self.app.emit("shortcut-capture", json!({ "which": which, "done": true, "display": shortcut::display(&h) }));
            }
        }
    }

    fn run(self: &Arc<Self>, action: Action) {
        match action {
            Action::Start => self.start(),
            Action::Stop => self.stop(),
            Action::Cancel => self.discard(),
            Action::None => {}
        }
    }

    /// Throw away what is being recorded, quietly (a quick tap, or Option+E while typing).
    fn discard(&self) {
        let _ = self.recorder.stop();
        self.hide_overlay();
    }

    /// Start / stop / cancel sound, played by the overlay window (Web Audio), at the chosen volume.
    pub fn sound(&self, kind: &str) {
        let s = self.settings();
        if s.sounds == "off" || s.sound_volume <= 0.0 {
            return;
        }
        let _ = self.app.emit_to("overlay", "sound", serde_json::json!({ "kind": kind, "set": s.sounds, "volume": s.sound_volume }));
    }

    /// Play a sound set once, from the settings window's Sounds row.
    pub fn preview_sound(&self, set: &str, volume: f32) {
        let _ = self.app.emit_to("overlay", "sound", serde_json::json!({ "kind": "start", "set": set, "volume": volume }));
    }

    /// Paste the newest dictation again (Hex: ⌥⇧V).
    pub fn paste_last(&self) {
        let Some(last) = self.store.load_history().into_iter().next() else {
            self.overlay("info", "Nothing to paste yet");
            return;
        };
        log::info!("paste last dictation");
        match paste::paste(&self.app, &last.text) {
            paste::Outcome::Pasted => self.overlay("done", &last.text),
            paste::Outcome::CopiedOnly(reason) => self.overlay("error", &format!("Copied — paste with ⌘V / Ctrl+V ({reason})")),
        }
    }

    pub fn vocabulary(&self) -> Vec<vocabulary::Entry> {
        self.vocabulary.lock().unwrap().clone()
    }

    pub fn set_vocabulary(&self, v: Vec<vocabulary::Entry>) -> Result<Vec<vocabulary::Entry>, String> {
        let v = vocabulary::normalize(v);
        self.store.save_vocabulary(&v).map_err(|e| e.to_string())?;
        *self.vocabulary.lock().unwrap() = v.clone();
        Ok(v)
    }

    fn mic(&self) -> MicChoice {
        let s = self.settings();
        MicChoice { name: s.microphone, prefer_builtin: s.prefer_builtin_mic }
    }

    pub fn mic_choice(&self) -> MicChoice {
        self.mic()
    }

    pub fn set_mode(&self, mode: kaapi_core::hotkey::Mode) {
        self.logic.lock().unwrap().mode = mode;
    }

    /// Raw press / release from the OS. Auto-repeat presses while held are ignored.
    pub fn on_shortcut(self: &Arc<Self>, pressed: bool) {
        if pressed {
            if self.held.swap(true, SeqCst) {
                return;
            }
        } else {
            self.held.store(false, SeqCst);
        }
        let now = self.now();
        let action = {
            let mut l = self.logic.lock().unwrap();
            if pressed {
                l.on_press(now)
            } else {
                l.on_release(now)
            }
        };
        log::info!("shortcut {} → {action:?}", if pressed { "pressed" } else { "released" });
        self.run(action);
    }

    /// Start/stop from the window's button or the tray: hands-free until the next press.
    pub fn toggle(self: &Arc<Self>) {
        let recording = self.logic.lock().unwrap().is_recording();
        if recording {
            self.logic.lock().unwrap().cancel();
            self.stop();
        } else {
            self.logic.lock().unwrap().start_locked();
            self.start();
        }
    }

    pub fn cancel(&self) {
        if self.logic.lock().unwrap().cancel() {
            let _ = self.recorder.stop();
            self.sound("cancel");
            self.overlay("info", "Cancelled");
        }
    }

    // ---- recording → text ---------------------------------------------------------------------------

    fn start(self: &Arc<Self>) {
        let lang = self.language();
        if self.busy.load(SeqCst) {
            self.logic.lock().unwrap().cancel();
            self.overlay("info", "Still transcribing the last clip…");
            return;
        }
        if !self.models.is_available(lang.pack) {
            self.logic.lock().unwrap().cancel();
            self.overlay("error", &format!("Download the {} model first", lang.name));
            show_main(&self.app);
            return;
        }
        if !permissions::microphone_granted() {
            self.logic.lock().unwrap().cancel();
            permissions::request("microphone");
            self.overlay("error", "Microphone permission needed");
            show_main(&self.app);
            return;
        }
        let app = self.app.clone();
        match self.recorder.start(self.mic(), move |l| {
            let _ = app.emit_to("overlay", "level", l);
        }) {
            Ok(()) => {
                self.sound("start");
                self.overlay("listening", &format!("{} · {}", lang.native, lang.name));
                self.load_engine_in_background(lang.pack);
            }
            Err(e) => {
                self.logic.lock().unwrap().cancel();
                log::error!("recorder: {e}");
                self.overlay("error", &e);
            }
        }
    }

    fn stop(self: &Arc<Self>) {
        let Some(pcm) = self.recorder.stop() else {
            self.hide_overlay();
            return;
        };
        if pcm.len() < 16_000 * 3 / 10 {
            self.overlay("info", "Too short");
            return;
        }
        self.sound("stop");
        *self.last_secs.lock().unwrap() = pcm.len() as f32 / 16_000.0;
        self.busy.store(true, SeqCst);
        self.overlay("transcribing", "Transcribing…");
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.transcribe(&pcm);
            me.busy.store(false, SeqCst);
            me.finish(result);
        });
    }

    fn touch(&self) {
        self.last_used.store(self.started.elapsed().as_secs(), SeqCst);
    }

    fn ensure_engine(&self, pack: &str) -> Result<(), String> {
        self.touch();
        let mut guard = self.engine.lock().unwrap();
        if guard.as_ref().map(|e| e.pack()) != Some(pack) {
            if guard.take().is_some() {
                kaapi_core::mem::release_free_memory(); // free the old pack before loading the new one
            }
            let started = Instant::now();
            if !self.models.is_installed(pack) {
                // shipped compressed with the app (English, Hindi …): unpack once, locally, no download
                self.models.ensure(pack, &mut |_| {}).map_err(|e| e.to_string())?;
                log::info!("unpacked bundled model pack {pack} in {:.2}s", started.elapsed().as_secs_f32());
            }
            *guard = Some(Engine::load(&self.models, pack).map_err(|e| e.to_string())?);
            log::info!("loaded model pack {pack} in {:.2}s", started.elapsed().as_secs_f32());
        }
        Ok(())
    }

    pub fn load_engine_in_background(self: &Arc<Self>, pack: &'static str) {
        if !self.models.is_available(pack) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = me.ensure_engine(pack) {
                log::error!("preload failed: {e}");
            }
        });
    }

    /// Free the speech model now (language changed, or idle). The next dictation loads it again.
    pub fn unload_engine(&self) {
        let freed = self.engine.lock().map(|mut g| g.take().is_some()).unwrap_or(false);
        if freed {
            kaapi_core::mem::release_free_memory();
            log::info!("speech model unloaded");
        }
    }

    /// Keep the model loaded (meetings) or let it be freed when idle again.
    pub fn pin_engine(&self, on: bool) {
        self.pinned.store(on, SeqCst);
        self.touch();
    }

    /// Background check, every 15 s: free the model once it has been idle for [`IDLE_UNLOAD_SECS`].
    pub fn start_idle_unloader(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let _ = std::thread::Builder::new().name("kaapi-idle".into()).spawn(move || loop {
            std::thread::sleep(Duration::from_secs(15));
            let Some(me) = weak.upgrade() else { return };
            let idle = me.started.elapsed().as_secs().saturating_sub(me.last_used.load(SeqCst));
            if idle < IDLE_UNLOAD_SECS || me.busy.load(SeqCst) || me.pinned.load(SeqCst) {
                continue;
            }
            // never wait on a transcription that holds the model
            let freed = match me.engine.try_lock() {
                Ok(mut g) => g.take().is_some(),
                Err(_) => false,
            };
            if freed {
                kaapi_core::mem::release_free_memory();
                log::info!("speech model unloaded after {idle} s idle");
            }
        });
    }

    /// Transcribe audio in a given language (used by meetings). Loads that language's pack if needed.
    pub fn transcribe_in(&self, pcm: &[f32], lang: &Language) -> Result<String, String> {
        self.ensure_engine(lang.pack)?;
        let guard = self.engine.lock().unwrap();
        let engine = guard.as_ref().ok_or("model not loaded")?;
        let vocab = self.vocabulary();
        let text = engine.transcribe_with(pcm, lang.code, &vocabulary::phrases(&vocab)).map_err(|e| e.to_string())?.text;
        self.touch();
        Ok(vocabulary::apply(&text, &vocab))
    }

    fn transcribe(&self, pcm: &[f32]) -> Result<(String, &'static Language), String> {
        let lang = self.language();
        self.ensure_engine(lang.pack)?;
        let guard = self.engine.lock().unwrap();
        let engine = guard.as_ref().ok_or("model not loaded")?;
        let vocab = self.vocabulary();
        let t = engine.transcribe_with(pcm, lang.code, &vocabulary::phrases(&vocab)).map_err(|e| e.to_string())?;
        self.touch();
        log::info!("transcribed {:.1}s of {} in {:.2}s ({} chars)", t.audio_secs, lang.code, t.elapsed_secs, t.text.chars().count());
        Ok((vocabulary::apply(&t.text, &vocab), lang))
    }

    fn finish(&self, result: Result<(String, &'static Language), String>) {
        let (text, lang) = match result {
            Ok(v) => v,
            Err(e) => {
                log::error!("transcription failed: {e}");
                self.overlay("error", &e);
                return;
            }
        };
        if text.is_empty() {
            self.overlay("info", "Didn't catch that");
            return;
        }
        let s = self.settings();
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let entry = HistoryEntry {
            id: 0,
            ts,
            lang: lang.code.into(),
            text: text.clone(),
            secs: *self.last_secs.lock().unwrap(),
            pack: lang.pack.into(),
            original: None,
        };
        let _ = self.store.push_history(entry, s.history_limit, s.history_retention);
        let _ = self.app.emit("history-updated", ());

        if !s.auto_paste {
            let _ = self.app.clipboard().write_text(text.clone());
            self.overlay("done", &format!("Copied · {text}"));
            return;
        }
        match paste::paste(&self.app, &text) {
            paste::Outcome::Pasted => self.overlay("done", &text),
            paste::Outcome::CopiedOnly(reason) => {
                log::warn!("not pasted: {reason}");
                let _ = self.app.emit("permissions-changed", ());
                self.overlay("error", &format!("Copied — paste with ⌘V / Ctrl+V ({reason})"));
            }
        }
    }

    // ---- models ---------------------------------------------------------------------------------

    pub fn download_pack(self: &Arc<Self>, pack: &str) -> Result<(), String> {
        let pack: &'static str = lang::packs().into_iter().find(|p| *p == pack).ok_or("unknown model pack")?;
        {
            let mut d = self.downloading.lock().unwrap();
            if d.iter().any(|p| p == pack) {
                return Ok(());
            }
            d.push(pack.to_string());
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let app = me.app.clone();
            let result = me.models.ensure(pack, &mut |p| {
                let _ = app.emit("download-progress", serde_json::json!({ "pack": pack, "done": p.done, "total": p.total }));
            });
            me.downloading.lock().unwrap().retain(|p| p != pack);
            match result {
                Ok(_) => {
                    let _ = me.app.emit("pack-installed", pack);
                }
                Err(e) => {
                    log::error!("download of {pack} failed: {e}");
                    let _ = me.app.emit("download-error", serde_json::json!({ "pack": pack, "message": e.to_string() }));
                }
            }
        });
        Ok(())
    }

    pub fn downloading(&self) -> Vec<String> {
        self.downloading.lock().unwrap().clone()
    }

    // ---- overlay --------------------------------------------------------------------------------

    fn place_overlay(&self) {
        let Some(w) = self.app.get_webview_window("overlay") else { return };
        if let Ok(Some(m)) = self.app.primary_monitor() {
            let scale = m.scale_factor();
            let x = m.position().x as f64 + (m.size().width as f64 - OVERLAY_W * scale) / 2.0;
            let y = if self.settings().indicator == "bottom" {
                m.position().y as f64 + m.size().height as f64 - (56.0 + 96.0) * scale
            } else {
                m.position().y as f64 + 56.0 * scale
            };
            let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
        }
    }

    pub fn overlay(&self, kind: &'static str, text: &str) {
        let gen = self.overlay_gen.fetch_add(1, SeqCst) + 1;
        if !self.settings().overlay {
            return;
        }
        let Some(w) = self.app.get_webview_window("overlay") else { return };
        self.place_overlay();
        let _ = self.app.emit_to("overlay", "overlay", OverlayMsg { kind, text: text.to_string() });
        let _ = w.show();
        let hide_after = match kind {
            "done" => Some(1500),
            "info" => Some(1800),
            "error" => Some(5000),
            _ => None, // listening / transcribing stay until replaced
        };
        if let Some(ms) = hide_after {
            let app = self.app.clone();
            let gen_ref = Arc::new(gen);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                if let Some(d) = app.try_state::<Arc<Dictation>>() {
                    if d.overlay_gen.load(SeqCst) == *gen_ref {
                        d.hide_overlay();
                    }
                }
            });
        }
    }

    pub fn hide_overlay(&self) {
        if let Some(w) = self.app.get_webview_window("overlay") {
            let _ = w.hide();
        }
    }
}
