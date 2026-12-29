//! Meetings: a call recorded as two tracks, "You" (your microphone) and "Them" (the call audio coming out of
//! your speakers), cut into utterances, transcribed, and saved as plain files you own.
//!
//! Everything here is platform independent and unit tested. Capturing the audio is the app's job
//! (`src-tauri/src/meeting_capture.rs`); this module takes 16 kHz mono samples per track and does the rest:
//!
//! * [`Segmenter`]    cuts a continuous stream into utterances at pauses (energy based, adaptive noise floor)
//! * [`LiveMeeting`]  feeds both tracks, hands out utterances to transcribe, collects the timed transcript
//! * [`Meeting`]      the saved result, renderable as Markdown (OKF style frontmatter), SRT and VTT
//! * [`MeetingStore`] one folder per meeting, listing, deletion and the retention sweep

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const RATE: u32 = 16_000;
const FRAME: usize = 320; // 20 ms at 16 kHz
const MARKER: &str = "meeting.json";

/// Which side of the call a piece of audio came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    /// Your microphone.
    You,
    /// Everyone else: the call audio your computer plays.
    Them,
}

impl Track {
    pub fn label(self) -> &'static str {
        match self {
            Track::You => "You",
            Track::Them => "Them",
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Segmenter
// ------------------------------------------------------------------------------------------------

/// Tuning for [`Segmenter`]. The defaults suit conversational speech.
#[derive(Debug, Clone, Copy)]
pub struct SegmenterConfig {
    /// Never treat anything quieter than this RMS as speech.
    pub min_rms: f32,
    /// Speech must be this many times louder than the running noise floor.
    pub snr: f32,
    /// Ignore bursts of "speech" shorter than this (coughs, clicks).
    pub min_speech_ms: u32,
    /// A pause this long ends an utterance.
    pub end_silence_ms: u32,
    /// Long monologues are split at this length so the transcript stays live.
    pub max_utterance_ms: u32,
    /// Audio kept before the first speech frame so the first syllable isn't clipped.
    pub preroll_ms: u32,
}

impl Default for SegmenterConfig {
    fn default() -> Self {
        SegmenterConfig { min_rms: 0.006, snr: 3.0, min_speech_ms: 300, end_silence_ms: 700, max_utterance_ms: 20_000, preroll_ms: 200 }
    }
}

/// One stretch of speech, ready to transcribe.
#[derive(Debug, Clone)]
pub struct Utterance {
    /// Position of `pcm[0]` on the track's timeline, in samples at 16 kHz.
    pub start_sample: u64,
    pub pcm: Vec<f32>,
}

impl Utterance {
    pub fn start_ms(&self) -> u64 {
        self.start_sample * 1000 / RATE as u64
    }
    pub fn end_ms(&self) -> u64 {
        (self.start_sample + self.pcm.len() as u64) * 1000 / RATE as u64
    }
}

/// Cuts a continuous 16 kHz mono stream into utterances at natural pauses.
///
/// Works frame by frame (20 ms). A frame is speech when its RMS clears both an absolute floor and a multiple
/// of the adaptive noise floor, which follows the quiet frames so a humming fan doesn't count as talking.
#[derive(Debug)]
pub struct Segmenter {
    cfg: SegmenterConfig,
    pending: Vec<f32>, // samples not yet forming a whole frame
    pos: u64,          // timeline position of the next frame
    noise: f32,
    preroll: Vec<f32>,
    utt: Option<Utterance>,
    speech_frames: usize,
    silent_run: usize,
}

impl Segmenter {
    pub fn new(cfg: SegmenterConfig) -> Self {
        Segmenter { cfg, pending: Vec::new(), pos: 0, noise: cfg.min_rms, preroll: Vec::new(), utt: None, speech_frames: 0, silent_run: 0 }
    }

    fn frames(ms: u32) -> usize {
        (ms as usize * RATE as usize / 1000).div_ceil(FRAME)
    }

    /// Current timeline position in milliseconds (audio seen so far).
    pub fn position_ms(&self) -> u64 {
        (self.pos + self.pending.len() as u64) * 1000 / RATE as u64
    }

    /// Feed more audio; returns any utterances that just ended.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Utterance> {
        let mut out = Vec::new();
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / FRAME * FRAME;
        let frames: Vec<f32> = self.pending.drain(..whole).collect();
        for frame in frames.chunks(FRAME) {
            if let Some(u) = self.frame(frame) {
                out.push(u);
            }
        }
        out
    }

    /// End of stream: returns the utterance in progress, if it has enough speech.
    pub fn flush(&mut self) -> Option<Utterance> {
        let rest = std::mem::take(&mut self.pending);
        if let Some(u) = self.utt.as_mut() {
            u.pcm.extend_from_slice(&rest);
        }
        self.pos += rest.len() as u64;
        self.finish_utterance()
    }

    fn frame(&mut self, f: &[f32]) -> Option<Utterance> {
        let rms = (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt();
        let threshold = self.cfg.min_rms.max(self.noise * self.cfg.snr);
        let speech = rms > threshold;
        let start = self.pos;
        self.pos += f.len() as u64;

        if !speech {
            // follow the noise floor quickly downwards, slowly upwards
            let k = if rms < self.noise { 0.2 } else { 0.02 };
            self.noise = (self.noise + k * (rms - self.noise)).max(1e-4);
        }

        match self.utt.as_mut() {
            None => {
                if speech {
                    let mut pcm = std::mem::take(&mut self.preroll);
                    let pre = pcm.len() as u64;
                    pcm.extend_from_slice(f);
                    self.utt = Some(Utterance { start_sample: start - pre, pcm });
                    self.speech_frames = 1;
                    self.silent_run = 0;
                } else {
                    self.preroll.extend_from_slice(f);
                    let keep = Self::frames(self.cfg.preroll_ms) * FRAME;
                    if self.preroll.len() > keep {
                        let cut = self.preroll.len() - keep;
                        self.preroll.drain(..cut);
                    }
                }
                None
            }
            Some(u) => {
                u.pcm.extend_from_slice(f);
                if speech {
                    self.speech_frames += 1;
                    self.silent_run = 0;
                } else {
                    self.silent_run += 1;
                }
                let too_long = u.pcm.len() >= self.cfg.max_utterance_ms as usize * RATE as usize / 1000;
                if self.silent_run >= Self::frames(self.cfg.end_silence_ms) || too_long {
                    self.finish_utterance()
                } else {
                    None
                }
            }
        }
    }

    fn finish_utterance(&mut self) -> Option<Utterance> {
        let mut u = self.utt.take()?;
        let speech = self.speech_frames;
        // trim the trailing pause, keeping a little tail
        let tail_keep = Self::frames(self.cfg.preroll_ms);
        let trim = self.silent_run.saturating_sub(tail_keep) * FRAME;
        let new_len = u.pcm.len().saturating_sub(trim);
        u.pcm.truncate(new_len);
        self.speech_frames = 0;
        self.silent_run = 0;
        (speech >= Self::frames(self.cfg.min_speech_ms)).then_some(u)
    }
}

impl Default for Segmenter {
    fn default() -> Self {
        Segmenter::new(SegmenterConfig::default())
    }
}

// ------------------------------------------------------------------------------------------------
// Meeting data
// ------------------------------------------------------------------------------------------------

/// One line of the transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub track: Track,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Everything about a meeting except the transcript lines; enough to list meetings quickly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeetingMeta {
    /// Stable id, also the folder name: `2026-12-28 1530 Weekly sync`.
    pub id: String,
    pub title: String,
    /// Language code the meeting was transcribed in, e.g. `kn`.
    pub lang: String,
    /// Unix seconds when recording started.
    pub started_at: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Kaapi version that wrote the file.
    #[serde(default)]
    pub app_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub meta: MeetingMeta,
    pub segments: Vec<Segment>,
}

impl Meeting {
    pub fn new(title: &str, lang: &str, started_at: u64) -> Meeting {
        let title = if title.trim().is_empty() { default_title(started_at) } else { title.trim().to_string() };
        Meeting {
            meta: MeetingMeta {
                id: meeting_id(started_at, &title),
                title,
                lang: lang.to_string(),
                started_at,
                duration_ms: 0,
                tags: Vec::new(),
                app_version: env!("CARGO_PKG_VERSION").to_string(),
            },
            segments: Vec::new(),
        }
    }

