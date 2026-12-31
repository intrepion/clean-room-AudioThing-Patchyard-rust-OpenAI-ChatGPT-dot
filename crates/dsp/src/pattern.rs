//! Authored clock-driven pattern lanes. No built-in notes or rhythms.
use crate::control::Edge;
const STEPS: usize = 8;
#[derive(Debug, Clone, Copy)]
struct Step {
    pitch: f64,
    accent: f64,
    duration: f64,
    glide: f64,
    ratchets: u32,
}
impl Default for Step {
    fn default() -> Self {
        Self {
            pitch: 0.,
            accent: 0.,
            duration: 0.05,
            glide: 0.,
            ratchets: 1,
        }
    }
}
#[derive(Debug, Clone)]
pub(crate) struct PatternSequencer {
    steps: [Step; STEPS],
    length: usize,
    next: usize,
    clock: Edge,
    reset: Edge,
    pitch: f64,
    accent: f64,
    remaining: u32,
    total: u32,
    ratchets: u32,
    pitch_target: f64,
    pitch_delta: f64,
    pitch_remaining: u32,
    pitched: bool,
}
impl Default for PatternSequencer {
    fn default() -> Self {
        Self {
            steps: [Step::default(); STEPS],
            length: STEPS,
            next: 0,
            clock: Edge::default(),
            reset: Edge::default(),
            pitch: 0.,
            accent: 0.,
            remaining: 0,
            total: 0,
            ratchets: 1,
            pitch_target: 0.,
            pitch_delta: 0.,
            pitch_remaining: 0,
            pitched: false,
        }
    }
}
impl PatternSequencer {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            205 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.length = value as usize;
                self.restart();
            }
            206..=213 if (-4.0..=4.0).contains(&value) => {
                self.steps[(id - 206) as usize].pitch = value
            }
            214..=221 if (0.0..=1.0).contains(&value) => {
                self.steps[(id - 214) as usize].accent = value
            }
            222..=229 if (0.001..=2.0).contains(&value) => {
                self.steps[(id - 222) as usize].duration = value
            }
            230..=237 if (0.0..=2.0).contains(&value) => {
                self.steps[(id - 230) as usize].glide = value
            }
            238..=245 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.steps[(id - 238) as usize].ratchets = value as u32
            }
            _ => return false,
        }
        true
    }
    fn restart(&mut self) {
        self.next = 0;
        self.pitch = 0.;
        self.accent = 0.;
        self.remaining = 0;
        self.total = 0;
        self.ratchets = 1;
        self.pitch_remaining = 0;
        self.pitched = false;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) {
            let step = self.steps[self.next];
            self.next = (self.next + 1) % self.length;
            self.pitch_target = step.pitch;
            self.pitch_remaining = if self.pitched {
                (step.glide * rate).round() as u32
            } else {
                0
            };
            if self.pitch_remaining == 0 {
                self.pitch = step.pitch;
            } else {
                self.pitch_delta = (step.pitch - self.pitch) / f64::from(self.pitch_remaining);
            }
            self.pitched = true;
            self.accent = if step.accent > 0. {
                0.6 + 0.4 * step.accent
            } else {
                0.
            };
            self.remaining = if step.accent > 0. {
                (rate * step.duration).round().max(1.) as u32
            } else {
                0
            };
            self.total = self.remaining;
            // At least one high and one low frame per repeated pulse.
            self.ratchets = step.ratchets.min((self.total / 2).max(1));
        }
        if self.pitch_remaining > 0 {
            self.pitch_remaining -= 1;
            if self.pitch_remaining == 0 {
                self.pitch = self.pitch_target;
            } else {
                self.pitch += self.pitch_delta;
            }
        }
        let gate = if self.remaining > 0 {
            let elapsed = self.total - self.remaining;
            self.remaining -= 1;
            if self.ratchets == 1 {
                self.accent
            } else {
                let cell = elapsed * self.ratchets / self.total;
                let start = (cell * self.total).div_ceil(self.ratchets);
                let end = ((cell + 1) * self.total).div_ceil(self.ratchets);
                if elapsed - start < (end - start).div_ceil(2) {
                    self.accent
                } else {
                    0.
                }
            }
        } else {
            0.
        };
        [self.pitch, gate]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratchets_partition_odd_sample_lengths_and_are_cancelled_by_new_edges() {
        let mut p = PatternSequencer::default();
        for (id, v) in [(205, 2.), (214, 1.), (222, 0.001375), (238, 3.)] {
            assert!(p.control(id, v));
        }
        let events: Vec<_> = (0..12)
            .map(|i| p.sample(if i == 0 { 1. } else { 0. }, 0., 8000.)[1])
            .collect();
        assert_eq!(events, [1., 1., 0., 0., 1., 1., 0., 0., 1., 1., 0., 0.]);
        // Rest interrupts the previous pulse train.
        p.sample(1., 0., 8000.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[1], 1.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[1], 0.);
        for _ in 0..16 {
            assert_eq!(p.sample(0., 0., 8000.)[1], 0.);
        }
        assert!(p.control(222, 0.001));
        assert!(p.control(238, 8.));
        let events: Vec<_> = (0..8)
            .map(|i| p.sample(if i == 0 { 1. } else { 0. }, 0., 8000.)[1])
            .collect();
        assert_eq!(events, [1., 0., 1., 0., 1., 0., 1., 0.]);
        assert!(!p.control(238, 2.5));
    }
    #[test]
    fn glide_starts_from_current_pitch_retargets_and_lands_exactly() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, 0.),
            (207, 1.),
            (208, -1.),
            (231, 0.001),
            (232, 0.001),
        ] {
            assert!(p.control(id, v));
        }
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.125);
        assert_eq!(p.sample(0., 0., 8000.)[0], 0.25);
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.09375);
        for i in 2..=8 {
            assert_eq!(p.sample(0., 0., 8000.)[0], 0.25 - 1.25 * f64::from(i) / 8.);
        }
        assert_eq!(p.sample(1., 1., 8000.)[0], 0.);
        assert!(!p.control(230, 2.1));
    }
    #[test]
    fn variable_duration_accent_and_rest_are_sample_exact() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, -0.5),
            (207, 0.25),
            (208, 1.),
            (214, 0.5),
            (215, 1.),
            (222, 0.001),
            (223, 0.002),
        ] {
            assert!(p.control(id, v));
        }
        assert!(!p.control(205, 2.5));
        assert!(!p.control(214, -0.1));
        assert!(!p.control(222, 0.));
        assert_eq!(p.sample(1., 0., 8000.), [-0.5, 0.8]);
        for _ in 0..7 {
            assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.8]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [0.25, 1.]);
        for _ in 0..15 {
            assert_eq!(p.sample(0., 0., 8000.), [0.25, 1.]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [0.25, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [1., 0.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 1., 8000.), [-0.5, 0.8]);
    }
}
