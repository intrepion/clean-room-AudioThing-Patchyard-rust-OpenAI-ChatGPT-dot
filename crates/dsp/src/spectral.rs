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