    /// Add a transcribed utterance; keeps the transcript in time order across both tracks.
    pub fn add(&mut self, seg: Segment) {
        if seg.text.trim().is_empty() {
            return;
        }
        let at = self.segments.partition_point(|s| (s.start_ms, s.track as u8) <= (seg.start_ms, seg.track as u8));
        self.meta.duration_ms = self.meta.duration_ms.max(seg.end_ms);
        self.segments.insert(at, seg);
    }

    pub fn word_count(&self) -> usize {
        self.segments.iter().map(|s| s.text.split_whitespace().count()).sum()
    }

    /// Markdown with OKF style frontmatter (type, title, description, tags, generated) and a readable transcript.
    pub fn to_markdown(&self) -> String {
        let m = &self.meta;
        let lang = crate::lang::find(&m.lang).map(|l| format!("{} ({})", l.name, l.native)).unwrap_or_else(|| m.lang.clone());
        let mut s = String::new();
        s.push_str("---\n");
        s.push_str("type: Meeting\n");
        s.push_str(&format!("title: {}\n", yaml_str(&m.title)));
        s.push_str(&format!(
            "description: {}\n",
            yaml_str(&format!("{} minute meeting transcribed in {} by Kaapi.", minutes(m.duration_ms), lang))
        ));
        let mut tags = vec!["meeting".to_string(), m.lang.clone()];
        tags.extend(m.tags.iter().cloned());
        s.push_str(&format!("tags: [{}]\n", tags.iter().map(|t| yaml_str(t)).collect::<Vec<_>>().join(", ")));
        s.push_str(&format!("generated: {{ by: kaapi/{}, at: {} }}\n", m.app_version, iso8601(m.started_at + m.duration_ms / 1000)));
        s.push_str(&format!("x-kaapi-id: {}\n", yaml_str(&m.id)));
        s.push_str(&format!("x-kaapi-language: {}\n", m.lang));
        s.push_str(&format!("x-kaapi-started: {}\n", iso8601(m.started_at)));
        s.push_str(&format!("x-kaapi-duration-seconds: {}\n", m.duration_ms / 1000));
        s.push_str("---\n\n");
        s.push_str(&format!("# {}\n\n", m.title));
        s.push_str(&format!("{} · {} · {} words\n\n", human_date(m.started_at), clock(m.duration_ms), self.word_count()));
        s.push_str("# Transcript\n\n");
        if self.segments.is_empty() {
            s.push_str("_Nothing was transcribed._\n");
        }
        let mut last: Option<Track> = None;
        for seg in &self.segments {
            if last == Some(seg.track) {
                s.push_str(&format!("{}\n\n", seg.text.trim()));
            } else {
                s.push_str(&format!("**{}** · {}  \n{}\n\n", seg.track.label(), clock(seg.start_ms), seg.text.trim()));
            }
            last = Some(seg.track);
        }
        s
    }

