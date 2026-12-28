//! Microphone audio → what tinyasr wants (mono, 16 kHz, f32 in [-1, 1]).

use std::f64::consts::PI;

pub const TARGET_RATE: u32 = 16_000;

/// Average interleaved channels into mono.
pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels.max(1) as usize;
    if ch == 1 {
        return interleaved.to_vec();
    }
    interleaved.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect()
}

/// Windowed-sinc filter for one conversion `from` → `to`.
///
/// Output sample `i` sits at input position `i * from / to`. That position's fractional part takes only
/// `to / gcd(from, to)` different values (one for 48 → 16 kHz, 160 for 44.1 → 16 kHz), so the filter weights are
/// computed once per phase and then only multiplied: no `sin` / `cos` per sample in the audio thread.
#[derive(Debug, Clone)]
struct Kernel {
    from: u64,
    to: u64,
    half: i64,           // window half-width in input samples
    phases: u64,         // distinct fractional positions
    taps: usize,         // 2 * half + 1 weights per phase
    table: Vec<f32>,     // phases * taps weights; empty = compute directly (odd rates)
}

const MAX_TABLE: u64 = 4096; // phases; above this (exotic rates) weights are computed on the fly

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Kernel {
    fn new(from: u32, to: u32) -> Kernel {
        let (from, to) = (from.max(1) as u64, to.max(1) as u64);
        let cutoff = (to as f64 / from as f64).min(1.0) * 0.97;
        let half = (12.0 / cutoff).ceil() as i64;
        let phases = to / gcd(from, to);
        let taps = 2 * half as usize + 1;
        let mut k = Kernel { from, to, half, phases, taps, table: Vec::new() };
        if phases <= MAX_TABLE {
            let mut table = Vec::with_capacity(phases as usize * taps);
            for p in 0..phases {
                let frac = p as f64 / phases as f64;
                for t in 0..taps {
                    table.push(k.weight(t as f64 - half as f64 - frac) as f32);
                }
            }
            k.table = table;
        }
        k
    }

    fn cutoff(&self) -> f64 {
        (self.to as f64 / self.from as f64).min(1.0) * 0.97
    }

    /// Weight of an input sample `x` samples away from the output position (0 outside the window).
    fn weight(&self, x: f64) -> f64 {
        let half = self.half as f64;
        if x.abs() > half {
            return 0.0;
        }
        let c = self.cutoff();
        let arg = PI * c * x;
        let sinc = if arg.abs() < 1e-12 { 1.0 } else { arg.sin() / arg };
        c * sinc * 0.5 * (1.0 + (PI * x / half).cos())
    }

    /// Input index of the first tap and the phase of output sample `i`.
    fn position(&self, i: u64) -> (i64, u64) {
        let num = i * self.from; // exact: no floating-point drift on long recordings
        let base = (num / self.to) as i64;
        let phase = (num % self.to) * self.phases / self.to;
        (base - self.half, phase)
    }

    /// Output sample `i` from the input samples `[buf_start, end)`, held in `buf`. Taps outside are skipped and
    /// the rest renormalised, so the DC gain stays exactly 1 at the edges.
    fn sample(&self, i: u64, buf: &[f32], buf_start: u64, end: u64) -> f32 {
        let (first, phase) = self.position(i);
        let lo = first.max(buf_start as i64);
        let hi = (first + self.taps as i64 - 1).min(end as i64 - 1);
        let (mut acc, mut norm) = (0.0f32, 0.0f32);
        if self.table.is_empty() {
            let center = i as f64 * self.from as f64 / self.to as f64;
            for j in lo..=hi {
                let w = self.weight(j as f64 - center) as f32;
                acc += buf[(j - buf_start as i64) as usize] * w;
                norm += w;
            }
        } else {
            let row = &self.table[phase as usize * self.taps..][..self.taps];
            for j in lo..=hi {
                let w = row[(j - first) as usize];
                acc += buf[(j - buf_start as i64) as usize] * w;
                norm += w;
            }
        }
        if norm.abs() > 1e-9 {
            acc / norm
        } else {
            0.0
        }
    }

    /// Number of output samples for `n` input samples.
    fn out_len(&self, n: u64) -> u64 {
        n * self.to / self.from
    }

    /// Last input index output sample `i` reads (exclusive end of its window).
    fn needs(&self, i: u64) -> u64 {
        let (first, _) = self.position(i);
        (first + self.taps as i64).max(0) as u64
    }
}

