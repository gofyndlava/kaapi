//! Settings and dictation history, as small JSON files in the app's data folder.

use crate::hotkey::Mode;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The dictation shortcut, in handy-keys syntax: `option` (hold Option), `option_right`, `ctrl+space` …
    pub shortcut: String,
    /// Settings format version. 0 = Kaapi 0.1 (Ctrl+Shift+Space era), 1 = Hex-style shortcuts.
    /// A file without it is from 0.1, hence 0 (not the struct default).
    #[serde(default)]
    pub version: u32,
    pub mode: Mode,
    pub language: String,
    /// Paste at the cursor (false = only copy to clipboard).
    pub auto_paste: bool,
    pub overlay: bool,
    /// Set once the first-run setup (model download + permissions) has been completed or skipped.
    pub onboarded: bool,
    pub launch_at_login: bool,
    pub history_limit: usize,
    /// Where meetings are saved. Empty = the default `Documents/Kaapi Meetings`.
    pub meetings_dir: String,
    /// How long meetings are kept before they are removed automatically.
    pub meeting_retention: crate::meeting::Retention,
    /// How long dictations stay in History (Hex keeps 7 days by default).
    pub history_retention: crate::meeting::Retention,
    /// Microphone by name; empty = the system default.
    pub microphone: String,
    /// When the system default is a Bluetooth headset (AirPods …), record with the computer's own microphone
    /// instead: a Bluetooth mic drops the headphones to low-quality call audio. As in Hex.
    pub prefer_builtin_mic: bool,
    /// Start / stop sounds: "soft", "click", "pop" or "off".
    pub sounds: String,
    /// 0.0 … 1.0
    pub sound_volume: f32,
    /// Where the recording pill sits: "top" or "bottom".
    pub indicator: String,
    /// macOS: show Kaapi in the Dock (it always stays in the menu bar).
    pub show_in_dock: bool,
    /// Shortcut that pastes the last dictation again (Hex: ⌥⇧V / Ctrl+Alt+V). Empty = off.
    pub paste_last_shortcut: String,
    /// When a call starts (Zoom, Teams, a Slack huddle, Meet …): "ask" (offer to record, as in Hex), "auto"
    /// (record at once) or "off".
    pub call_detection: String,
    /// Stop and save the recording when the call app lets go of the microphone.
    pub stop_when_call_ends: bool,
    /// Apps never to offer ("Never for Slack"), by id.
    pub call_ignore: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shortcut: default_shortcut().to_string(),
            version: SETTINGS_VERSION,
            mode: Mode::Both,
            language: crate::lang::default_language().code.to_string(),
            auto_paste: true,
            overlay: true,
            onboarded: false,
            launch_at_login: false,
            history_limit: 200,
            meetings_dir: String::new(),
            meeting_retention: crate::meeting::Retention::Forever,
            history_retention: crate::meeting::Retention::Week,
            microphone: String::new(),
            prefer_builtin_mic: true,
            sounds: "soft".into(),
            sound_volume: 0.5,
            indicator: "top".into(),
            show_in_dock: true,
            paste_last_shortcut: crate::shortcut::default_paste_last().to_string(),
            call_detection: "ask".into(),
            stop_when_call_ends: true,
            call_ignore: Vec::new(),
        }
    }
}

pub const SETTINGS_VERSION: u32 = 1;

/// Default shortcut, as in Hex: hold Option on a Mac, Ctrl+Space on Windows and Linux.
pub fn default_shortcut() -> &'static str {
    crate::shortcut::default_shortcut()
}

