//! Sound shaping: EQ presets, even loudness between songs, and a limiter so nothing ever clips.
//! Everything works on 48 kHz stereo, interleaved (left, right, left, right...).

use crate::RATE;

/// A standard two-pole filter (the "Audio EQ Cookbook" shapes).
#[derive(Debug, Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    // state per channel: x1, x2, y1, y2
    s: [[f32; 4]; 2],
}

impl Biquad {
    fn from(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
        Biquad {
            b0: (b0 / a0) as f32,
            b1: (b1 / a0) as f32,
            b2: (b2 / a0) as f32,
            a1: (a1 / a0) as f32,
            a2: (a2 / a0) as f32,
            s: [[0.0; 4]; 2],
        }
    }
    pub fn low_shelf(freq: f64, gain_db: f64, q: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * std::f64::consts::PI * freq / f64::from(RATE);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        let sq = 2.0 * a.sqrt() * alpha;
        Biquad::from(
            a * ((a + 1.0) - (a - 1.0) * cos + sq),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
            a * ((a + 1.0) - (a - 1.0) * cos - sq),
            (a + 1.0) + (a - 1.0) * cos + sq,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos),
            (a + 1.0) + (a - 1.0) * cos - sq,
        )
    }
    pub fn high_shelf(freq: f64, gain_db: f64, q: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * std::f64::consts::PI * freq / f64::from(RATE);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        let sq = 2.0 * a.sqrt() * alpha;
        Biquad::from(
            a * ((a + 1.0) + (a - 1.0) * cos + sq),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
            a * ((a + 1.0) + (a - 1.0) * cos - sq),
            (a + 1.0) - (a - 1.0) * cos + sq,
            2.0 * ((a - 1.0) - (a + 1.0) * cos),
            (a + 1.0) - (a - 1.0) * cos - sq,
        )
    }
    pub fn peak(freq: f64, gain_db: f64, q: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * std::f64::consts::PI * freq / f64::from(RATE);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        Biquad::from(1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a)
    }
    pub fn high_pass(freq: f64, q: f64) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * freq / f64::from(RATE);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        Biquad::from((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha)
    }
    #[inline]
    pub fn run(&mut self, ch: usize, x: f32) -> f32 {
        let s = &mut self.s[ch];
        let y = self.b0 * x + self.b1 * s[0] + self.b2 * s[1] - self.a1 * s[2] - self.a2 * s[3];
        s[1] = s[0];
        s[0] = x;
        s[3] = s[2];
        // tiny values become exact zeros, so quiet passages never slow the processor down (denormals)
        s[2] = if y.abs() < 1e-20 { 0.0 } else { y };
        y
    }
    pub fn process(&mut self, frames: &mut [f32]) {
        for f in frames.chunks_exact_mut(2) {
            f[0] = self.run(0, f[0]);
            f[1] = self.run(1, f[1]);
        }
    }
}

/// The EQ looks people can pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Eq {
    #[default]
    Flat,
    /// More low end.
    Bass,
    /// Clearer voices.
    Vocal,
    /// Brighter.
    Treble,
    /// Bass and sparkle, for parties.
    Party,
    /// Softer lows and highs, for listening late.
    Night,
}

impl Eq {
    pub fn parse(name: &str) -> Eq {
        match name.trim().to_lowercase().as_str() {
            "bass" | "bassboost" | "bass-boost" => Eq::Bass,
            "vocal" | "vocals" | "voice" => Eq::Vocal,
            "treble" | "bright" => Eq::Treble,
            "party" | "loud" => Eq::Party,
            "night" | "soft" => Eq::Night,
            _ => Eq::Flat,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Eq::Flat => "flat",
            Eq::Bass => "bass",
            Eq::Vocal => "vocal",
            Eq::Treble => "treble",
            Eq::Party => "party",
            Eq::Night => "night",
        }
    }
    pub fn filters(self) -> Vec<Biquad> {
        match self {
            Eq::Flat => Vec::new(),
            Eq::Bass => vec![Biquad::low_shelf(110.0, 6.0, 0.7)],
            Eq::Vocal => vec![Biquad::low_shelf(140.0, -2.5, 0.7), Biquad::peak(2_800.0, 3.0, 0.9)],
            Eq::Treble => vec![Biquad::high_shelf(6_000.0, 4.0, 0.7)],
            Eq::Party => vec![Biquad::low_shelf(90.0, 4.5, 0.7), Biquad::high_shelf(9_000.0, 3.0, 0.7)],
            Eq::Night => vec![Biquad::low_shelf(120.0, -4.0, 0.7), Biquad::high_shelf(7_000.0, -3.0, 0.7)],
        }
    }
}

/// Measures loudness as ITU-R BS.1770 does (K-weighting, 400 ms blocks, gating), so songs can be brought to the
/// same level. It keeps a few numbers, not the audio.
#[derive(Debug, Clone)]
pub struct Loudness {
    pre: Biquad,
    rlb: Biquad,
    block: f64,
    block_n: usize,
    /// Gated blocks so far: sum of mean squares and how many.
    sum: f64,
    count: u64,
}