/// Band-limited (windowed-sinc) resampler. Low-passes below the lower of the two Nyquist rates, so
/// downsampling 44.1/48 kHz microphone audio to 16 kHz does not alias.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() || from == 0 || to == 0 {
        return input.to_vec();
    }
    let k = Kernel::new(from, to);
    let end = input.len() as u64;
    (0..k.out_len(end)).map(|i| k.sample(i, input, 0, end)).collect()
}

/// The same windowed-sinc resampler for live streams: feed blocks of any size, get output as soon as the
/// filter window is complete. The concatenated output equals [`resample`] on the whole signal. Memory stays at
/// one filter window, however long the stream runs.
#[derive(Debug, Clone)]
pub struct StreamResampler {
    passthrough: bool,
    k: Kernel,
    buf: Vec<f32>,
    buf_start: u64, // global index of buf[0]
    next_out: u64,
}

impl StreamResampler {
    pub fn new(from: u32, to: u32) -> Self {
        StreamResampler { passthrough: from == to || from == 0 || to == 0, k: Kernel::new(from, to), buf: Vec::new(), buf_start: 0, next_out: 0 }
    }

    /// Feed a block; appends every output sample whose filter window is now complete to `out`.
    pub fn process_into(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        let end = self.buf_start + self.buf.len() as u64;
        while self.k.needs(self.next_out) <= end {
            out.push(self.k.sample(self.next_out, &self.buf, self.buf_start, end));
            self.next_out += 1;
        }
        // drop input no future output can reach
        let (first, _) = self.k.position(self.next_out);
        let keep_from = (first.max(0) as u64).max(self.buf_start);
        let drop = ((keep_from - self.buf_start) as usize).min(self.buf.len());
        self.buf.drain(..drop);
        self.buf_start += drop as u64;
    }

    /// Feed a block; returns every output sample whose filter window is now complete.
    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        self.process_into(input, &mut out);
        out
    }

    /// End of stream: the remaining samples, with the window clipped at the end like [`resample`].
    pub fn flush(&mut self) -> Vec<f32> {
        if self.passthrough {
            return Vec::new();
        }
        let end = self.buf_start + self.buf.len() as u64;
        let n_total = self.k.out_len(end);
        let mut out = Vec::new();
        while self.next_out < n_total {
            out.push(self.k.sample(self.next_out, &self.buf, self.buf_start, end));
            self.next_out += 1;
        }
        out
    }
}

/// Turns interleaved device audio of any format into mono 16 kHz as it arrives, without allocating per block.
#[derive(Debug, Clone)]
pub struct MonoConverter {
    channels: usize,
    rs: StreamResampler,
    mono: Vec<f32>,
}

impl MonoConverter {
    pub fn new(rate: u32, channels: u16) -> Self {
        MonoConverter { channels: channels.max(1) as usize, rs: StreamResampler::new(rate, TARGET_RATE), mono: Vec::new() }
    }

    /// Convert one block (`f` turns a device sample into f32) and append the 16 kHz result to `out`.
    pub fn push<T: Copy>(&mut self, interleaved: &[T], f: impl Fn(T) -> f32, out: &mut Vec<f32>) {
        self.mono.clear();
        if self.channels == 1 {
            self.mono.extend(interleaved.iter().map(|s| f(*s)));
        } else {
            let ch = self.channels as f32;
            self.mono.extend(interleaved.chunks_exact(self.channels).map(|fr| fr.iter().map(|s| f(*s)).sum::<f32>() / ch));
        }
        let mono = std::mem::take(&mut self.mono);
        self.rs.process_into(&mono, out);
        self.mono = mono;
    }

    /// End of stream.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        out.extend(self.rs.flush());
    }
}

/// Interleaved device samples → mono 16 kHz.
pub fn to_mono_16k(interleaved: &[f32], channels: u16, rate: u32) -> Vec<f32> {
    resample(&downmix(interleaved, channels), rate, TARGET_RATE)
}

