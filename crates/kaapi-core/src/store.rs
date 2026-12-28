//! Settings and dictation history, as small JSON files in the app's data folder.

use crate::hotkey::Mode;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Global shortcut in Tauri accelerator syntax, e.g. "Alt+Space".
    pub shortcut: String,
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
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shortcut: default_shortcut().to_string(),
            mode: Mode::Both,
            language: crate::lang::default_language().code.to_string(),
            auto_paste: true,
            overlay: true,
            onboarded: false,
            launch_at_login: false,
            history_limit: 200,
            meetings_dir: String::new(),
            meeting_retention: crate::meeting::Retention::Forever,
        }
    }
}

/// Default shortcut. Ctrl+Shift+Space is free on macOS, Windows and Linux desktops by default.
pub fn default_shortcut() -> &'static str {
    "Ctrl+Shift+Space"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Unix seconds.
    pub ts: u64,
    pub lang: String,
    pub text: String,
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
        fs::read(self.settings_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        write_atomic(&self.settings_path(), &serde_json::to_vec_pretty(s)?)
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        fs::read(self.history_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Newest first, capped at `limit`.
    pub fn push_history(&self, entry: HistoryEntry, limit: usize) -> Result<Vec<HistoryEntry>> {
        let mut h = self.load_history();
        h.insert(0, entry);
        h.truncate(limit.max(1));
        write_atomic(&self.history_path(), &serde_json::to_vec_pretty(&h)?)?;
        Ok(h)
    }

    pub fn clear_history(&self) -> Result<()> {
        write_atomic(&self.history_path(), b"[]").map_err(|e| Error::msg(e.to_string()))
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
    fn history_is_newest_first_and_capped() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(d.path());
        for i in 0..5 {
            s.push_history(HistoryEntry { ts: i, lang: "kn".into(), text: format!("t{i}") }, 3).unwrap();
        }
        let h = s.load_history();
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].text, "t4");
        assert_eq!(h[2].text, "t2");
        s.clear_history().unwrap();
        assert!(s.load_history().is_empty());
    }
}
