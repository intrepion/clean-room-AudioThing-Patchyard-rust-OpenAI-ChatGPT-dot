//! Authored clock-driven pattern lanes. No built-in notes or rhythms.
use crate::control::Edge;
const STEPS: usize = 8;
#[derive(Debug, Clone, Copy)]
struct Step {
    pitch: f64,
    accent: f64,
    duration: f64,
}
impl Default for Step {
    fn default() -> Self {
        Self {
            pitch: 0.,
            accent: 0.,
            duration: 0.05,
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
            _ => return false,
        }
        true
    }
    fn restart(&mut self) {
        self.next = 0;
        self.pitch = 0.;
        self.accent = 0.;
        self.remaining = 0;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) {
            let step = self.steps[self.next];
            self.next = (self.next + 1) % self.length;
            self.pitch = step.pitch;
            self.accent = if step.accent > 0. {
                0.5 + 0.5 * step.accent
            } else {
                0.
            };
            self.remaining = if step.accent > 0. {
                (rate * step.duration).round().max(1.) as u32
            } else {
                0
            };
        }
        let gate = if self.remaining > 0 {
            self.remaining -= 1;
            self.accent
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
        assert_eq!(p.sample(1., 0., 8000.), [-0.5, 0.75]);
        for _ in 0..7 {
            assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.75]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [0.25, 1.]);
        for _ in 0..15 {
            assert_eq!(p.sample(0., 0., 8000.), [0.25, 1.]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [0.25, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [1., 0.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 1., 8000.), [-0.5, 0.75]);
    }
}