    pub fn to_srt(&self) -> String {
        let mut s = String::new();
        for (i, seg) in self.segments.iter().enumerate() {
            s.push_str(&format!(
                "{}\n{} --> {}\n{}: {}\n\n",
                i + 1,
                subtitle_time(seg.start_ms, ','),
                subtitle_time(seg.end_ms.max(seg.start_ms + 500), ','),
                seg.track.label(),
                seg.text.trim()
            ));
        }
        s
    }

    pub fn to_vtt(&self) -> String {
        let mut s = String::from("WEBVTT\n\n");
        for seg in &self.segments {
            s.push_str(&format!(
                "{} --> {}\n<v {}>{}\n\n",
                subtitle_time(seg.start_ms, '.'),
                subtitle_time(seg.end_ms.max(seg.start_ms + 500), '.'),
                seg.track.label(),
                seg.text.trim()
            ));
        }
        s
    }
}

// ------------------------------------------------------------------------------------------------
// Live meeting: both tracks in, utterances out, transcript collected
// ------------------------------------------------------------------------------------------------

/// Glue between capture and transcription. The app feeds audio per track; [`LiveMeeting::feed`] returns
/// utterances to transcribe; the app calls [`LiveMeeting::add_text`] with the result.
pub struct LiveMeeting {
    pub meeting: Meeting,
    you: Segmenter,
    them: Segmenter,
    mic_muted: bool,
}

impl LiveMeeting {
    pub fn new(title: &str, lang: &str, started_at: u64) -> Self {
        LiveMeeting { meeting: Meeting::new(title, lang, started_at), you: Segmenter::default(), them: Segmenter::default(), mic_muted: false }
    }