/// Loudness 0..1 of a block, for the recording meter (RMS scaled so normal speech lands around 0.3–0.7).
pub fn level(block: &[f32]) -> f32 {
    if block.is_empty() {
        return 0.0;
    }
    let rms = (block.iter().map(|s| (*s as f64) * (*s as f64)).sum::<f64>() / block.len() as f64).sqrt();
    ((rms * 8.0) as f32).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_resampler_matches_one_shot() {
        let sig: Vec<f32> = (0..48_000).map(|i| ((i as f32) * 0.031).sin() * 0.5 + ((i as f32) * 0.0021).cos() * 0.3).collect();
        for (from, to) in [(48_000, 16_000), (44_100, 16_000), (16_000, 16_000), (8_000, 16_000)] {
            let whole = resample(&sig, from, to);
            let mut rs = StreamResampler::new(from, to);
            let mut streamed = Vec::new();
            let mut i = 0;
            for (k, n) in [1usize, 7, 480, 1000, 33, 4096].iter().cycle().enumerate() {
                if i >= sig.len() || k > 10_000 {
                    break;
                }
                let j = (i + n).min(sig.len());
                streamed.extend(rs.process(&sig[i..j]));
                i = j;
            }
            streamed.extend(rs.flush());
            assert_eq!(streamed.len(), whole.len(), "{from}->{to}");
            let worst = streamed.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(worst < 1e-5, "{from}->{to}: max diff {worst}");
        }
    }

    fn sine(freq: f64, rate: u32, secs: f64) -> Vec<f32> {
        (0..(rate as f64 * secs) as usize).map(|i| (2.0 * PI * freq * i as f64 / rate as f64).sin() as f32 * 0.5).collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn downmix_averages_channels() {
        assert_eq!(downmix(&[1.0, 3.0, 2.0, 4.0], 2), vec![2.0, 3.0]);
        assert_eq!(downmix(&[0.5, 0.25], 1), vec![0.5, 0.25]);
    }

    #[test]
    fn resample_length_and_passband() {
        let x = sine(1000.0, 48_000, 1.0);
        let y = resample(&x, 48_000, 16_000);
        assert!((y.len() as i64 - 16_000).abs() <= 1);
        // 1 kHz is well inside the passband: energy preserved (0.5/sqrt2 = 0.354)
        let mid = &y[1000..y.len() - 1000];
        assert!((rms(mid) - 0.3536).abs() < 0.01, "rms {}", rms(mid));
    }

    #[test]
    fn resample_rejects_aliasing_frequencies() {
        // 10 kHz at 48 kHz is above the 8 kHz Nyquist of 16 kHz: must be strongly attenuated, not folded to 6 kHz.
        let x = sine(10_000.0, 48_000, 1.0);
        let y = resample(&x, 48_000, 16_000);
        let mid = &y[1000..y.len() - 1000];
        assert!(rms(mid) < 0.02, "aliased energy {}", rms(mid));
    }

    #[test]
    fn resample_handles_44100_and_identity() {
        let x = sine(500.0, 44_100, 0.5);
        let y = resample(&x, 44_100, 16_000);
        assert!((y.len() as i64 - 8_000).abs() <= 1);
        assert_eq!(resample(&x, 44_100, 44_100).len(), x.len());
        assert!(resample(&[], 48_000, 16_000).is_empty());
    }

    #[test]
    fn dc_gain_is_unity() {
        let y = resample(&vec![0.25f32; 4800], 48_000, 16_000);
        assert!(y.iter().all(|v| (v - 0.25).abs() < 1e-4));
    }

    #[test]
    fn table_matches_direct_formula() {
        // the precomputed table and the on-the-fly weights must agree
        for (from, to) in [(48_000u32, 16_000u32), (44_100, 16_000), (22_050, 16_000), (8_000, 16_000)] {
            let k = Kernel::new(from, to);
            assert!(!k.table.is_empty());
            let mut direct = k.clone();
            direct.table.clear();
            let sig: Vec<f32> = (0..9_000).map(|i| ((i as f32) * 0.013).sin()).collect();
            for i in (0..k.out_len(9_000)).step_by(37) {
                let a = k.sample(i, &sig, 0, 9_000);
                let b = direct.sample(i, &sig, 0, 9_000);
                assert!((a - b).abs() < 1e-5, "{from}->{to} i={i}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn mono_converter_matches_one_shot() {
        let stereo: Vec<i16> = (0..96_000).map(|i| (((i / 2) as f32 * 0.02).sin() * 12_000.0) as i16).collect();
        let f = |s: i16| s as f32 / 32_768.0;
        let as_f32: Vec<f32> = stereo.iter().map(|s| f(*s)).collect();
        let whole = to_mono_16k(&as_f32, 2, 48_000);
        let mut c = MonoConverter::new(48_000, 2);
        let mut out = Vec::new();
        for block in stereo.chunks(882) {
            c.push(block, f, &mut out);
        }
        c.flush(&mut out);
        assert_eq!(out.len(), whole.len());
        assert!(out.iter().zip(&whole).all(|(a, b)| (a - b).abs() < 1e-5));
    }

    #[test]
    fn level_is_bounded() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&vec![1.0; 100]), 1.0);
        assert!(level(&vec![0.01; 100]) < 0.1);
    }
}
