//! Two, four, or eight overlapping Hann-window grains from a bounded in-memory graph-signal history.
use crate::ramp::Ramp;
use std::f64::consts::TAU;
const HISTORY_SECONDS: f64 = 0.75;
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    position: f64,
    age: usize,
    active: bool,
    ratio: f64,
}
#[derive(Debug, Clone)]
pub(crate) struct Granular {
    history: Vec<f32>,
    cursor: usize,
    valid: usize,
    rate: f64,
    length: usize,
    ratio: f64,
    mix: Ramp,
    density: usize,
    freeze: bool,
    grains: [Grain; 8],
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
            mix: Ramp::new(1.0),
            density: 2,
            freeze: false,
            grains: [Grain::default(); 8],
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
        self.length =
            ((self.rate * seconds / self.density as f64).round() as usize).max(2) * self.density;
        self.ratio = ratio;
        self.mix.set_now(mix);
        self.grains = [Grain::default(); 8];
        self.next = 0;
        self.till_spawn = 0;
        true
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            152 if (5.0..=200.0).contains(&value) && !live => {
                self.configure(value / 1000.0, self.ratio, self.mix.current())
            }
            153 if (-12.0..=12.0).contains(&value) => {
                self.ratio = 2.0_f64.powf(value / 12.0);
                true
            }
            154 if (0.0..=1.0).contains(&value) => {
                if live {
                    self.mix.target(value, self.rate);
                } else {
                    self.mix.set_now(value);
                }
                true
            }
            155 if (0.0..=2.0).contains(&value) && value.fract() == 0.0 && !live => {
                let seconds = self.length as f64 / self.rate;
                self.density = 2 << value as usize;
                self.configure(seconds.clamp(0.005, 0.2), self.ratio, self.mix.current())
            }
            156 if value == 0.0 || value == 1.0 => {
                self.set_frozen(value == 1.0);
                true
            }
            _ => false,
        }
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
                ratio: self.ratio,
            };
            self.next = (self.next + 1) % self.density;
            self.till_spawn = self.length / self.density;
        }
        let mut wet = 0.0;
        for grain in &mut self.grains[..self.density] {
            if !grain.active {
                continue;
            }
            let i = grain.position.floor() as usize;
            let fraction = grain.position - i as f64;
            let data = f64::from(self.history[i]) * (1.0 - fraction)
                + f64::from(self.history[(i + 1) % size]) * fraction;
            let window = 0.5 - 0.5 * (TAU * grain.age as f64 / self.length as f64).cos();
            wet += data * window;
            grain.position = (grain.position + grain.ratio).rem_euclid(size as f64);
            grain.age += 1;
            if grain.age >= self.length {
                grain.active = false;
            }
        }
        self.till_spawn = self.till_spawn.saturating_sub(1);
        let mix = self.mix.tick();
        (input * (1.0 - mix) + wet * (2.0 / self.density as f64) * mix).clamp(-16.0, 16.0)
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
    fn selectable_density_preserves_unity_and_pitch_is_latched_per_grain() {
        for density in 0..=2 {
            let mut g = Granular::new(8000);
            assert!(g.control(152, 30., false));
            assert!(g.control(155, f64::from(density), false));
            assert_eq!(g.density, 2 << density);
            for _ in 0..2000 {
                g.sample(0.5);
            }
            for _ in 0..500 {
                assert!((g.sample(0.5) - 0.5).abs() < 1e-12);
            }
            assert!(g.control(153, 12., true));
            assert!(
                g.grains
                    .iter()
                    .any(|grain| grain.active && grain.ratio == 1.)
            );
            for _ in 0..500 {
                g.sample(0.5);
            }
            assert!(
                g.grains
                    .iter()
                    .filter(|grain| grain.active)
                    .all(|grain| grain.ratio == 2.)
            );
            assert!(g.control(156, 1., true));
            assert!(g.control(154, 0., true));
            for _ in 0..40 {
                g.sample(-0.25);
            }
            assert_eq!(g.sample(-0.25), -0.25);
            assert!(!g.control(155, 1., true));
            assert!(!g.control(155, 0.5, false));
            assert!(!g.control(152, 30., true));
        }
    }
    #[test]
    fn octave_grains_read_twice_as_many_source_cycles() {
        let mut g = Granular::new(8000);
        assert!(g.control(152, 100., false));
        for i in 0..6000 {
            g.sample((TAU * i as f64 * 200. / 8000.).sin());
        }
        assert!(g.control(156, 1., true));
        assert!(g.control(153, 12., true));
        for _ in 0..1600 {
            g.sample(0.);
        }
        let result: Vec<_> = (0..1600).map(|_| g.sample(0.)).collect();
        let projection = |frequency: f64| {
            let (a, b) = result.iter().enumerate().fold((0., 0.), |(a, b), (i, x)| {
                let phase = TAU * i as f64 * frequency / 8000.;
                (a + x * phase.cos(), b + x * phase.sin())
            });
            a * a + b * b
        };
        assert!(projection(400.) > 1e5);
        assert!(projection(400.) > 100. * projection(200.));
    }
    #[test]
    fn empty_frozen_history_stays_silent() {
        let mut g = Granular::new(48000);
        g.set_frozen(true);
        assert!((0..10000).all(|_| g.sample(1.0) == 0.0));
    }
}
