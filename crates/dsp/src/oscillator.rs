//! Oscillators share phase and sample-rate state. No allocation on render.
use crate::ramp::Ramp;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waveform {
    Sine,
    Saw,
    Triangle,
    Pulse,
}

#[derive(Debug, Clone)]
pub(crate) struct Oscillator {
    waveform: Waveform,
    phase: f64,
    frequency: Ramp,
    width: Ramp,
}

impl Oscillator {
    pub(crate) fn new(waveform: Waveform) -> Self {
        Self {
            waveform,
            phase: 0.0,
            frequency: Ramp::new(220.0),
            width: Ramp::new(0.5),
        }
    }

    pub(crate) fn set_width(&mut self, width: f64) -> bool {
        if self.waveform != Waveform::Pulse || !width.is_finite() || !(0.01..=0.99).contains(&width)
        {
            return false;
        }
        self.width.set_now(width);
        true
    }

    pub(crate) fn set_frequency(&mut self, hz: f64, rate: f64) -> bool {
        if !hz.is_finite() || !(0.0..=rate * 0.45).contains(&hz) {
            return false;
        }
        self.frequency.set_now(hz);
        true
    }

    pub(crate) fn smooth_frequency(&mut self, hz: f64, rate: f64) -> bool {
        if !hz.is_finite() || !(0.0..=rate * 0.45).contains(&hz) {
            return false;
        }
        self.frequency.target(hz, rate);
        true
    }
    pub(crate) fn smooth_width(&mut self, width: f64, rate: f64) -> bool {
        if self.waveform != Waveform::Pulse || !width.is_finite() || !(0.01..=0.99).contains(&width)
        {
            return false;
        }
        self.width.target(width, rate);
        true
    }
    pub(crate) fn sample(&mut self, rate: f64, pitch_cv: f64) -> f64 {
        let frequency = self.frequency.tick();
        let width = self.width.tick();
        let hz = if pitch_cv == 0.0 {
            frequency
        } else {
            frequency * pitch_cv.clamp(-10.0, 10.0).exp2()
        };
        let step = (hz / rate).min(0.45);
        let value = match self.waveform {
            Waveform::Sine => (self.phase * TAU).sin(),
            // A polynomial band-limited step suppresses the discontinuity at the wrap.
            Waveform::Pulse => {
                let high = if self.phase < width { 1.0 } else { -1.0 };
                (high + correction(self.phase, step)
                    - correction((self.phase + 1.0 - width).fract(), step))
                .clamp(-1.0, 1.0)
            }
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
    fn pulse_width_controls_duty_cycle_and_rejects_invalid_values() {
        let mut osc = Oscillator::new(Waveform::Pulse);
        osc.frequency.set_now(100.0);
        assert!(osc.set_width(0.25));
        for x in [0.0, 1.0, f64::NAN, f64::INFINITY] {
            assert!(!osc.set_width(x));
        }
        let sum = (0..80).map(|_| osc.sample(8000.0, 0.0)).sum::<f64>();
        assert!((sum / 80.0 + 0.5).abs() < 1e-10);
        assert!(!Oscillator::new(Waveform::Sine).set_width(0.25));
    }

    #[test]
    fn triangle_has_symmetric_linear_segments() {
        let mut osc = Oscillator::new(Waveform::Triangle);
        osc.frequency.set_now(1000.0);
        let expected = [-1.0, -0.5, 0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0];
        for e in expected {
            assert!((osc.sample(8000.0, 0.0) - e).abs() < 1e-12);
        }
    }

    #[test]
    fn saw_step_shape_and_wrap_are_corrected() {
        let mut oscillator = Oscillator::new(Waveform::Saw);
        oscillator.frequency.set_now(800.0);
        let mut actual: [f64; 11] = [0.0; 11];
        for x in &mut actual {
            *x = oscillator.sample(8000.0, 0.0);
        }
        let expected = [0.0, -0.8, -0.6, -0.4, -0.2, 0.0, 0.2, 0.4, 0.6, 0.8, 0.0];
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((a - e).abs() < 1e-12);
        }
        assert_eq!(correction(0.0, 0.0), 0.0);
        assert!((correction(0.95, 0.1) - 0.25).abs() < 1e-12);
    }
}

#[cfg(test)]
mod live_control_tests {
    use super::*;
    #[test]
    fn immediate_and_smoothed_frequency_width_reject_invalid_and_preserve_phase() {
        let mut pulse = Oscillator::new(Waveform::Pulse);
        for bad in [f64::NAN, f64::INFINITY, -1.0, 4000.0] {
            assert!(!pulse.set_frequency(bad, 8000.0));
            assert!(!pulse.smooth_frequency(bad, 8000.0));
        }
        for bad in [f64::NAN, f64::INFINITY, 0.0, 1.0] {
            assert!(!pulse.smooth_width(bad, 8000.0));
        }
        assert!(pulse.set_frequency(0.0, 8000.0));
        assert!(pulse.sample(8000.0, 0.0).is_finite());
        assert!(pulse.smooth_frequency(400.0, 8000.0));
        assert!(pulse.smooth_width(0.25, 8000.0));
        for _ in 0..40 {
            assert!(pulse.sample(8000.0, 1.0).is_finite());
        }
        assert_eq!(pulse.frequency.current(), 400.0);
        assert_eq!(pulse.width.current(), 0.25);
        assert!(!Oscillator::new(Waveform::Sine).smooth_width(0.25, 8000.0));
    }
}