    /// While muted, your microphone track still advances in time but is treated as silence.
    pub fn set_mic_muted(&mut self, muted: bool) {
        self.mic_muted = muted;
    }

    pub fn mic_muted(&self) -> bool {
        self.mic_muted
    }

    fn seg(&mut self, track: Track) -> &mut Segmenter {
        match track {
            Track::You => &mut self.you,
            Track::Them => &mut self.them,
        }
    }

    /// Feed 16 kHz mono audio for one track.
    pub fn feed(&mut self, track: Track, pcm: &[f32]) -> Vec<(Track, Utterance)> {
        let muted = track == Track::You && self.mic_muted;
        let out = if muted { self.seg(track).push(&vec![0.0; pcm.len()]) } else { self.seg(track).push(pcm) };
        let pos = self.you.position_ms().max(self.them.position_ms());
        self.meeting.meta.duration_ms = self.meeting.meta.duration_ms.max(pos);
        out.into_iter().map(|u| (track, u)).collect()
    }

    /// Stop: returns the utterances still in progress on both tracks.
    pub fn finish(&mut self) -> Vec<(Track, Utterance)> {
        let mut out = Vec::new();
        for t in [Track::You, Track::Them] {
            if let Some(u) = self.seg(t).flush() {
                out.push((t, u));
            }
        }
        out
    }

    /// Record the transcription of an utterance. Returns the new segment if it had any text.
    pub fn add_text(&mut self, track: Track, utt: &Utterance, text: &str) -> Option<Segment> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let seg = Segment { track, start_ms: utt.start_ms(), end_ms: utt.end_ms(), text: text.to_string() };
        self.meeting.add(seg.clone());
        Some(seg)
    }
}

// ------------------------------------------------------------------------------------------------
// Storage and retention
// ------------------------------------------------------------------------------------------------

/// How long meetings are kept before the retention sweep removes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Retention {
    Day,
    Week,
    Month,
    #[default]
    Forever,
}

impl Retention {
    pub fn seconds(self) -> Option<u64> {
        match self {
            Retention::Day => Some(86_400),
            Retention::Week => Some(7 * 86_400),
            Retention::Month => Some(30 * 86_400),
            Retention::Forever => None,
        }
    }
}

/// One folder per meeting under `root`, each holding `meeting.json` (the source of truth), `meeting.md`,
/// `meeting.srt` and `meeting.vtt`. No audio is stored.
#[derive(Debug, Clone)]
pub struct MeetingStore {
    root: PathBuf,
}

