//! Low-frequency control oscillator, sampled on the same clock as audio.
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(crate) struct Lfo {
    phase: f64,
    hz: f64,
    depth: f64,
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            phase: 0.0,
            hz: 1.0,
            depth: 1.0,
        }
    }
}

impl Lfo {
    pub(crate) fn configure(&mut self, hz: f64, depth: f64) -> bool {
        if !hz.is_finite()
            || !(0.01..=40.0).contains(&hz)
            || !depth.is_finite()
            || !(0.0..=1.0).contains(&depth)
        {
            return false;
        }
        self.hz = hz;
        self.depth = depth;
        true
    }

    pub(crate) fn sample(&mut self, rate: f64) -> f64 {
        let value = (self.phase * TAU).sin() * self.depth;
        self.phase = (self.phase + self.hz / rate).fract();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lfo_period_depth_and_invalid_edit_atomicity() {
        let mut lfo = Lfo::default();
        assert!(lfo.configure(2.0, 0.5));
        for (hz, depth) in [
            (0.0, 0.5),
            (41.0, 0.5),
            (2.0, 1.1),
            (f64::NAN, 0.5),
            (2.0, f64::NAN),
        ] {
            assert!(!lfo.configure(hz, depth));
        }
        for i in 0..4001 {
            let value = lfo.sample(8000.0);
            assert!((value - (i as f64 * TAU / 4000.0).sin() * 0.5).abs() < 1e-10);
        }
    }
}