const BLOCK: usize = (RATE as usize) * 4 / 10;

impl Default for Loudness {
    fn default() -> Self {
        Loudness {
            pre: Biquad::high_shelf(1_681.97, 4.0, 0.707),
            rlb: Biquad::high_pass(38.13, 0.5),
            block: 0.0,
            block_n: 0,
            sum: 0.0,
            count: 0,
        }
    }
}

impl Loudness {
    pub fn feed(&mut self, frames: &[f32]) {
        for f in frames.chunks_exact(2) {
            let mut e = 0.0f64;
            for (ch, &x) in f.iter().enumerate() {
                let y = self.rlb.run(ch, self.pre.run(ch, x));
                e += f64::from(y) * f64::from(y);
            }
            self.block += e;
            self.block_n += 1;
            if self.block_n == BLOCK {
                let ms = self.block / BLOCK as f64;
                // the absolute gate: silence doesn't drag the measurement down
                if lufs(ms) > -70.0 {
                    self.sum += ms;
                    self.count += 1;
                }
                self.block = 0.0;
                self.block_n = 0;
            }
        }
    }
    /// The loudness so far in LUFS, once there is enough to judge (about 2 seconds of sound).
    pub fn lufs(&self) -> Option<f64> {
        (self.count >= 5).then(|| lufs(self.sum / self.count as f64))
    }
    /// Seconds of sound measured.
    pub fn seconds(&self) -> f64 {
        self.count as f64 * 0.4
    }
}

fn lufs(mean_square: f64) -> f64 {
    -0.691 + 10.0 * mean_square.max(1e-12).log10()
}

/// The gain that brings a song to the target loudness. Very quiet songs are raised by at most 10 dB (more would
/// mostly raise hiss), and in the first seconds by at most 6 dB, in case a quiet intro is fooling it.
pub fn level_gain(measured: Option<f64>, seconds: f64, target: f64) -> f32 {
    let Some(m) = measured else { return 1.0 };
    let most_boost = if seconds < 3.0 { 6.0 } else { 10.0 };
    let db = (target - m).clamp(-12.0, most_boost);
    10f32.powf(db as f32 / 20.0)
}

/// Keeps peaks under full scale without the crunch of clipping: fast to turn down, slow to come back, then a soft
/// curve for anything still too loud.
#[derive(Debug, Clone)]
pub struct Limiter {
    gain: f32,
    release: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        // back to full in about 150 ms
        Limiter { gain: 1.0, release: 1.0 - (-1.0 / (0.150 * RATE as f32)).exp() }
    }
}

const CEILING: f32 = 0.944; // -0.5 dBFS

impl Limiter {
    pub fn process(&mut self, frames: &mut [f32]) {
        for f in frames.chunks_exact_mut(2) {
            let peak = f[0].abs().max(f[1].abs());
            let want = if peak * self.gain > CEILING { CEILING / peak } else { 1.0 };
            if want < self.gain {
                self.gain = want;
            } else {
                self.gain += (want.min(1.0) - self.gain) * self.release;
            }
            for x in f.iter_mut() {
                *x = soft(*x * self.gain);
            }
        }
    }
}

/// Unchanged below the ceiling; above it, bends smoothly toward 1.0 instead of clipping.
#[inline]
fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= CEILING {
        x
    } else {
        let over = a - CEILING;
        let room = 1.0 - CEILING;
        (CEILING + room * (over / (over + room))).copysign(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, amp: f32, secs: f32) -> Vec<f32> {
        let n = (RATE as f32 * secs) as usize;
        (0..n)
            .flat_map(|i| {
                let v = amp * (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn loudness_matches_the_standard_for_a_1khz_tone() {
        // BS.1770: a full-scale 1 kHz sine in one channel reads -3 LUFS; at -20 dB in both channels, -20 LUFS
        let mut m = Loudness::default();
        m.feed(&sine(1000.0, 0.1, 5.0));
        let l = m.lufs().unwrap();
        assert!((l + 20.0).abs() < 0.6, "{l}");
    }

    #[test]
    fn the_limiter_never_lets_anything_past_full_scale() {
        let mut lim = Limiter::default();
        let mut s = sine(200.0, 3.0, 1.0);
        lim.process(&mut s);
        assert!(s.iter().all(|x| x.abs() <= 1.0));
        // and leaves quiet sound alone
        let mut q = sine(200.0, 0.2, 0.5);
        let before = q.clone();
        Limiter::default().process(&mut q);
        assert_eq!(q, before);
    }

    #[test]
    fn eq_presets_shape_the_sound() {
        let energy = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        let low = sine(60.0, 0.2, 1.0);
        let mut boosted = low.clone();
        for mut f in Eq::Bass.filters() {
            f.process(&mut boosted);
        }
        assert!(energy(&boosted) > energy(&low) * 3.0);
        assert_eq!(Eq::parse("Bass boost"), Eq::Flat, "unknown words are flat");
        assert_eq!(Eq::parse("bass"), Eq::Bass);
    }
}
