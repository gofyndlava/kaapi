//! End-to-end speech test with REAL model files and REAL Kannada / Telugu / Tamil speech.
//!
//!   KAAPI_TEST_MODELS=/path/to/tinyasr/models KAAPI_TEST_SAMPLES=/path/to/wavs \
//!       cargo test -p kaapi-core --release --test e2e -- --nocapture
//!
//! Without those folders the tests print a notice and pass (so plain `cargo test` works anywhere).
//! Expected phrases are the text the TTS voices were given (see tests/README in the repo).

use kaapi_core::{audio, lang, models::ModelStore, Engine};
use std::path::PathBuf;

fn env_dir(name: &str, default: &str) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var(name).unwrap_or_else(|_| default.to_string()));
    p.is_dir().then_some(p)
}

fn read_wav(path: &std::path::Path) -> Vec<f32> {
    let mut r = hound::WavReader::open(path).unwrap();
    let spec = r.spec();
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => r.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect(),
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
    };
    audio::to_mono_16k(&raw, spec.channels, spec.sample_rate)
}

/// Character error rate via edit distance over Unicode scalar values (spaces and punctuation ignored).
fn cer(reference: &str, hyp: &str) -> f64 {
    let norm = |s: &str| -> Vec<char> { s.chars().filter(|c| c.is_alphanumeric() || (*c as u32) > 0x7f && !c.is_whitespace()).collect() };
    let (a, b) = (norm(reference), norm(hyp));
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()] as f64 / a.len().max(1) as f64
}

fn in_script(text: &str, lo: u32, hi: u32) -> bool {
    text.chars().any(|c| (lo..=hi).contains(&(c as u32)))
}

#[test]
fn pack_knows_all_south_indian_codes() {
    let Some(models) = env_dir("KAAPI_TEST_MODELS", "/tmp/tinyasr/models") else {
        eprintln!("SKIP: no models folder");
        return;
    };
    let store = ModelStore::new(tempfile::tempdir().unwrap().keep()).with_search_dir(&models);
    for pack in lang::packs() {
        if !models.join(format!("{pack}.tzf.gz")).is_file() {
            eprintln!("SKIP pack {pack}: not present");
            continue;
        }
        let (a, v) = store.ensure(pack, &mut |_| {}).unwrap();
        let engine = Engine::load_files(&a, &v, pack).unwrap();
        let codes = engine.langs();
        eprintln!("pack {pack}: {codes:?}");
        for l in lang::LANGUAGES.iter().filter(|l| l.pack == pack) {
            assert!(
                codes.iter().any(|c| c.eq_ignore_ascii_case(l.code) || c.to_lowercase().starts_with(&format!("{}-", l.code))),
                "language {} ({}) is not in pack {pack}: {codes:?}",
                l.name,
                l.code
            );
        }
    }
}

#[test]
fn transcribes_real_kannada_telugu_tamil_speech() {
    let (Some(models), Some(samples)) = (env_dir("KAAPI_TEST_MODELS", "/tmp/tinyasr/models"), env_dir("KAAPI_TEST_SAMPLES", "/tmp/samples")) else {
        eprintln!("SKIP: set KAAPI_TEST_MODELS and KAAPI_TEST_SAMPLES");
        return;
    };
    let store = ModelStore::new(tempfile::tempdir().unwrap().keep()).with_search_dir(&models);
    let (a, v) = store.ensure("ta-te-kn-ml", &mut |_| {}).unwrap();
    let engine = Engine::load_files(&a, &v, "ta-te-kn-ml").unwrap();

    let cases = [
        ("kn", "ನಮಸ್ಕಾರ, ಇದು ಒಂದು ಪರೀಕ್ಷೆ. ನಾಳೆ ಬೆಳಿಗ್ಗೆ ಸಭೆ ಇದೆ.", 0x0C80, 0x0CFF),
        ("te", "నమస్కారం, ఇది ఒక పరీక్ష. రేపు ఉదయం సమావేశం ఉంది.", 0x0C00, 0x0C7F),
        ("ta", "வணக்கம், இது ஒரு சோதனை. நாளை காலை கூட்டம் உள்ளது.", 0x0B80, 0x0BFF),
    ];
    let mut worst: f64 = 0.0;
    for (code, expected, lo, hi) in cases {
        let wav = samples.join(format!("{code}.wav"));
        if !wav.is_file() {
            eprintln!("SKIP {code}: {} missing", wav.display());
            continue;
        }
        let pcm = read_wav(&wav);
        let t = engine.transcribe(&pcm, code).unwrap();
        let rate = cer(expected, &t.text);
        eprintln!("[{code}] {:.1}s audio in {:.2}s\n  expected: {expected}\n  heard:    {}\n  CER: {:.0}%", t.audio_secs, t.elapsed_secs, t.text, rate * 100.0);
        assert!(!t.text.is_empty(), "{code}: empty transcript");
        assert!(in_script(&t.text, lo, hi), "{code}: output is not in the right script: {}", t.text);
        worst = worst.max(rate);
    }
    assert!(worst < 0.6, "character error rate too high: {worst}");
}

