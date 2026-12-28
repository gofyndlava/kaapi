//! Speech → text with tinyasr.

use crate::models::ModelStore;
use crate::{Error, Result};
use std::time::Instant;
use tinyasr::{Models, Transcription, DEFAULT_BEAM, SAMPLE_RATE};

pub const SAMPLE_RATE_HZ: u32 = SAMPLE_RATE;

#[derive(Debug, Clone)]
pub struct Transcript {
    pub text: String,
    pub audio_secs: f32,
    pub elapsed_secs: f32,
}

/// A loaded model pack: about 55 MB of RAM, loaded in 0.2–0.3 s. The app loads it when you start speaking and
/// frees it after a few idle minutes.
pub struct Engine {
    models: Models,
    pack: String,
}

impl Engine {
    /// Load `pack` from the store (it must already be installed — see [`ModelStore::ensure`]).
    pub fn load(store: &ModelStore, pack: &str) -> Result<Engine> {
        let asr = store.pack_path(pack).ok_or_else(|| Error::msg(format!("model pack '{pack}' is not installed")))?;
        let vad = store.vad_path().ok_or_else(|| Error::msg("VAD model is not installed"))?;
        Self::load_files(&asr, &vad, pack)
    }

    pub fn load_files(asr: &std::path::Path, vad: &std::path::Path, pack: &str) -> Result<Engine> {
        let mut models = Models::load_file(asr, vad).map_err(|e| Error::msg(format!("cannot load model '{pack}': {e}")))?;
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
        models.set_threads(threads);
        Ok(Engine { models, pack: pack.to_string() })
    }

    pub fn pack(&self) -> &str {
        &self.pack
    }

    /// Language codes this pack can recognize.
    pub fn langs(&self) -> Vec<String> {
        self.models.langs().into_iter().map(String::from).collect()
    }

    /// Transcribe a whole recording. `pcm`: mono, 16 kHz, floats in [-1, 1]. `lang`: one code (e.g. "kn").
    pub fn transcribe(&self, pcm: &[f32], lang: &str) -> Result<Transcript> {
        let t0 = Instant::now();
        let mut t = Transcription::new(&self.models, lang, DEFAULT_BEAM).map_err(Error::Msg)?;
        let mut text = String::new();

        let drain = |t: &mut Transcription<'_>, text: &mut String| {
            while let Some(words) = t.next() {
                for w in words {
                    if !text.is_empty() && !w.join {
                        text.push(' ');
                    }
                    text.push_str(&w.text);
                }
            }
        };

        for chunk in pcm.chunks(SAMPLE_RATE as usize * 5) {
            t.push(chunk);
            drain(&mut t, &mut text);
        }
        t.finish();
        drain(&mut t, &mut text);
        drop(t);
        // the pass's scratch buffers are freed now; hand the pages back so the app shrinks to its idle size
        crate::mem::release_free_memory();

        Ok(Transcript {
            text: clean(&text),
            audio_secs: pcm.len() as f32 / SAMPLE_RATE as f32,
            elapsed_secs: t0.elapsed().as_secs_f32(),
        })
    }
}

/// tinyasr sometimes ends a sentence with a lone closing quote that was never opened (`...ಇದೆ.'`).
/// Remove trailing quote marks that have no partner, then trim.
pub fn clean(text: &str) -> String {
    let mut s = text.trim().to_string();
    loop {
        let last = match s.chars().last() {
            Some(c) if matches!(c, '\'' | '"' | '\u{201d}' | '\u{2019}') => c,
            _ => break,
        };
        let opener = match last {
            '\u{201d}' => '\u{201c}',
            '\u{2019}' => '\u{2018}',
            c => c,
        };
        let opens = s.chars().filter(|&c| c == opener).count();
        let closes = if opener == last { opens } else { s.chars().filter(|&c| c == last).count() };
        let balanced = if opener == last { opens % 2 == 0 } else { opens >= closes };
        if balanced {
            break;
        }
        s.pop();
        s = s.trim_end().to_string();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_unpaired_trailing_quotes_only() {
        assert_eq!(clean("ಇದೆ.'"), "ಇದೆ.");
        assert_eq!(clean("  hello \" "), "hello");
        assert_eq!(clean("she said 'hi'"), "she said 'hi'"); // balanced: kept
        assert_eq!(clean("\"quoted\""), "\"quoted\"");
        assert_eq!(clean("it's"), "it's");
        assert_eq!(clean(""), "");
    }

    #[test]
    fn engine_can_move_between_threads() {
        fn assert_send<T: Send>() {}
        assert_send::<Engine>();
    }
}
