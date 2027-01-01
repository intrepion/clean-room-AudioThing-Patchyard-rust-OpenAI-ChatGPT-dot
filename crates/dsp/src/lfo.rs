//! Low-frequency control oscillator, sampled on the same clock as audio.
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(crate) struct Lfo {
    phase: f64,
    hz: f64,
    depth: f64,
    beats_per_cycle: Option<f64>,
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            phase: 0.0,
            hz: 1.0,
            depth: 1.0,
            beats_per_cycle: None,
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
        self.beats_per_cycle = None;
        self.depth = depth;
        true
    }

    /// Set tempo division by positive rational beats (range 1/16..16).
    pub(crate) fn sync(&mut self, numerator: u8, denominator: u8) -> bool {
        if numerator == 0 || denominator == 0 {
            return false;
        }
        let beats = f64::from(numerator) / f64::from(denominator);
        if !(0.0625..=16.0).contains(&beats) {
            return false;
        }
        self.beats_per_cycle = Some(beats);
        true
    }

    pub(crate) fn sample(&mut self, rate: f64, bpm: f64) -> f64 {
        let value = (self.phase * TAU).sin() * self.depth;
        let hz = self
            .beats_per_cycle
            .map_or(self.hz, |beats| bpm / (60.0 * beats));
        self.phase = (self.phase + hz / rate).fract();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tempo_sync_division_and_tempo_changes_preserve_phase() {
        let mut lfo = Lfo::default();
        assert!(lfo.sync(1, 2)); // 4 Hz at 120 BPM
        for bad in [(0, 1), (1, 0), (1, 17), (17, 1)] {
            assert!(!lfo.sync(bad.0, bad.1));
        }
        for _ in 0..500 {
            lfo.sample(8000.0, 120.0);
        }
        assert!((lfo.sample(8000.0, 60.0) - 1.0).abs() < 1e-10);
        for _ in 0..999 {
            lfo.sample(8000.0, 60.0);
        }
        assert!((lfo.sample(8000.0, 60.0)).abs() < 1e-10);
        assert!(lfo.configure(3.0, 0.5));
        assert!(lfo.beats_per_cycle.is_none());
    }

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
            let value = lfo.sample(8000.0, 120.0);
            assert!((value - (i as f64 * TAU / 4000.0).sin() * 0.5).abs() < 1e-10);
        }
    }
}
