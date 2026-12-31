//! Bounded, deterministic, abstract measurement signals.
use std::f64::consts::TAU;
#[derive(Debug, Clone, Default)]
pub(crate) struct Impulse {
    frame: u64,
}
impl Impulse {
    pub(crate) fn sample(&mut self, rate: f64) -> f64 {
        let emit = self.frame == (rate * 0.05).round() as u64;
        self.frame = self.frame.saturating_add(1);
        f64::from(emit)
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Sweep {
    start: f64,
    end: f64,
    seconds: f64,
    phase: f64,
    frame: u64,
}
impl Default for Sweep {
    fn default() -> Self {
        Self {
            start: 20.0,
            end: 2000.0,
            seconds: 2.0,
            phase: 0.0,
            frame: 0,
        }
    }
}
impl Sweep {
    pub(crate) fn set(&mut self, parameter: u32, value: f64, rate: f64) -> bool {
        if self.frame != 0 {
            return false;
        }
        match parameter {
            8 if (1.0..=rate * 0.45).contains(&value) => self.start = value,
            9 if (1.0..=rate * 0.45).contains(&value) => self.end = value,
            10 if (0.02..=10.0).contains(&value) => self.seconds = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, rate: f64) -> f64 {
        let total = (self.seconds * rate).round() as u64;
        if self.frame >= total {
            return 0.0;
        }
        let position = self.frame as f64 / total.saturating_sub(1).max(1) as f64;
        let hz = self.start + (self.end - self.start) * position;
        let fade = (self.frame.min(total - 1 - self.frame) as f64 / (rate * 0.005)).min(1.0);
        let value = (self.phase * TAU).sin() * fade;
        self.phase = (self.phase + hz / rate).fract();
        self.frame += 1;
        value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_impulse_and_bounded_sweep_endpoints() {
        let mut impulse = Impulse::default();
        for i in 0..1000 {
            assert_eq!(impulse.sample(8000.0), f64::from(i == 400));
        }
        let mut sweep = Sweep::default();
        assert!(sweep.set(8, 100.0, 8000.0));
        assert!(sweep.set(9, 1000.0, 8000.0));
        assert!(sweep.set(10, 0.1, 8000.0));
        assert!(!sweep.set(9, 5000.0, 8000.0));
        let values: Vec<_> = (0..800).map(|_| sweep.sample(8000.0)).collect();
        assert_eq!(values[0], 0.0);
        assert_eq!(values[799], 0.0);
        assert!(values.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(values.iter().any(|x| *x > 0.9));
        assert_eq!(sweep.sample(8000.0), 0.0);
        assert!(!sweep.set(8, 100.0, 8000.0));
    }
}
