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
