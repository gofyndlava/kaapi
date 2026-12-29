//! Kaapi core: everything that does not depend on a window system, so it can be tested anywhere.
//!
//! * [`lang`]    — the Indian languages Kaapi offers and which tinyasr model pack serves each
//! * [`models`]  — finding / downloading / unpacking model packs
//! * [`asr`]     — loading a pack and turning audio into text (tinyasr)
//! * [`audio`]   — downmix + resample microphone audio to the 16 kHz mono tinyasr expects
//! * [`store`]   — settings and dictation history (JSON files)
//! * [`hotkey`]  — hold / double-tap / toggle decision logic, identical on every platform (behaves like Hex)
//! * [`shortcut`] — the shortcut itself: matching key events, recording a new one (on handy-keys)
//! * [`calls`]   — notice calls starting and ending (Zoom, Teams, Slack huddles, Meet …) from who holds the mic
//! * [`meeting`] — two-track meeting transcripts: segmenting, Markdown / SRT / VTT, storage and retention
//! * [`vocabulary`] — names and terms to spell your way (biases recognition, fixes mishearings)
//! * [`mem`]     — hand freed memory back to the OS after a transcription

pub mod asr;
pub mod calls;
pub mod audio;
pub mod hotkey;
pub mod lang;
pub mod meeting;
pub mod mem;
pub mod models;
pub mod shortcut;
pub mod store;
pub mod vocabulary;

pub use asr::{Engine, Transcript};
pub use lang::{Language, LANGUAGES};
pub use models::{ModelStore, Progress};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Msg(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("download failed: {0}")]
    Net(String),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn msg(s: impl Into<String>) -> Self {
        Error::Msg(s.into())
    }
}
