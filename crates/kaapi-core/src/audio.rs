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

/// Band-limited (windowed-sinc) resampler. Low-passes below the lower of the two Nyquist rates, so
/// downsampling 44.1/48 kHz microphone audio to 16 kHz does not alias.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() || from == 0 || to == 0 {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64; // input samples per output sample
    let cutoff = (1.0 / ratio).min(1.0) * 0.97; // fraction of input Nyquist... in input-sample units (cycles/sample *2)
    let half = (12.0 / cutoff).ceil(); // window half-width in input samples
    let n_out = (input.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(n_out);
    for i in 0..n_out {
        let center = i as f64 * ratio;
        let lo = (center - half).ceil().max(0.0) as usize;
        let hi = ((center + half).floor() as usize).min(input.len() - 1);
        let mut acc = 0.0f64;
        let mut norm = 0.0f64;
        for (j, &s) in input.iter().enumerate().take(hi + 1).skip(lo) {
            let x = j as f64 - center;
            let arg = PI * cutoff * x;
            let sinc = if arg.abs() < 1e-12 { 1.0 } else { arg.sin() / arg };
            let win = 0.5 * (1.0 + (PI * x / half).cos());
            let w = cutoff * sinc * win;
            acc += s as f64 * w;
            norm += w;
        }
        // normalise the kernel so DC gain is exactly 1 even at the signal edges
        out.push(if norm.abs() > 1e-9 { (acc / norm) as f32 } else { 0.0 });
    }
    out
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
    fn level_is_bounded() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&vec![1.0; 100]), 1.0);
        assert!(level(&vec![0.01; 100]) < 0.1);
    }
}
