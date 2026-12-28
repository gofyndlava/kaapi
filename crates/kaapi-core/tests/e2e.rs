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