impl Settings {
    /// Bring settings written by an older Kaapi up to date. Returns true if anything changed.
    pub fn migrate(&mut self) -> bool {
        if self.version >= SETTINGS_VERSION {
            return false;
        }
        // 0.1 shipped Ctrl+Shift+Space; move people who never changed it to the Hex-style default.
        if self.shortcut == crate::shortcut::OLD_DEFAULT {
            self.shortcut = default_shortcut().to_string();
        }
        self.version = SETTINGS_VERSION;
        true
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HistoryEntry {
    /// Stable id (milliseconds since 1970 when created). Entries from Kaapi 0.1 get one on load.
    pub id: u64,
    /// Unix seconds.
    pub ts: u64,
    pub lang: String,
    pub text: String,
    /// Length of the recording, in seconds.
    pub secs: f32,
    /// The model pack that made the text.
    pub pack: String,
    /// The text as first transcribed, when it was edited since.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
}
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn prune(h: &mut Vec<HistoryEntry>, retention: crate::meeting::Retention, now: u64) {
    if let Some(max_age) = retention.seconds() {
        h.retain(|e| e.ts + max_age >= now);
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    fn history_path(&self) -> PathBuf {
        self.dir.join("history.json")
    }

    /// Missing or unreadable file → defaults (a corrupt settings file must never stop the app starting).
    pub fn load_settings(&self) -> Settings {
        let Some(mut s) = fs::read(self.settings_path()).ok().and_then(|b| serde_json::from_slice::<Settings>(&b).ok()) else {
            return Settings::default();
        };
        if s.migrate() {
            let _ = self.save_settings(&s);
        }
        s
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        write_atomic(&self.settings_path(), &serde_json::to_vec_pretty(s)?)
    }

    /// Newest first. Entries without an id (Kaapi 0.1) get one.
    pub fn load_history(&self) -> Vec<HistoryEntry> {
        let mut h: Vec<HistoryEntry> =
            fs::read(self.history_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for (i, e) in h.iter_mut().enumerate() {
            if e.id == 0 {
                e.id = e.ts * 1000 + 999 - (i as u64 % 1000);
            }
        }
        h
    }

    fn write_history(&self, h: &[HistoryEntry]) -> Result<()> {
        write_atomic(&self.history_path(), &serde_json::to_vec_pretty(h)?)
    }

    /// Add a dictation (newest first), keeping at most `limit` and nothing older than `retention`.
    pub fn push_history(&self, mut entry: HistoryEntry, limit: usize, retention: crate::meeting::Retention) -> Result<Vec<HistoryEntry>> {
        let mut h = self.load_history();
        if entry.id == 0 || h.iter().any(|e| e.id == entry.id) {
            entry.id = h.iter().map(|e| e.id).max().unwrap_or(0).max(entry.ts * 1000) + 1;
        }
        h.insert(0, entry);
        h.truncate(limit.max(1));
        prune(&mut h, retention, now_secs());
        self.write_history(&h)?;
        Ok(h)
    }

    /// Change a dictation's text (the first version is kept in `original`).
    pub fn update_history(&self, id: u64, text: &str) -> Result<HistoryEntry> {
        let mut h = self.load_history();
        let e = h.iter_mut().find(|e| e.id == id).ok_or_else(|| Error::msg("That dictation is no longer in History"))?;
        if e.original.is_none() && e.text != text {
            e.original = Some(e.text.clone());
        }
        e.text = text.to_string();
        let out = e.clone();
        self.write_history(&h)?;
        Ok(out)
    }

    pub fn delete_history(&self, id: u64) -> Result<()> {
        let mut h = self.load_history();
        h.retain(|e| e.id != id);
        self.write_history(&h)
    }

    /// Apply the retention setting now (at startup and when it changes). Returns how many were removed.
    pub fn prune_history(&self, retention: crate::meeting::Retention) -> Result<usize> {
        let mut h = self.load_history();
        let before = h.len();
        prune(&mut h, retention, now_secs());
        if h.len() != before {
            self.write_history(&h)?;
        }
        Ok(before - h.len())
    }

    pub fn clear_history(&self) -> Result<()> {
        write_atomic(&self.history_path(), b"[]").map_err(|e| Error::msg(e.to_string()))
    }

    fn vocabulary_path(&self) -> PathBuf {
        self.dir.join("vocabulary.json")
    }

    pub fn load_vocabulary(&self) -> Vec<crate::vocabulary::Entry> {
        fs::read(self.vocabulary_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save_vocabulary(&self, v: &[crate::vocabulary::Entry]) -> Result<()> {
        write_atomic(&self.vocabulary_path(), &serde_json::to_vec_pretty(v)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing_or_corrupt() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        assert_eq!(s.load_settings(), Settings::default());
        fs::write(d.path().join("settings.json"), b"{ not json").unwrap();
        assert_eq!(s.load_settings(), Settings::default());
    }

    #[test]
    fn settings_roundtrip_and_forward_compat() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        let mut cfg = Settings::default();
        cfg.language = "te".into();
        cfg.mode = Mode::Hold;
        s.save_settings(&cfg).unwrap();
        assert_eq!(s.load_settings(), cfg);
        // an older file missing newer fields still loads, filling defaults
        fs::write(d.path().join("settings.json"), br#"{"language":"ta"}"#).unwrap();
        let loaded = s.load_settings();
        assert_eq!(loaded.language, "ta");
        assert!(loaded.auto_paste);
    }

    #[test]
    fn history_crud_and_retention() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        let now = now_secs();
        let week = crate::meeting::Retention::Week;
        let a = s.push_history(HistoryEntry { ts: now, lang: "kn".into(), text: "one".into(), ..Default::default() }, 200, week).unwrap();
        let id = a[0].id;
        assert!(id > 0);
        s.push_history(HistoryEntry { ts: now, lang: "kn".into(), text: "two".into(), ..Default::default() }, 200, week).unwrap();
        let h = s.load_history();
        assert_eq!(h.len(), 2);
        assert_ne!(h[0].id, h[1].id, "ids are unique even within one second");
        // update keeps the original
        let e = s.update_history(id, "one, fixed").unwrap();
        assert_eq!(e.text, "one, fixed");
        assert_eq!(e.original.as_deref(), Some("one"));
        // delete one
        s.delete_history(id).unwrap();
        assert_eq!(s.load_history().len(), 1);
        assert!(s.update_history(id, "x").is_err());
        // retention drops old entries
        let old = HistoryEntry { ts: now - 8 * 86_400, lang: "kn".into(), text: "old".into(), ..Default::default() };
        let mut all = s.load_history();
        all.push(old);
        s.write_history(&all).unwrap();
        assert_eq!(s.prune_history(week).unwrap(), 1);
        assert_eq!(s.load_history().len(), 1);
    }

    #[test]
    fn history_from_0_1_gets_ids() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        fs::write(d.path().join("history.json"), br#"[{"ts":1798505053,"lang":"ta","text":"a"},{"ts":1798505053,"lang":"kn","text":"b"}]"#).unwrap();
        let h = s.load_history();
        assert!(h[0].id > 0 && h[1].id > 0 && h[0].id != h[1].id);
    }

    #[test]
    fn vocabulary_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        assert!(s.load_vocabulary().is_empty());
        let v = vec![crate::vocabulary::Entry { term: "Kaapi".into(), misheard: vec!["coffee".into()] }];
        s.save_vocabulary(&v).unwrap();
        assert_eq!(s.load_vocabulary(), v);
    }

    #[test]
    fn old_default_shortcut_moves_to_hex_style_once() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        fs::write(d.path().join("settings.json"), br#"{"shortcut":"Ctrl+Shift+Space","language":"ta"}"#).unwrap();
        let loaded = s.load_settings();
        assert_eq!(loaded.shortcut, default_shortcut());
        assert_eq!(loaded.version, SETTINGS_VERSION);
        assert_eq!(loaded.language, "ta");
        // saved, and a shortcut the user picks afterwards is never touched again
        let mut again = s.load_settings();
        again.shortcut = "Ctrl+Shift+Space".into();
        s.save_settings(&again).unwrap();
        assert_eq!(s.load_settings().shortcut, "Ctrl+Shift+Space");
        // a custom 0.1 shortcut is kept
        fs::write(d.path().join("settings.json"), br#"{"shortcut":"Alt+D"}"#).unwrap();
        assert_eq!(s.load_settings().shortcut, "Alt+D");
    }

    #[test]
    fn history_is_newest_first_and_capped() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        for i in 0..5 {
            let now = now_secs();
            s.push_history(HistoryEntry { ts: now - 10 + i, lang: "kn".into(), text: format!("t{i}"), ..Default::default() }, 3, crate::meeting::Retention::Forever).unwrap();
        }
        let h = s.load_history();
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].text, "t4");
        assert_eq!(h[2].text, "t2");
        s.clear_history().unwrap();
        assert!(s.load_history().is_empty());
    }
}
