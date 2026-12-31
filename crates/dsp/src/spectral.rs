//! Bounded real-input overlap-add transform. Periodic square-root Hann
//! windows and a half-frame hop give exact reconstruction after fixed latency.
use crate::convolution::{Complex, ZERO, transform};
pub const STFT_SIZE: usize = 1024;
pub const STFT_HOP: usize = STFT_SIZE / 2;
pub const STFT_LATENCY_FRAMES: usize = STFT_SIZE;
#[derive(Debug, Clone)]
pub struct Stft {
    history: [f64; STFT_SIZE],
    window: [f64; STFT_SIZE],
    twiddles: [Complex; STFT_HOP],
    bins: [Complex; STFT_SIZE],
    overlap: [f64; STFT_HOP],
    output: [f64; STFT_HOP],
    cursor: usize,
    frame: usize,
}
impl Default for Stft {
    fn default() -> Self {
        Self::new()
    }
}
impl Stft {
    pub fn new() -> Self {
        Self {
            history: [0.; STFT_SIZE],
            window: std::array::from_fn(|i| {
                (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / STFT_SIZE as f64).cos()).sqrt()
            }),
            twiddles: std::array::from_fn(|i| {
                let (im, re) = (-std::f64::consts::TAU * i as f64 / STFT_SIZE as f64).sin_cos();
                Complex { re, im }
            }),
            bins: [ZERO; STFT_SIZE],
            overlap: [0.; STFT_HOP],
            output: [0.; STFT_HOP],
            cursor: 0,
            frame: 0,
        }
    }
    pub fn reset(&mut self) {
        self.history.fill(0.);
        self.bins.fill(ZERO);
        self.overlap.fill(0.);
        self.output.fill(0.);
        self.cursor = 0;
        self.frame = 0;
    }
    pub fn sample(&mut self, input: f64) -> f64 {
        self.sample_with(input, |_| {})
    }
    pub(crate) fn sample_with(
        &mut self,
        input: f64,
        mut process: impl FnMut(&mut [Complex; STFT_SIZE]),
    ) -> f64 {
        let value = self.output[self.frame];
        let dry = if input.is_finite() {
            input.clamp(-16., 16.)
        } else {
            0.
        };
        self.history[self.cursor] = dry;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        self.frame += 1;
        if self.frame == STFT_HOP {
            self.frame = 0;
            for (i, bin) in self.bins.iter_mut().enumerate() {
                *bin = Complex {
                    re: self.history[(self.cursor + i) % STFT_SIZE] * self.window[i],
                    im: 0.,
                };
            }
            transform(&mut self.bins, &self.twiddles, false);
            process(&mut self.bins);
            transform(&mut self.bins, &self.twiddles, true);
            for i in 0..STFT_HOP {
                self.output[i] = self.bins[i].re * self.window[i] + self.overlap[i];
                self.overlap[i] = self.bins[i + STFT_HOP].re * self.window[i + STFT_HOP];
            }
        }
        value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stft_reconstructs_fixed_latency_dc_impulse_and_numeric_probes() {
        let input: Vec<_> = (0usize..STFT_SIZE * 5)
            .map(|i| match i {
                0 => 1.,
                1..=1023 => 0.,
                1024..=2047 => 0.25,
                2048..=3071 => {
                    if i.is_multiple_of(2) {
                        0.5
                    } else {
                        -0.5
                    }
                }
                _ => {
                    ((i.wrapping_mul(1664525).wrapping_add(1013904223) >> 8) & 0xffff) as f64
                        / 32768.
                        - 1.
                }
            })
            .collect();
        let mut a = Stft::new();
        let mut b = Stft::default();
        let mut hops = 0;
        for i in 0..input.len() + STFT_SIZE {
            let x = input.get(i).copied().unwrap_or(0.);
            let expected = i
                .checked_sub(STFT_LATENCY_FRAMES)
                .and_then(|j| input.get(j))
                .copied()
                .unwrap_or(0.);
            let y = a.sample(x);
            let z = b.sample_with(x, |bins| {
                hops += 1;
                for bin in bins {
                    bin.re *= 0.5;
                    bin.im *= 0.5;
                }
            });
            assert!((y - expected).abs() < 2e-12, "{i}: {y} vs {expected}");
            assert!((z - 0.5 * expected).abs() < 2e-12);
        }
        assert_eq!(hops, (input.len() + STFT_SIZE) / STFT_HOP);
        a.reset();
        for _ in 0..STFT_SIZE * 2 {
            assert_eq!(a.sample(f64::NAN), 0.);
        }
    }
}