impl MeetingStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        MeetingStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dir_of(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    /// Write all files for a meeting (atomically per file). Returns the meeting folder.
    pub fn save(&self, m: &Meeting) -> Result<PathBuf> {
        if m.meta.id.contains(['/', '\\']) || m.meta.id.starts_with('.') || m.meta.id.is_empty() {
            return Err(Error::msg("invalid meeting id"));
        }
        let dir = self.dir_of(&m.meta.id);
        fs::create_dir_all(&dir)?;
        write_atomic(&dir.join(MARKER), serde_json::to_string_pretty(m)?.as_bytes())?;
        write_atomic(&dir.join("meeting.md"), m.to_markdown().as_bytes())?;
        write_atomic(&dir.join("meeting.srt"), m.to_srt().as_bytes())?;
        write_atomic(&dir.join("meeting.vtt"), m.to_vtt().as_bytes())?;
        Ok(dir)
    }

    pub fn load(&self, id: &str) -> Result<Meeting> {
        let p = self.dir_of(id).join(MARKER);
        Ok(serde_json::from_slice(&fs::read(p)?)?)
    }

    /// All meetings, newest first. Folders without a readable `meeting.json` are ignored.
    pub fn list(&self) -> Vec<MeetingMeta> {
        let mut out: Vec<MeetingMeta> = fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| fs::read(e.path().join(MARKER)).ok())
            .filter_map(|b| serde_json::from_slice::<Meeting>(&b).ok())
            .map(|m| m.meta)
            .collect();
        out.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        out
    }

    /// Delete one meeting folder. Only folders Kaapi wrote (they contain `meeting.json`) are touched.
    /// Give a meeting a new title (its folder and id stay, so links to it keep working). The Markdown,
    /// SRT and VTT files are rewritten with the new title.
    pub fn rename(&self, id: &str, title: &str) -> Result<Meeting> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::msg("A meeting needs a title"));
        }
        let mut m = self.load(id)?;
        m.meta.title = title.to_string();
        self.save(&m)?;
        Ok(m)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.dir_of(id);
        if id.contains(['/', '\\']) || id.starts_with('.') || !dir.join(MARKER).is_file() {
            return Err(Error::msg("not a Kaapi meeting folder"));
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    /// Remove meetings older than the retention period. Returns the ids removed.
    pub fn expire(&self, retention: Retention, now: u64) -> Vec<String> {
        let Some(max_age) = retention.seconds() else { return Vec::new() };
        self.list()
            .into_iter()
            .filter(|m| now.saturating_sub(m.started_at + m.duration_ms / 1000) > max_age)
            .filter(|m| self.delete(&m.id).is_ok())
            .map(|m| m.id)
            .collect()
    }
}

// ------------------------------------------------------------------------------------------------
// helpers
// ------------------------------------------------------------------------------------------------

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// `[hh:]mm:ss`
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn minutes(ms: u64) -> u64 {
    (ms + 30_000) / 60_000
}

