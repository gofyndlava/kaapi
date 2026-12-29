//! Meetings, the app side: start / pause / mute / stop a recording, transcribe both tracks live on a worker
//! thread, save the result as files, list and delete past meetings, and apply the retention policy.
//!
//! Events sent to the settings window:
//!   `meeting-state`    the current [`MeetingState`] (after every change)
//!   `meeting-segment`  a new transcript line `{ track, start_ms, end_ms, text }`
//!   `meeting-level`    `{ track, level }` about ten times a second per track
//!   `meeting-saved`    `{ id, dir }` when the files are written
//!   `meeting-error`    `{ message }`

use crate::dictation::Dictation;
use crate::meeting_capture::{AudioFn, Capture};
use crate::permissions;
use kaapi_core::audio;
use kaapi_core::calls::{CallApp, CallEvent, Detector};
use kaapi_core::lang::Language;
use kaapi_core::meeting::{LiveMeeting, Meeting, MeetingMeta, MeetingStore, Track, Utterance};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Default)]
pub struct MeetingState {
    /// "idle" | "recording" | "saving"
    pub phase: &'static str,
    pub id: Option<String>,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub paused: bool,
    pub muted: bool,
    pub elapsed_ms: u64,
    /// Why the call audio ("Them") isn't being recorded, if it isn't.
    pub them_error: Option<String>,
    /// The detected call this recording follows ("Slack huddle"), if it was started from one.
    pub call: Option<String>,
    pub segments: usize,
}

enum Job {
    Utterance(Track, Utterance),
    Finish,
}

struct Session {
    live: Arc<Mutex<LiveMeeting>>,
    capture: Option<Capture>,
    paused: Arc<AtomicBool>,
    jobs: Sender<Job>,
    them_error: Option<String>,
    /// The call app this recording follows (stopped when it ends).
    call: Option<CallApp>,
}

