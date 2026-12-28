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
}

pub struct Meetings {
    app: AppHandle,
    dict: Arc<Dictation>,
    session: Mutex<Option<Session>>,
    saving: AtomicBool,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Meetings {
    pub fn new(app: AppHandle, dict: Arc<Dictation>) -> Arc<Meetings> {
        Arc::new(Meetings { app, dict, session: Mutex::new(None), saving: AtomicBool::new(false) })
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
        if !self.dict.models.is_installed(language.pack) {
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
        let capture = match Capture::start(on_audio) {
            Ok(c) => c,
            Err(e) => {
                self.dict.pin_engine(false);
                let _ = jobs.send(Job::Finish);
                return Err(e);
            }
        };
        let them_error = capture.them_error.clone();
        *self.session.lock().unwrap() = Some(Session { live, capture: Some(capture), paused, jobs, them_error });
        log::info!("meeting: recording started ({})", language.code);
        self.emit_state();
        Ok(self.state())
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

    pub fn delete(&self, id: &str) -> Result<(), String> {
        self.store().delete(id).map_err(|e| e.to_string())
    }

    pub fn dir_of(&self, id: &str) -> PathBuf {
        self.store().dir_of(id)
    }
}
