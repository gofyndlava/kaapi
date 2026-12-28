use kaapi_core::{audio, models::ModelStore};
use tinyasr::{Models, Transcription, DEFAULT_BEAM};
fn main() {
    let mut a = std::env::args().skip(1);
    let wav = a.next().unwrap(); let lang = a.next().unwrap();
    let store = ModelStore::new(std::env::temp_dir().join("kaapi-ex")).with_search_dir("/tmp/tinyasr/models");
    let (p, v) = store.ensure("ta-te-kn-ml", &mut |_| {}).unwrap();
    let m = Models::load_file(&p, &v).unwrap();
    let mut r = hound::WavReader::open(wav).unwrap();
    let raw: Vec<f32> = r.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
    let pcm = audio::to_mono_16k(&raw, 1, 16000);
    let mut t = Transcription::new(&m, &lang, DEFAULT_BEAM).unwrap();
    t.push(&pcm); t.finish();
    while let Some(ws) = t.next() { for w in ws { println!("{:?} join={} {:.2}-{:.2}", w.text, w.join, w.start, w.end); } }
}