pub struct Meetings {
    app: AppHandle,
    dict: Arc<Dictation>,
    session: Mutex<Option<Session>>,
    saving: AtomicBool,
    /// A call Kaapi is offering to record right now.
    offer: Mutex<Option<CallApp>>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Meetings {
    pub fn new(app: AppHandle, dict: Arc<Dictation>) -> Arc<Meetings> {
        Arc::new(Meetings { app, dict, session: Mutex::new(None), saving: AtomicBool::new(false), offer: Mutex::new(None) })
    }

    /// Where meetings are saved: the folder chosen in settings, else `Documents/Kaapi Meetings`.
    pub fn root(&self) -> PathBuf {
        let s = self.dict.settings();
        if !s.meetings_dir.trim().is_empty() {
            return PathBuf::from(s.meetings_dir.trim());
        }
        let docs = self.app.path().document_dir().or_else(|_| self.app.path().home_dir()).unwrap_or_else(|_| PathBuf::from("."));
        docs.join("Kaapi Meetings")
    }

    pub fn store(&self) -> MeetingStore {
        MeetingStore::new(self.root())
    }

    pub fn state(&self) -> MeetingState {
        let guard = self.session.lock().unwrap();
        match guard.as_ref() {
            Some(s) => {
                let live = s.live.lock().unwrap();
                MeetingState {
                    phase: "recording",
                    id: Some(live.meeting.meta.id.clone()),
                    title: Some(live.meeting.meta.title.clone()),
                    lang: Some(live.meeting.meta.lang.clone()),
                    paused: s.paused.load(SeqCst),
                    muted: live.mic_muted(),
                    elapsed_ms: live.meeting.meta.duration_ms,
                    them_error: s.them_error.clone(),
                    call: s.call.as_ref().map(|c| c.label.clone()),
                    segments: live.meeting.segments.len(),
                }
            }
            None => MeetingState { phase: if self.saving.load(SeqCst) { "saving" } else { "idle" }, ..Default::default() },
        }
    }

    fn emit_state(&self) {
        let _ = self.app.emit("meeting-state", self.state());
    }

    fn error(&self, message: &str) {
        log::error!("meeting: {message}");
        let _ = self.app.emit("meeting-error", serde_json::json!({ "message": message }));
    }

    pub fn is_recording(&self) -> bool {
        self.session.lock().unwrap().is_some()
    }

    /// Start recording in the current dictation language.
    pub fn start(self: &Arc<Self>, title: &str) -> Result<MeetingState, String> {
        if self.is_recording() {
            return Err("A meeting is already being recorded".into());
        }
        if self.saving.load(SeqCst) {
            return Err("Still saving the last meeting, try again in a moment".into());
        }
        let language: &'static Language = self.dict.language();
        if !self.dict.models.is_available(language.pack) {
            return Err(format!("Download the {} model first", language.name));
        }
        if !permissions::microphone_granted() {
            return Err("Microphone permission needed".into());
        }
        // Not fatal: without Screen Recording we record your microphone only and say so.
        if !permissions::screen_recording_granted() {
            permissions::request("screen-recording");
        }
        self.dict.pin_engine(true);
        self.dict.load_engine_in_background(language.pack);

        let live = Arc::new(Mutex::new(LiveMeeting::new(title, language.code, now_secs())));
        let paused = Arc::new(AtomicBool::new(false));
        let (jobs, rx) = mpsc::channel::<Job>();

        // worker: transcribe utterances in order, then save
        {
            let me = self.clone();
            let live = live.clone();
            std::thread::Builder::new()
                .name("kaapi-meeting-asr".into())
                .spawn(move || {
                    while let Ok(job) = rx.recv() {
                        match job {
                            Job::Utterance(track, utt) => match me.dict.transcribe_in(&utt.pcm, language) {
                                Ok(text) => {
                                    let seg = live.lock().unwrap().add_text(track, &utt, &text);
                                    if let Some(seg) = seg {
                                        let _ = me.app.emit("meeting-segment", &seg);
                                    }
                                }
                                Err(e) => me.error(&format!("Transcription failed: {e}")),
                            },
                            Job::Finish => break,
                        }
                    }
                    let meeting = live.lock().unwrap().meeting.clone();
                    me.save(meeting);
                })
                .map_err(|e| e.to_string())?;
        }

        // capture: audio blocks → segmenter → jobs
        let on_audio: AudioFn = {
            let live = live.clone();
            let paused = paused.clone();
            let jobs = jobs.clone();
            let app = self.app.clone();
            Arc::new(move |track: Track, pcm: Vec<f32>| {
                if paused.load(SeqCst) {
                    return;
                }
                let muted = track == Track::You && live.lock().map(|l| l.mic_muted()).unwrap_or(false);
                let level = if muted { 0.0 } else { audio::level(&pcm) };
                let _ = app.emit("meeting-level", serde_json::json!({ "track": track, "level": level }));
                let utts = match live.lock() {
                    Ok(mut l) => l.feed(track, &pcm),
                    Err(_) => return,
                };
                for (t, u) in utts {
                    let _ = jobs.send(Job::Utterance(t, u));
                }
            })
        };
        let capture = match Capture::start(self.dict.mic_choice(), on_audio) {
            Ok(c) => c,
            Err(e) => {
                self.dict.pin_engine(false);
                let _ = jobs.send(Job::Finish);
                return Err(e);
            }
        };
        let them_error = capture.them_error.clone();
        *self.session.lock().unwrap() = Some(Session { live, capture: Some(capture), paused, jobs, them_error, call: None });
        log::info!("meeting: recording started ({})", language.code);
        self.emit_state();
        Ok(self.state())
    }

    // ---- call detection (as in Hex) ---------------------------------------------------------------

    /// Watch for calls starting and ending, every 1.5 s. Reads only which apps use the microphone.
    pub fn start_call_watch(self: &Arc<Self>) {
        if !crate::mic_activity::supported() {
            return;
        }
        let weak = Arc::downgrade(self);
        let _ = std::thread::Builder::new().name("kaapi-calls".into()).spawn(move || {
            let started = std::time::Instant::now();
            let mut detector = Detector::default();
            loop {
                let Some(me) = weak.upgrade() else { return };
                let s = me.dict.settings();
                if s.call_detection == "off" {
                    drop(me);
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                }
                detector.ignored = s.call_ignore.clone();
                let holders = crate::mic_activity::holders();
                for ev in detector.update(started.elapsed().as_secs_f64(), &holders) {
                    me.on_call_event(ev, &s.call_detection, s.stop_when_call_ends);
                }
                drop(me);
                std::thread::sleep(std::time::Duration::from_millis(1500));
            }
        });
    }

    fn on_call_event(self: &Arc<Self>, ev: CallEvent, mode: &str, stop_when_ends: bool) {
        match ev {
            CallEvent::Started(app) => {
                log::info!("call detected: {} ({})", app.label, app.id);
                if self.is_recording() || self.saving.load(SeqCst) {
                    return;
                }
                if mode == "auto" {
                    if let Err(e) = self.start_for_call(app) {
                        self.error(&e);
                    }
                } else {
                    *self.offer.lock().unwrap() = Some(app.clone());
                    self.show_offer(&app);
                }
            }
            CallEvent::Ended(app) => {
                log::info!("call ended: {} ({})", app.label, app.id);
                let offered = self.offer.lock().unwrap().as_ref().map(|o| o.id == app.id).unwrap_or(false);
                if offered {
                    *self.offer.lock().unwrap() = None;
                    self.hide_offer();
                }
                let follows = self.session.lock().unwrap().as_ref().and_then(|s| s.call.as_ref().map(|c| c.id == app.id)).unwrap_or(false);
                if follows && stop_when_ends {
                    log::info!("meeting: the call ended, stopping");
                    self.stop();
                }
            }
        }
    }

    /// Record the detected call; the recording stops when the call does (if set).
    pub fn start_for_call(self: &Arc<Self>, app: CallApp) -> Result<MeetingState, String> {
        self.start(&app.label)?;
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            s.call = Some(app);
        }
        self.emit_state();
        Ok(self.state())
    }

