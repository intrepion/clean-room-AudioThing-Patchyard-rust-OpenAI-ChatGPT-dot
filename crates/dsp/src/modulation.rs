//! Sample-clock delay modulation, using bounded interpolated history.
use crate::delay::DelayLine;
use std::f64::consts::TAU;

pub(crate) const CHORUS_SECONDS: f64 = 0.05;
#[derive(Debug, Clone)]
pub(crate) struct Chorus {
    line: DelayLine,
    rate: f64,
    phase: f64,
    speed: f64,
    depth: f64,
    mix: f64,
}
impl Chorus {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, CHORUS_SECONDS),
            rate: f64::from(rate),
            phase: 0.0,
            speed: 0.35,
            depth: 0.003,
            mix: 0.5,
        }
    }
    pub(crate) fn configure(&mut self, speed: f64, depth: f64, mix: f64) -> bool {
        if !speed.is_finite()
            || !(0.01..=10.0).contains(&speed)
            || !depth.is_finite()
            || !(0.0..=0.012).contains(&depth)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.speed = speed;
        self.depth = depth;
        self.mix = mix;
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> [f64; 2] {
        let input = input.clamp(-16.0, 16.0);
        let wave = (self.phase * TAU).sin();
        let left = self.line.read((0.015 + self.depth * wave) * self.rate);
        let right = self.line.read((0.015 - self.depth * wave) * self.rate);
        self.line.write(input);
        self.phase = (self.phase + self.speed / self.rate).fract();
        [left, right].map(|v| input * (1.0 - self.mix) + v * self.mix)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chorus_fixed_tap_and_stereo_modulation() {
        let mut c = Chorus::new(8000);
        assert!(c.configure(2.0, 0.0, 1.0));
        assert!(!c.configure(2.0, 0.02, 1.0));
        for i in 0..200 {
            assert_eq!(
                c.sample(if i == 0 { 1.0 } else { 0.0 }),
                if i == 120 { [1.0; 2] } else { [0.0; 2] }
            );
        }
        assert!(c.configure(2.0, 0.006, 1.0));
        let mut twin = c.clone();
        let mut differing = 0;
        for i in 0..4096 {
            let input = (f64::from(i) * 0.17).sin();
            let a = c.sample(input);
            assert_eq!(a, twin.sample(input));
            differing += usize::from((a[0] - a[1]).abs() > 0.1);
        }
        assert!(differing > 1000);
    }
}

pub(crate) const FLANGER_SECONDS: f64 = 0.01;
#[derive(Debug, Clone)]
pub(crate) struct Flanger {
    line: DelayLine,
    rate: f64,
    phase: f64,
    speed: f64,
    depth: f64,
    feedback: f64,
    mix: f64,
}
impl Flanger {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, FLANGER_SECONDS),
            rate: f64::from(rate),
            phase: 0.0,
            speed: 0.25,
            depth: 0.0015,
            feedback: 0.3,
            mix: 0.5,
        }
    }
    pub(crate) fn configure(&mut self, speed: f64, depth: f64, feedback: f64, mix: f64) -> bool {
        if !speed.is_finite()
            || !(0.01..=10.0).contains(&speed)
            || !depth.is_finite()
            || !(0.0..=0.0015).contains(&depth)
            || !feedback.is_finite()
            || !(-0.9..=0.9).contains(&feedback)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.speed = speed;
        self.depth = depth;
        self.feedback = feedback;
        self.mix = mix;
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let delay = (0.002 + self.depth * (self.phase * TAU).sin()) * self.rate;
        let wet = self.line.read(delay);
        self.line.write(input + wet * self.feedback);
        self.phase = (self.phase + self.speed / self.rate).fract();
        input * (1.0 - self.mix) + wet * self.mix
    }
}
#[cfg(test)]
mod flanger_tests {
    use super::*;
    #[test]
    fn short_comb_delay_signed_feedback_and_bounds() {
        let mut f = Flanger::new(8000);
        assert!(f.configure(0.25, 0.0, -0.5, 0.5));
        assert!(!f.configure(0.25, 0.0, 0.91, 0.5));
        for i in 0..65 {
            let actual = f.sample(if i == 0 { 1.0 } else { 0.0 });
            let want = if i == 0 {
                0.5
            } else if i % 16 == 0 {
                0.5 * (-0.5_f64).powi(i / 16 - 1)
            } else {
                0.0
            };
            assert_eq!(actual, want);
        }
        assert!(f.configure(10.0, 0.0015, 0.9, 1.0));
        assert!((0..10000).all(|_| f.sample(100.0).abs() <= 16.0));
    }
}
