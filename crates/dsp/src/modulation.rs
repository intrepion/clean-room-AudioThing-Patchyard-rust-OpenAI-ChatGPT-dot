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

#[derive(Debug, Clone)]
pub(crate) struct Phaser {
    state: [f64; 4],
    rate: f64,
    phase: f64,
    speed: f64,
    depth: f64,
    mix: f64,
}
impl Phaser {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            state: [0.0; 4],
            rate: f64::from(rate),
            phase: 0.0,
            speed: 0.3,
            depth: 0.7,
            mix: 0.5,
        }
    }
    pub(crate) fn configure(&mut self, speed: f64, depth: f64, mix: f64) -> bool {
        if !speed.is_finite()
            || !(0.01..=10.0).contains(&speed)
            || !depth.is_finite()
            || !(0.0..=1.0).contains(&depth)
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
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let hz = (1000.0 * (self.depth * 2.0 * (self.phase * TAU).sin()).exp2())
            .clamp(5.0, 0.45 * self.rate);
        let g = (std::f64::consts::PI * hz / self.rate).tan();
        let a = (g - 1.0) / (g + 1.0);
        let mut wet = input;
        for state in &mut self.state {
            let out = a * wet + *state;
            *state = (wet - a * out).clamp(-64.0, 64.0);
            wet = out;
        }
        self.phase = (self.phase + self.speed / self.rate).fract();
        (input * (1.0 - self.mix) + wet * self.mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod phaser_tests {
    use super::*;
    fn rms(freq: f64, mix: f64) -> f64 {
        let mut p = Phaser::new(48000);
        p.configure(1.0, 0.0, mix);
        let mut energy = 0.0;
        for i in 0..48000 {
            let y = p.sample((f64::from(i) * TAU * freq / 48000.0).sin());
            if i >= 24000 {
                energy += y * y;
            }
        }
        (energy / 24000.0).sqrt()
    }
    #[test]
    fn allpass_magnitude_and_mixed_notch() {
        for f in [100.0, 1000.0, 8000.0] {
            assert!((rms(f, 1.0) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        }
        let ratio = (std::f64::consts::PI / 8.0).tan();
        let notch = (ratio * (std::f64::consts::PI * 1000.0 / 48000.0).tan()).atan() * 48000.0
            / std::f64::consts::PI;
        assert!(rms(notch, 0.5) < 0.00001);
        let mut p = Phaser::new(8000);
        assert!(p.configure(10.0, 1.0, 1.0));
        assert!(!p.configure(1.0, 1.1, 0.5));
        assert!(
            (0..10000).all(|i| p.sample(if i % 2 == 0 { 100.0 } else { -100.0 }).abs() <= 16.0)
        );
    }
}

/// Bipolar balanced modulator with optional unipolar AM; no oscillator is built in.
#[derive(Debug, Clone)]
pub(crate) struct RingMod {
    mix: f64,
    am: bool,
}
impl Default for RingMod {
    fn default() -> Self {
        Self {
            mix: 1.0,
            am: false,
        }
    }
}
impl RingMod {
    pub(crate) fn configure(&mut self, mix: f64, am: bool) -> bool {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return false;
        }
        self.mix = mix;
        self.am = am;
        true
    }
    pub(crate) fn sample(&self, carrier: f64, modulation: f64) -> f64 {
        let carrier = carrier.clamp(-16.0, 16.0);
        let modulation = modulation.clamp(-1.0, 1.0);
        let factor = if self.am {
            (1.0 + modulation) * 0.5
        } else {
            modulation
        };
        carrier * (1.0 - self.mix) + carrier * factor * self.mix
    }
}
#[cfg(test)]
mod ring_tests {
    use super::*;
    #[test]
    fn ring_product_and_am_sidebands() {
        let mut r = RingMod::default();
        assert_eq!(r.sample(0.5, -0.5), -0.25);
        let mut difference = 0.0;
        let mut sum = 0.0;
        let mut carrier = 0.0;
        for i in 0..8000 {
            let t = f64::from(i) / 8000.0;
            let x = r.sample((TAU * 440.0 * t).sin(), (TAU * 100.0 * t).sin());
            difference += x * (TAU * 340.0 * t).cos();
            sum += x * (TAU * 540.0 * t).cos();
            carrier += x * (TAU * 440.0 * t).sin();
        }
        assert!((difference / 4000.0 - 0.5).abs() < 1e-10);
        assert!((sum / 4000.0 + 0.5).abs() < 1e-10);
        assert!(carrier.abs() < 1e-8);
        assert!(r.configure(1.0, true));
        assert_eq!(r.sample(0.5, 0.0), 0.25);
        assert_eq!(r.sample(0.5, -1.0), 0.0);
        assert!(!r.configure(f64::NAN, false));
    }
}

/// Original rotating-source approximation: complementary amplitude shading
/// and opposing fractional-delay modulation, with no speaker-specific IR.
pub(crate) const ROTARY_SECONDS: f64 = 0.006;
#[derive(Debug, Clone)]
pub(crate) struct Rotary {
    line: crate::delay::DelayLine,
    rate: f64,
    phase: f64,
    speed: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl Rotary {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            line: crate::delay::DelayLine::new(rate, ROTARY_SECONDS),
            rate: f64::from(rate),
            phase: 0.0,
            speed: Ramp::new(2.0),
            depth: Ramp::new(0.75),
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            117 if (0.1..=12.0).contains(&value) => &mut self.speed,
            118 if (0.0..=1.0).contains(&value) => &mut self.depth,
            119 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> [f64; 2] {
        let x = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let depth = self.depth.tick();
        let mix = self.mix.tick();
        let (sin, cos) = (self.phase * std::f64::consts::TAU).sin_cos();
        let left = self.line.read((0.003 + 0.0015 * depth * sin) * self.rate)
            * (0.75 + 0.25 * depth * cos);
        let right = self.line.read((0.003 - 0.0015 * depth * sin) * self.rate)
            * (0.75 - 0.25 * depth * cos);
        self.line.write(x);
        self.phase = (self.phase + self.speed.tick() / self.rate).fract();
        [left, right].map(|v| x * (1.0 - mix) + v * mix)
    }
}
#[cfg(test)]
mod rotary_tests {
    use super::*;
    #[test]
    fn rotary_dc_shading_has_known_phase_and_exact_complement() {
        let rate = 8000;
        let mut r = Rotary::new(rate);
        assert!(r.control(118, 1.0, false));
        for _ in 0..rate {
            r.sample(1.0);
        }
        for i in 0..4000 {
            let [l, right] = r.sample(1.0);
            let expected = 0.75 + 0.25 * (std::f64::consts::TAU * f64::from(i) / 4000.0).cos();
            assert!((l - expected).abs() < 1e-10);
            assert!((l + right - 1.5).abs() < 1e-12);
        }
        let phase = r.phase;
        assert!(r.control(117, 12.0, true));
        assert_eq!(r.phase, phase);
        for _ in 0..40 {
            r.sample(0.0);
        }
        assert_eq!(r.speed.current(), 12.0);
    }
    #[test]
    fn rotary_delay_is_bounded_and_dry_mix_reaches_identity() {
        let mut r = Rotary::new(8000);
        assert!(r.control(118, 1.0, false));
        let mut left = 0.0;
        let mut right = 0.0;
        for i in 0..1000 {
            let [a, b] = r.sample(if i == 500 { 1.0 } else { 0.0 });
            left += a.abs();
            right += b.abs();
        }
        assert!(left > 0.0 && right > 0.0);
        assert!((left - right).abs() > 0.01);
        for (id, bad) in [
            (117, 0.0),
            (117, 13.0),
            (118, -0.1),
            (119, 1.1),
            (119, f64::NAN),
            (120, 0.0),
        ] {
            assert!(!r.control(id, bad, false));
        }
        assert!(r.control(119, 0.0, true));
        for _ in 0..40 {
            r.sample(0.1);
        }
        assert_eq!(r.sample(-0.25), [-0.25; 2]);
    }
}

/// Independent slow and fast delay modulation for original wow/flutter.
pub(crate) const WOW_FLUTTER_SECONDS: f64 = 0.025;
#[derive(Debug, Clone)]
pub(crate) struct WowFlutter {
    rate: f64,
    line: crate::delay::DelayLine,
    wow_phase: f64,
    flutter_phase: f64,
    controls: [crate::ramp::Ramp; 6],
}
impl WowFlutter {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            rate: f64::from(rate),
            line: crate::delay::DelayLine::new(rate, WOW_FLUTTER_SECONDS),
            wow_phase: 0.0,
            flutter_phase: 0.0,
            controls: [8.0, 0.6, 0.8, 6.0, 0.2, 1.0].map(Ramp::new),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let valid = match id {
            139 => (5.0..=20.0).contains(&value),
            140 => (0.1..=2.0).contains(&value),
            141 => (0.0..=3.0).contains(&value),
            142 => (2.0..=20.0).contains(&value),
            143 | 144 => (0.0..=1.0).contains(&value),
            _ => false,
        };
        if !valid {
            return false;
        }
        let ramp = &mut self.controls[(id - 139) as usize];
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let [base, wow_rate, wow_depth, flutter_rate, flutter_depth, mix] =
            self.controls.each_mut().map(|r| r.tick());
        let delay = base
            + wow_depth * (std::f64::consts::TAU * self.wow_phase).sin()
            + flutter_depth * (std::f64::consts::TAU * self.flutter_phase).sin();
        let wet = self.line.read(delay * self.rate / 1000.0);
        self.line.write(dry);
        self.wow_phase = (self.wow_phase + wow_rate / self.rate).fract();
        self.flutter_phase = (self.flutter_phase + flutter_rate / self.rate).fract();
        dry * (1.0 - mix) + wet * mix
    }
}
#[cfg(test)]
mod wow_tests {
    use super::*;
    #[test]
    fn wow_flutter_matches_independent_fractional_delay_and_phase_reference() {
        let rate = 8000.0;
        let mut w = WowFlutter::new(rate as u32);
        for (id, v) in [
            (139, 5.0),
            (140, 1.0),
            (141, 3.0),
            (142, 20.0),
            (143, 1.0),
            (144, 1.0),
        ] {
            assert!(w.control(id, v, false));
        }
        let mut history = Vec::<f32>::new();
        for i in 0..8000 {
            let t = f64::from(i) / rate;
            let samples = (5.0
                + 3.0 * (std::f64::consts::TAU * t).sin()
                + (std::f64::consts::TAU * 20.0 * t).sin())
                * rate
                / 1000.0;
            let integer = samples.floor() as i32;
            let frac = samples.fract();
            let get = |index: i32| {
                if index < 0 {
                    0.0
                } else {
                    f64::from(history[index as usize])
                }
            };
            let expected = get(i - integer) * (1.0 - frac) + get(i - integer - 1) * frac;
            let x = (f64::from(i) * 0.17).sin();
            assert!((w.sample(x) - expected).abs() < 1e-9);
            history.push(x as f32);
        }
    }
    #[test]
    fn wow_zero_depth_exact_impulse_and_live_controls_preserve_phase() {
        let mut w = WowFlutter::new(8000);
        for (id, v) in [(139, 5.0), (141, 0.0), (143, 0.0)] {
            assert!(w.control(id, v, false));
        }
        for i in 0..80 {
            assert_eq!(w.sample(if i == 0 { 1.0 } else { 0.0 }), f64::from(i == 40));
        }
        let before = w.wow_phase;
        assert!(w.control(140, 2.0, true));
        assert!(w.control(144, 0.0, true));
        assert_eq!(w.wow_phase, before);
        for _ in 0..40 {
            w.sample(0.25);
        }
        assert_eq!(w.sample(-0.25), -0.25);
        for (id, bad) in [
            (139, 4.0),
            (140, 2.1),
            (141, 3.1),
            (142, 1.9),
            (143, 1.1),
            (144, f64::NAN),
            (145, 0.0),
        ] {
            assert!(!w.control(id, bad, false));
        }
    }
}