fn subtitle_time(ms: u64, sep: char) -> String {
    format!("{:02}:{:02}:{:02}{sep}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn yaml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Civil date from Unix seconds (UTC). Avoids a date-time dependency.
fn civil(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d, (rem / 3600) as u32, (rem / 60 % 60) as u32, (rem % 60) as u32)
}

pub fn iso8601(secs: u64) -> String {
    let (y, mo, d, h, mi, s) = civil(secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn human_date(secs: u64) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (y, mo, d, h, mi, _) = civil(secs);
    format!("{d} {} {y}, {h:02}:{mi:02} UTC", M[mo as usize - 1])
}

fn default_title(started_at: u64) -> String {
    let (_, _, _, h, _, _) = civil(started_at);
    let part = match h {
        0..=11 => "Morning",
        12..=16 => "Afternoon",
        _ => "Evening",
    };
    format!("{part} meeting")
}

/// Folder-safe id: `YYYY-MM-DD HHMM <title>`.
pub fn meeting_id(started_at: u64, title: &str) -> String {
    let (y, mo, d, h, mi, _) = civil(started_at);
    let clean: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let clean: String = clean.chars().take(60).collect();
    format!("{y:04}-{mo:02}-{d:02} {h:02}{mi:02} {}", if clean.is_empty() { "Meeting" } else { clean.trim() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u32, amp: f32) -> Vec<f32> {
        (0..ms as usize * 16).map(|i| amp * (i as f32 * 0.2).sin()).collect()
    }
    fn silence(ms: u32) -> Vec<f32> {
        vec![0.0; ms as usize * 16]
    }
    fn noise(ms: u32, amp: f32) -> Vec<f32> {
        let mut x: u32 = 12345;
        (0..ms as usize * 16)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                amp * ((x as f32 / u32::MAX as f32) * 2.0 - 1.0)
            })
            .collect()
    }

    #[test]
    fn segmenter_cuts_at_pauses_with_timestamps() {
        let mut s = Segmenter::default();
        let mut audio = silence(1000);
        audio.extend(tone(1500, 0.3));
        audio.extend(silence(1000));
        audio.extend(tone(800, 0.3));
        audio.extend(silence(1000));
        let mut utts = Vec::new();
        for chunk in audio.chunks(1234) {
            utts.extend(s.push(chunk));
        }
        utts.extend(s.flush());
        assert_eq!(utts.len(), 2, "two utterances");
        assert!((utts[0].start_ms() as i64 - 800).abs() <= 40, "first starts ~200ms before speech: {}", utts[0].start_ms());
        assert!(utts[0].end_ms() > 2500 && utts[0].end_ms() < 2800, "first ends after a short tail: {}", utts[0].end_ms());
        assert!((utts[1].start_ms() as i64 - 3300).abs() <= 40, "second start: {}", utts[1].start_ms());
    }

    #[test]
    fn segmenter_ignores_clicks_and_steady_noise() {
        let mut s = Segmenter::default();
        let mut audio = noise(3000, 0.02); // fan hum, louder than min_rms
        audio.extend(tone(60, 0.5)); // click
        audio.extend(noise(2000, 0.02));
        let mut utts = s.push(&audio);
        utts.extend(s.flush());
        assert!(utts.is_empty(), "no speech found, got {}", utts.len());
    }

    #[test]
    fn segmenter_splits_long_monologues() {
        let mut s = Segmenter::new(SegmenterConfig { max_utterance_ms: 5000, ..Default::default() });
        let mut utts = s.push(&tone(12_000, 0.3));
        utts.extend(s.flush());
        assert_eq!(utts.len(), 3);
        assert!(utts.iter().all(|u| u.pcm.len() <= 5000 * 16 + FRAME));
        // contiguous timeline
        assert_eq!(utts[1].start_sample, utts[0].start_sample + utts[0].pcm.len() as u64);
    }

    #[test]
    fn segmenter_flush_returns_unfinished_speech() {
        let mut s = Segmenter::default();
        let mut a = silence(500);
        a.extend(tone(1000, 0.3));
        assert!(s.push(&a).is_empty());
        let u = s.flush().expect("speech in progress");
        assert!(u.pcm.len() >= 1000 * 16);
    }

    #[test]
    fn live_meeting_orders_both_tracks_and_mutes() {
        let mut lm = LiveMeeting::new("Weekly sync", "kn", 1_766_930_000);
        let mut you = tone(1000, 0.3);
        you.extend(silence(4000));
        let mut them = silence(2000);
        them.extend(tone(1000, 0.3));
        them.extend(silence(2000));
        let mut got = Vec::new();
        for (a, b) in you.chunks(1600).zip(them.chunks(1600)) {
            got.extend(lm.feed(Track::You, a));
            got.extend(lm.feed(Track::Them, b));
        }
        got.extend(lm.finish());
        assert_eq!(got.len(), 2);
        for (t, u) in &got {
            lm.add_text(*t, u, if *t == Track::You { "ನಮಸ್ಕಾರ" } else { "ನಮಸ್ತೆ" });
        }
        let segs = &lm.meeting.segments;
        assert_eq!(segs[0].track, Track::You);
        assert_eq!(segs[1].track, Track::Them);
        assert!(segs[0].start_ms < segs[1].start_ms);
        assert!(lm.meeting.meta.duration_ms >= 5000);

        // muted mic produces nothing but keeps time
        lm.set_mic_muted(true);
        let before = lm.meeting.meta.duration_ms;
        let mut out = lm.feed(Track::You, &tone(1500, 0.3));
        out.extend(lm.feed(Track::You, &silence(1000)));
        assert!(out.is_empty());
        assert!(lm.you.position_ms() > 0 && lm.meeting.meta.duration_ms >= before);
        assert!(lm.add_text(Track::You, &got[0].1, "   ").is_none());
    }

    fn sample_meeting() -> Meeting {
        let mut m = Meeting::new("Design review: \"v2\"", "kn", 1_766_930_400); // 2025-12-28 14:00:00 UTC
        m.add(Segment { track: Track::Them, start_ms: 4_000, end_ms: 6_500, text: "ಸರಿ, ಮುಂದುವರಿಸೋಣ".into() });
        m.add(Segment { track: Track::You, start_ms: 1_000, end_ms: 3_000, text: "ನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ".into() });
        m.add(Segment { track: Track::You, start_ms: 7_000, end_ms: 8_000, text: "ಧನ್ಯವಾದ".into() });
        m.add(Segment { track: Track::You, start_ms: 9_000, end_ms: 9_100, text: "  ".into() });
        m
    }

    #[test]
    fn meeting_keeps_time_order_and_renders() {
        let m = sample_meeting();
        assert_eq!(m.segments.len(), 3);
        assert_eq!(m.segments[0].text, "ನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ");
        assert_eq!(m.meta.duration_ms, 8_000);
        assert_eq!(m.meta.id, "2025-12-28 1400 Design review v2");

        let md = m.to_markdown();
        assert!(md.starts_with("---\ntype: Meeting\ntitle: \"Design review: \\\"v2\\\"\"\n"), "{md}");
        assert!(md.contains("generated: { by: kaapi/"));
        assert!(md.contains("x-kaapi-language: kn"));
        assert!(md.contains("Kannada (ಕನ್ನಡ)"));
        assert!(md.contains("**You** · 00:01  \nನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ"));
        assert!(md.contains("**Them** · 00:04  \nಸರಿ, ಮುಂದುವರಿಸೋಣ"));
        assert!(md.contains("28 Dec 2025, 14:00 UTC"));

        let srt = m.to_srt();
        assert!(srt.starts_with("1\n00:00:01,000 --> 00:00:03,000\nYou: ನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ\n\n2\n"));
        let vtt = m.to_vtt();
        assert!(vtt.starts_with("WEBVTT\n\n00:00:01.000 --> 00:00:03.000\n<v You>ನಮಸ್ಕಾರ"));
    }

    #[test]
    fn dates_and_clock() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(1_709_208_000), "2024-02-29T12:00:00Z");
        assert_eq!(clock(65_000), "01:05");
        assert_eq!(clock(3_725_000), "1:02:05");
        assert_eq!(meeting_id(0, "  ///  "), "1970-01-01 0000 Meeting");
        assert_eq!(Meeting::new("", "te", 1_766_930_400).meta.title, "Afternoon meeting");
    }

    #[test]
    fn store_saves_lists_deletes_and_expires() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let a = sample_meeting();
        let mut b = Meeting::new("Standup", "te", a.meta.started_at + 86_400 * 10);
        b.add(Segment { track: Track::You, start_ms: 0, end_ms: 1000, text: "హలో".into() });
        let dir = store.save(&a).unwrap();
        store.save(&b).unwrap();
        for f in ["meeting.json", "meeting.md", "meeting.srt", "meeting.vtt"] {
            assert!(dir.join(f).is_file(), "{f}");
        }
        // a stray folder the user made is never touched
        fs::create_dir_all(tmp.path().join("My notes")).unwrap();

        let list = store.list();
        assert_eq!(list.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["Standup", "Design review: \"v2\""]);
        assert_eq!(store.load(&a.meta.id).unwrap(), a);

        let now = b.meta.started_at + 3 * 86_400;
        assert!(store.expire(Retention::Forever, now).is_empty());
        assert_eq!(store.expire(Retention::Week, now), vec![a.meta.id.clone()]);
        assert_eq!(store.list().len(), 1);
        assert!(tmp.path().join("My notes").is_dir());

        assert!(store.delete("My notes").is_err());
        assert!(store.delete("../x").is_err());
        store.delete(&b.meta.id).unwrap();
        assert!(store.list().is_empty());
    }
}