/// Fixed-latency stereo frequency-domain pass/reject filter. Real-signal
/// conjugate bins share the same precomputed scalar weight.
#[derive(Debug, Clone)]
pub(crate) struct StereoSpectralBand {
    rate: f64,
    low: f64,
    high: f64,
    transition: f64,
    reject: bool,
    weights: [f64; STFT_SIZE],
    stft: [Stft; 2],
    dry: [[f64; 2]; STFT_SIZE],
    cursor: usize,
    mix: crate::ramp::Ramp,
}
impl StereoSpectralBand {
    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            low: 0.,
            high: 192000.,
            transition: 0.,
            reject: false,
            weights: [1.; STFT_SIZE],
            stft: std::array::from_fn(|_| Stft::new()),
            dry: [[0.; 2]; STFT_SIZE],
            cursor: 0,
            mix: crate::ramp::Ramp::new(1.),
        }
    }
    fn update(&mut self) {
        let low = self.low.min(self.high).min(self.rate / 2.);
        let high = self.low.max(self.high).min(self.rate / 2.);
        for (i, w) in self.weights.iter_mut().enumerate() {
            let hz = i.min(STFT_SIZE - i) as f64 * self.rate / STFT_SIZE as f64;
            let pass = if self.transition == 0. {
                if (low..=high).contains(&hz) { 1. } else { 0. }
            } else {
                ((hz - low + self.transition * 0.5) / self.transition).clamp(0., 1.)
                    * ((high - hz + self.transition * 0.5) / self.transition).clamp(0., 1.)
            };
            *w = if self.reject { 1. - pass } else { pass };
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            604 if !live && (0.0..=192000.).contains(&value) => self.low = value,
            605 if !live && (0.0..=192000.).contains(&value) => self.high = value,
            606 if !live && (0.0..=4000.).contains(&value) => self.transition = value,
            607 if !live && (value == 0. || value == 1.) => self.reject = value == 1.,
            608 if (0.0..=1.).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                return true;
            }
            _ => return false,
        }
        self.update();
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let input = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        });
        let dry = self.dry[self.cursor];
        self.dry[self.cursor] = input;
        self.cursor = (self.cursor + 1) % STFT_SIZE;
        let mix = self.mix.tick();
        let weights = &self.weights;
        std::array::from_fn(|c| {
            let wet = self.stft[c].sample_with(input[c], |bins| {
                for (bin, &w) in bins.iter_mut().zip(weights) {
                    bin.re *= w;
                    bin.im *= w;
                }
            });
            (dry[c] * (1. - mix) + wet * mix).clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod band_tests {
    use super::*;
    #[test]
    fn stereo_spectral_band_identity_isolation_and_reject_complement() {
        let mut p = StereoSpectralBand::new(48000.);
        for i in 0..STFT_SIZE * 3 {
            let x = if i == 0 { [0.5, -0.25] } else { [0.; 2] };
            let y = p.sample(x);
            let expected = if i == STFT_LATENCY_FRAMES {
                [0.5, -0.25]
            } else {
                [0.; 2]
            };
            assert!((y[0] - expected[0]).abs() < 1e-12);
            assert!((y[1] - expected[1]).abs() < 1e-12);
        }
        let mut pass = StereoSpectralBand::new(48000.);
        let mut reject = StereoSpectralBand::new(48000.);
        for f in [&mut pass, &mut reject] {
            assert!(f.control(604, 500., false));
            assert!(f.control(605, 1100., false));
        }
        assert!(reject.control(607, 1., false));
        let mut power = [0.; 2];
        let mut rejected = [0.; 2];
        for i in 0..STFT_SIZE * 8 {
            let x = [
                (std::f64::consts::TAU * 16. * i as f64 / STFT_SIZE as f64).sin(),
                (std::f64::consts::TAU * 200. * i as f64 / STFT_SIZE as f64).sin(),
            ];
            let a = pass.sample(x);
            let b = reject.sample(x);
            if i >= STFT_SIZE * 4 {
                for c in 0..2 {
                    power[c] += a[c] * a[c];
                    rejected[c] += b[c] * b[c];
                }
            }
        }
        assert!(power[0] > 1900.);
        assert!(power[1] < 0.1);
        assert!(rejected[0] < 0.1);
        assert!(rejected[1] > 1900.);
        assert!(!pass.control(604, 1., true));
        assert!(!pass.control(607, 0.5, false));
        assert!(pass.control(608, 0., false));
        let mut dry = StereoSpectralBand::new(48000.);
        assert!(dry.control(608, 0., false));
        for i in 0..STFT_SIZE * 2 {
            let x = if i == 4 { [0.25, -0.125] } else { [0.; 2] };
            assert_eq!(
                dry.sample(x),
                if i == STFT_SIZE + 4 {
                    [0.25, -0.125]
                } else {
                    [0.; 2]
                }
            );
        }
    }
}