    /// The person's answer to "Slack huddle — Record?": "record", "dismiss" or "never".
    pub fn respond_offer(self: &Arc<Self>, action: &str) -> Result<MeetingState, String> {
        let app = self.offer.lock().unwrap().take();
        self.hide_offer();
        let Some(app) = app else { return Ok(self.state()) };
        match action {
            "record" => self.start_for_call(app),
            "never" => {
                let mut s = self.dict.settings();
                if !s.call_ignore.contains(&app.id) {
                    s.call_ignore.push(app.id.clone());
                }
                self.dict.store.save_settings(&s).map_err(|e| e.to_string())?;
                *self.dict.settings.lock().unwrap() = s;
                log::info!("calls: never offering {} again", app.id);
                Ok(self.state())
            }
            _ => Ok(self.state()),
        }
    }

    pub fn current_offer(&self) -> Option<CallApp> {
        self.offer.lock().unwrap().clone()
    }

    /// The small "Record this call?" card in the top-right corner, like Hex's meeting capsule. It does not take
    /// focus when it appears; it hides itself after 45 s.
    fn show_offer(&self, app: &CallApp) {
        let label = "callprompt";
        let w = match self.app.get_webview_window(label) {
            Some(w) => w,
            None => {
                let built = tauri::WebviewWindowBuilder::new(&self.app, label, tauri::WebviewUrl::App("callprompt.html".into()))
                    .title("Kaapi")
                    .inner_size(400.0, 92.0)
                    .decorations(false)
                    .transparent(true)
                    .resizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible_on_all_workspaces(true)
                    .focused(false)
                    .visible(false)
                    .build();
                match built {
                    Ok(w) => w,
                    Err(e) => {
                        log::error!("cannot show the call offer: {e}");
                        return;
                    }
                }
            }
        };
        if let Ok(Some(m)) = self.app.primary_monitor() {
            let scale = m.scale_factor();
            let x = m.position().x as f64 + m.size().width as f64 - (400.0 + 16.0) * scale;
            let y = m.position().y as f64 + 44.0 * scale;
            let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
        }
        let l = self.dict.language();
        let _ = self.app.emit_to(label, "call-offer", serde_json::json!({ "id": app.id, "label": app.label, "language": l.name }));
        let _ = w.show();
        self.dict.sound("start");
        let me_app = self.app.clone();
        let id = app.id.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(45));
            if let Some(m) = me_app.try_state::<Arc<Meetings>>() {
                let still = m.offer.lock().unwrap().as_ref().map(|o| o.id == id).unwrap_or(false);
                if still {
                    *m.offer.lock().unwrap() = None;
                    m.hide_offer();
                }
            }
        });
    }

    fn hide_offer(&self) {
        if let Some(w) = self.app.get_webview_window("callprompt") {
            let _ = w.hide();
        }
    }

    pub fn set_paused(&self, paused: bool) {
        if let Some(s) = self.session.lock().unwrap().as_ref() {
            s.paused.store(paused, SeqCst);
        }
        self.emit_state();
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some(s) = self.session.lock().unwrap().as_ref() {
            s.live.lock().unwrap().set_mic_muted(muted);
        }
        self.emit_state();
    }

    /// Stop recording. Transcription of the last words and saving continue in the background.
    pub fn stop(&self) -> MeetingState {
        let Some(mut s) = self.session.lock().unwrap().take() else { return self.state() };
        self.saving.store(true, SeqCst);
        if let Some(c) = s.capture.take() {
            c.stop();
        }
        let rest = s.live.lock().unwrap().finish();
        for (t, u) in rest {
            let _ = s.jobs.send(Job::Utterance(t, u));
        }
        let _ = s.jobs.send(Job::Finish);
        log::info!("meeting: recording stopped, finishing transcription");
        self.emit_state();
        self.state()
    }

    fn save(&self, meeting: Meeting) {
        let store = self.store();
        if meeting.segments.is_empty() && meeting.meta.duration_ms < 5_000 {
            log::info!("meeting: nothing recorded, not saved");
        } else {
            match store.save(&meeting) {
                Ok(dir) => {
                    log::info!("meeting: saved {} lines to {}", meeting.segments.len(), dir.display());
                    let _ = self.app.emit("meeting-saved", serde_json::json!({ "id": meeting.meta.id, "dir": dir.display().to_string() }));
                }
                Err(e) => self.error(&format!("Could not save the meeting: {e}")),
            }
        }
        self.saving.store(false, SeqCst);
        self.dict.pin_engine(false); // the model may be freed again once idle
        self.sweep();
        self.emit_state();
    }

    /// Apply the retention setting. Runs at startup and after every save.
    pub fn sweep(&self) {
        let removed = self.store().expire(self.dict.settings().meeting_retention, now_secs());
        if !removed.is_empty() {
            log::info!("meeting: retention removed {} meeting(s)", removed.len());
        }
    }

    pub fn list(&self) -> Vec<MeetingMeta> {
        self.store().list()
    }

    pub fn get(&self, id: &str) -> Result<Meeting, String> {
        self.store().load(id).map_err(|e| e.to_string())
    }

    pub fn rename(&self, id: &str, title: &str) -> Result<Meeting, String> {
        self.store().rename(id, title).map_err(|e| e.to_string())
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        self.store().delete(id).map_err(|e| e.to_string())
    }

    pub fn dir_of(&self, id: &str) -> PathBuf {
        self.store().dir_of(id)
    }
}