#[test]
fn wrong_language_code_is_a_clean_error() {
    let Some(models) = env_dir("KAAPI_TEST_MODELS", "/tmp/tinyasr/models") else {
        eprintln!("SKIP: no models folder");
        return;
    };
    let store = ModelStore::new(tempfile::tempdir().unwrap().keep()).with_search_dir(&models);
    let (a, v) = store.ensure("ta-te-kn-ml", &mut |_| {}).unwrap();
    let engine = Engine::load_files(&a, &v, "ta-te-kn-ml").unwrap();
    let err = engine.transcribe(&vec![0.0; 16000], "hi").unwrap_err().to_string();
    assert!(err.contains("does not have the language"), "{err}");
    // silence → empty text, no panic
    assert_eq!(engine.transcribe(&vec![0.0; 16000 * 2], "kn").unwrap().text, "");
}

/// A two-person "call" in Kannada: you speak first, then the other side answers over the call audio.
/// Runs the full meetings pipeline: chunked live feed → segmenter → tinyasr → timed transcript → files on disk.
#[test]
fn meeting_two_tracks_real_kannada_speech() {
    use kaapi_core::meeting::{LiveMeeting, MeetingStore, Track};
    let (Some(models), Some(samples)) = (env_dir("KAAPI_TEST_MODELS", "/tmp/tinyasr/models"), env_dir("KAAPI_TEST_SAMPLES", "/tmp/samples")) else {
        eprintln!("SKIP: set KAAPI_TEST_MODELS and KAAPI_TEST_SAMPLES");
        return;
    };
    let wav = samples.join("kn.wav");
    if !wav.is_file() {
        eprintln!("SKIP: kn.wav missing");
        return;
    }
    let store = ModelStore::new(tempfile::tempdir().unwrap().keep()).with_search_dir(&models);
    let (a, v) = store.ensure("ta-te-kn-ml", &mut |_| {}).unwrap();
    let engine = Engine::load_files(&a, &v, "ta-te-kn-ml").unwrap();
    let expected = "ನಮಸ್ಕಾರ, ಇದು ಒಂದು ಪರೀಕ್ಷೆ. ನಾಳೆ ಬೆಳಿಗ್ಗೆ ಸಭೆ ಇದೆ.";

    // build the two tracks with a little room noise, then the other side answers after you finish
    let speech = read_wav(&wav);
    let gap = vec![0.0f32; 16_000];
    let mut you: Vec<f32> = [gap.clone(), speech.clone(), gap.clone(), vec![0.0; speech.len()], gap.clone()].concat();
    let mut them: Vec<f32> = [gap.clone(), vec![0.0; speech.len()], gap.clone(), speech.clone(), gap.clone()].concat();
    let mut x: u32 = 7;
    for s in you.iter_mut().chain(them.iter_mut()) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *s += 0.002 * ((x as f32 / u32::MAX as f32) * 2.0 - 1.0);
    }

    let mut live = LiveMeeting::new("Kannada test call", "kn", 1_766_930_400);
    let mut pending = Vec::new();
    for (ya, ta) in you.chunks(1_600).zip(them.chunks(1_600)) {
        pending.extend(live.feed(Track::You, ya));
        pending.extend(live.feed(Track::Them, ta));
    }
    pending.extend(live.finish());
    for (track, utt) in &pending {
        let t = engine.transcribe(&utt.pcm, "kn").unwrap();
        live.add_text(*track, utt, &t.text);
    }
    let m = &live.meeting;
    let side = |t: Track| m.segments.iter().filter(|s| s.track == t).map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
    let (you_text, them_text) = (side(Track::You), side(Track::Them));
    eprintln!("utterances: {}\n  You:  {you_text}\n  Them: {them_text}", pending.len());
    for line in &m.segments {
        eprintln!("  [{:>6} ms] {:>4}: {}", line.start_ms, line.track.label(), line.text);
    }
    assert!(cer(expected, &you_text) < 0.6, "You track: {you_text}");
    assert!(cer(expected, &them_text) < 0.6, "Them track: {them_text}");
    let first_you = m.segments.iter().find(|s| s.track == Track::You).unwrap();
    let first_them = m.segments.iter().find(|s| s.track == Track::Them).unwrap();
    assert!(first_you.start_ms < first_them.start_ms, "transcript is in time order");
    assert!((first_you.start_ms as i64 - 1000).abs() < 400, "you start near 1 s: {}", first_you.start_ms);

    let dir = tempfile::tempdir().unwrap();
    let saved = MeetingStore::new(dir.path()).save(m).unwrap();
    let md = std::fs::read_to_string(saved.join("meeting.md")).unwrap();
    assert!(md.starts_with("---\ntype: Meeting\n") && md.contains("**Them**") && in_script(&md, 0x0C80, 0x0CFF));
}
