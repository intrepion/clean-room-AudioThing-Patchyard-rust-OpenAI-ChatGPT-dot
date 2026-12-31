//! Original overlap-add spectral hold effect using a bounded 1024-point
//! transform, retained magnitudes and measured per-hop phase advance.
use crate::{
    convolution::{Complex, ZERO, transform},
    ramp::Ramp,
};
const SIZE: usize = 1024;
const HOP: usize = SIZE / 2;
#[derive(Debug, Clone)]
pub(crate) struct SpectralFreeze {
    rate: f64,
    window: [f64; SIZE],
    twiddles: [Complex; HOP],
    history: [f64; SIZE],
    last: [Complex; SIZE],
    spectrum: [Complex; SIZE],
    advance: [Complex; SIZE],
    overlap: [f64; HOP],
    output: [f64; HOP],
    cursor: usize,
    frame: usize,
    high: bool,
    pending: bool,
    frozen: bool,
    gain: f64,
    release_ms: f64,
    mix: Ramp,
}
impl SpectralFreeze {
    pub(crate) fn new(rate: f64) -> Self {
        Self {
            rate,
            window: std::array::from_fn(|i| {
                (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / SIZE as f64).cos()).sqrt()
            }),
            twiddles: std::array::from_fn(|i| {
                let (sin, cos) = (-std::f64::consts::TAU * i as f64 / SIZE as f64).sin_cos();
                Complex { re: cos, im: sin }
            }),
            history: [0.0; SIZE],
            last: [ZERO; SIZE],
            spectrum: [ZERO; SIZE],
            advance: [ZERO; SIZE],
            overlap: [0.0; HOP],
            output: [0.0; HOP],
            cursor: 0,
            frame: 0,
            high: false,
            pending: false,
            frozen: false,
            gain: 0.0,
            release_ms: 100.0,
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            145 if (10.0..=1000.0).contains(&value) => {
                self.release_ms = value;
                true
            }
            146 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                true
            }
            _ => false,
        }
    }
    fn hop(&mut self) {
        let mut analysis = std::array::from_fn(|i| Complex {
            re: self.history[(self.cursor + i) % SIZE] * self.window[i],
            im: 0.0,
        });
        transform(&mut analysis, &self.twiddles, false);
        if self.pending && self.high {
            self.spectrum = analysis;
            // Phase ratio X[n] / X[n-1], normalized to preserve magnitude.
            // Weak bins fall back to their bin-centred half-hop phase advance.
            for (i, (&current, &previous)) in analysis.iter().zip(&self.last).enumerate() {
                let ratio = current.mul(Complex {
                    re: previous.re,
                    im: -previous.im,
                });
                let length = ratio.re.hypot(ratio.im);
                self.advance[i] = if length > 1e-12 {
                    Complex {
                        re: ratio.re / length,
                        im: ratio.im / length,
                    }
                } else {
                    Complex {
                        re: if i.is_multiple_of(2) { 1.0 } else { -1.0 },
                        im: 0.0,
                    }
                };
            }
            if !self.frozen {
                self.overlap.fill(0.0);
            }
            self.frozen = true;
            self.pending = false;
        }
        self.last = analysis;
        if self.frozen {
            let mut signal = self.spectrum;
            transform(&mut signal, &self.twiddles, true);
            for i in 0..HOP {
                self.output[i] = signal[i].re * self.window[i] + self.overlap[i];
                self.overlap[i] = signal[i + HOP].re * self.window[i + HOP];
            }
            for (bin, &advance) in self.spectrum.iter_mut().zip(&self.advance) {
                *bin = bin.mul(advance);
            }
        }
    }
    pub(crate) fn sample(&mut self, input: f64, gate: f64) -> f64 {
        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let high = gate.is_finite() && gate >= 0.5;
        if high && !self.high {
            self.pending = true;
        }
        if !high {
            self.pending = false;
        }
        self.high = high;
        if high && self.frozen {
            self.gain = (self.gain + 1.0 / (self.rate * 0.005)).min(1.0);
        } else {
            self.gain = (self.gain - 1000.0 / (self.rate * self.release_ms)).max(0.0);
        }
        if !high && self.gain == 0.0 {
            self.frozen = false;
        }
        let mix = self.gain * self.mix.tick();
        let out = (dry * (1.0 - mix) + self.output[self.frame] * mix).clamp(-16.0, 16.0);
        self.history[self.cursor] = dry;
        self.cursor = (self.cursor + 1) % SIZE;
        self.frame += 1;
        if self.frame == HOP {
            self.hop();
            self.frame = 0;
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freeze_holds_bin_centred_magnitude_and_releases_to_exact_dry() {
        let rate = 48000.0;
        let mut f = SpectralFreeze::new(rate);
        assert!(f.control(145, 10.0, false));
        for i in 0..SIZE * 4 {
            let x = 0.5 * (std::f64::consts::TAU * 17.0 * i as f64 / SIZE as f64).sin();
            assert_eq!(f.sample(x, 0.0), x);
        }
        for i in 0..HOP {
            let x = 0.5 * (std::f64::consts::TAU * 17.0 * i as f64 / SIZE as f64).sin();
            f.sample(x, 1.0);
        }
        let initial = f.spectrum;
        let mut energy = 0.0;
        for i in 0..SIZE * 8 {
            let x = f.sample(0.0, 1.0);
            assert!(x.is_finite() && x.abs() <= 16.0);
            if i >= SIZE * 4 {
                energy += x * x;
            }
        }
        assert!((energy / (SIZE * 4) as f64 - 0.125).abs() < 0.003);
        for (a, b) in initial.iter().zip(&f.spectrum) {
            assert!((a.re.hypot(a.im) - b.re.hypot(b.im)).abs() < 1e-9);
        }
        for _ in 0..481 {
            f.sample(0.25, 0.0);
        }
        assert_eq!(f.sample(0.25, 0.0), 0.25);
        assert!(!f.frozen);
    }
    #[test]
    fn freeze_cancelled_gate_and_invalid_controls_stay_safe() {
        let mut f = SpectralFreeze::new(8000.0);
        assert!(!f.control(145, 9.0, false));
        assert!(!f.control(145, 1001.0, false));
        assert!(!f.control(146, f64::NAN, false));
        assert!(!f.control(147, 0.0, false));
        f.sample(1.0, 1.0);
        f.sample(0.0, 0.0);
        for _ in 0..SIZE {
            assert_eq!(f.sample(0.0, 0.0), 0.0);
        }
        assert!(!f.frozen);
        for _ in 0..SIZE * 2 {
            assert!(f.sample(f64::NAN, 1.0).is_finite());
        }
        assert!(f.control(146, 0.0, true));
        for _ in 0..40 {
            f.sample(0.5, 1.0);
        }
        assert_eq!(f.sample(0.25, 1.0), 0.25);
    }
}
