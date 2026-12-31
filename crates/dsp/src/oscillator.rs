//! Oscillators share phase and sample-rate state. No allocation on render.
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waveform {
    Sine,
    Saw,
    Triangle,
}

#[derive(Debug, Clone)]
pub(crate) struct Oscillator {
    waveform: Waveform,
    phase: f64,
    frequency: f64,
}

impl Oscillator {
    pub(crate) fn new(waveform: Waveform) -> Self {
        Self {
            waveform,
            phase: 0.0,
            frequency: 220.0,
        }
    }

    pub(crate) fn sample(&mut self, rate: f64) -> f64 {
        let step = self.frequency / rate;
        let value = match self.waveform {
            Waveform::Sine => (self.phase * TAU).sin(),
            // A polynomial band-limited step suppresses the discontinuity at the wrap.
            Waveform::Triangle => 1.0 - 4.0 * (self.phase - 0.5).abs(),
            Waveform::Saw => 2.0 * self.phase - 1.0 - correction(self.phase, step),
        };
        self.phase = (self.phase + step).fract();
        value
    }
}

fn correction(phase: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return 0.0;
    }
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn triangle_has_symmetric_linear_segments() {
        let mut osc = Oscillator::new(Waveform::Triangle);
        osc.frequency = 1000.0;
        let expected = [-1.0, -0.5, 0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0];
        for e in expected {
            assert!((osc.sample(8000.0) - e).abs() < 1e-12);
        }
    }

    #[test]
    fn saw_step_shape_and_wrap_are_corrected() {
        let mut oscillator = Oscillator::new(Waveform::Saw);
        oscillator.frequency = 800.0;
        let mut actual: [f64; 11] = [0.0; 11];
        for x in &mut actual {
            *x = oscillator.sample(8000.0);
        }
        let expected = [0.0, -0.8, -0.6, -0.4, -0.2, 0.0, 0.2, 0.4, 0.6, 0.8, 0.0];
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((a - e).abs() < 1e-12);
        }
        assert_eq!(correction(0.0, 0.0), 0.0);
        assert!((correction(0.95, 0.1) - 0.25).abs() < 1e-12);
    }
}
