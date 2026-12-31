//! Two overlapping Hann-window grains from a bounded in-memory graph-signal history.
use std::f64::consts::TAU;
const HISTORY_SECONDS: f64 = 0.75;
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    position: f64,
    age: usize,
    active: bool,
}
#[derive(Debug, Clone)]
pub(crate) struct Granular {
    history: Vec<f32>,
    cursor: usize,
    valid: usize,
    rate: f64,
    length: usize,
    ratio: f64,
    mix: f64,
    freeze: bool,
    grains: [Grain; 2],
    next: usize,
    till_spawn: usize,
}
impl Granular {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        (f64::from(rate) * HISTORY_SECONDS).ceil() as usize * std::mem::size_of::<f32>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            history: vec![0.0; Self::storage_bytes(rate) / std::mem::size_of::<f32>()],
            cursor: 0,
            valid: 0,
            rate: f64::from(rate),
            length: 0,
            ratio: 1.0,
            mix: 1.0,
            freeze: false,
            grains: [Grain::default(); 2],
            next: 0,
            till_spawn: 0,
        };
        s.configure(0.04, 1.0, 1.0);
        s
    }
    pub(crate) fn configure(&mut self, seconds: f64, ratio: f64, mix: f64) -> bool {
        if !seconds.is_finite()
            || !(0.005..=0.2).contains(&seconds)
            || !ratio.is_finite()
            || !(0.5..=2.0).contains(&ratio)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.length = ((self.rate * seconds / 2.0).round() as usize).max(2) * 2;
        self.ratio = ratio;
        self.mix = mix;
        self.grains = [Grain::default(); 2];
        self.next = 0;
        self.till_spawn = 0;
        true
    }
    pub(crate) fn set_frozen(&mut self, freeze: bool) {
        self.freeze = freeze;
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let size = self.history.len();
        if !self.freeze {
            self.history[self.cursor] = input as f32;
            self.cursor = (self.cursor + 1) % size;
            self.valid = (self.valid + 1).min(size);
        }
        if self.till_spawn == 0 && self.valid >= 3 * self.length + 2 {
            // Start safely behind the write head, even at the maximum 2x speed.
            self.grains[self.next] = Grain {
                position: ((self.cursor + size - 3 * self.length) % size) as f64,
                age: 0,
                active: true,
            };
            self.next = (self.next + 1) % 2;
            self.till_spawn = self.length / 2;
        }
        let mut wet = 0.0;
        for grain in &mut self.grains {
            if !grain.active {
                continue;
            }
            let i = grain.position.floor() as usize;
            let fraction = grain.position - i as f64;
            let data = f64::from(self.history[i]) * (1.0 - fraction)
                + f64::from(self.history[(i + 1) % size]) * fraction;
            let window = 0.5 - 0.5 * (TAU * grain.age as f64 / self.length as f64).cos();
            wet += data * window;
            grain.position = (grain.position + self.ratio).rem_euclid(size as f64);
            grain.age += 1;
            if grain.age >= self.length {
                grain.active = false;
            }
        }
        self.till_spawn = self.till_spawn.saturating_sub(1);
        (input * (1.0 - self.mix) + wet * self.mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hann_overlap_reconstructs_constant_history_and_freeze_excludes_input() {
        let mut g = Granular::new(8000);
        assert!(g.configure(0.01, 1.25, 1.0));
        assert!(!g.configure(0.3, 1.0, 1.0));
        for _ in 0..2000 {
            g.sample(0.25);
        }
        for _ in 0..500 {
            assert!((g.sample(0.25) - 0.25).abs() < 1e-12);
        }
        g.set_frozen(true);
        let mut twin = g.clone();
        for _ in 0..2000 {
            assert_eq!(g.sample(-1.0), twin.sample(1.0));
        }
        g.set_frozen(false);
        for _ in 0..1000 {
            g.sample(-0.25);
        }
        assert!((g.sample(-0.25) + 0.25).abs() < 1e-12);
    }
    #[test]
    fn empty_frozen_history_stays_silent() {
        let mut g = Granular::new(48000);
        g.set_frozen(true);
        assert!((0..10000).all(|_| g.sample(1.0) == 0.0));
    }
}
