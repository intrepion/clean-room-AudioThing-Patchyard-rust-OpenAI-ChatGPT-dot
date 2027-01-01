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

/// Independent stereo delay lines, a shared LFO, and editable phase spread.
/// All parameter bounds keep even simultaneous smooth ramps inside history.
#[derive(Debug, Clone)]
pub(crate) struct StereoChorus {
    lines: [DelayLine; 2],
    rate: f64,
    phase: f64,
    speed: crate::ramp::Ramp,
    center: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    spread: crate::ramp::Ramp,
    feedback: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl StereoChorus {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            lines: std::array::from_fn(|_| DelayLine::new(rate, CHORUS_SECONDS)),
            rate: f64::from(rate),
            phase: 0.,
            speed: Ramp::new(0.35),
            center: Ramp::new(15.),
            depth: Ramp::new(3.),
            spread: Ramp::new(0.5),
            feedback: Ramp::new(0.),
            mix: Ramp::new(0.5),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            446 if (0.01..=10.).contains(&value) => &mut self.speed,
            447 if (12.5..=35.).contains(&value) => &mut self.center,
            448 if (0. ..=12.).contains(&value) => &mut self.depth,
            449 if (0. ..=1.).contains(&value) => &mut self.spread,
            450 if (-0.8..=0.8).contains(&value) => &mut self.feedback,
            451 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let center = self.center.tick();
        let depth = self.depth.tick();
        let spread = self.spread.tick();
        let feedback = self.feedback.tick();
        let mix = self.mix.tick();
        let phase = [self.phase, self.phase + spread];
        let wet = std::array::from_fn(|i| {
            let delay = (center + depth * (phase[i] * TAU).sin()) * 0.001 * self.rate;
            let wet = self.lines[i].read(delay);
            self.lines[i].write(dry[i] + wet * feedback);
            (dry[i] * (1. - mix) + wet * mix).clamp(-16., 16.)
        });
        self.phase = (self.phase + self.speed.tick() / self.rate).fract();
        wet
    }
}
#[cfg(test)]
mod stereo_chorus_tests {
    use super::*;
    #[test]
    fn fixed_delay_and_signed_feedback_have_exact_independent_echoes() {
        let mut c = StereoChorus::new(8000);
        for (id, v) in [(447, 15.), (448, 0.), (450, -0.5), (451, 1.)] {
            assert!(c.control(id, v, false));
        }
        for i in 0..481 {
            let x = if i == 0 {
                [1., 0.]
            } else if i == 2 {
                [0., 0.5]
            } else {
                [0., 0.]
            };
            let y = c.sample(x);
            let expected = |start| {
                if i > start && (i - start) % 120 == 0 {
                    (-0.5_f64).powi((i - start) / 120 - 1)
                } else {
                    0.
                }
            };
            assert_eq!(y, [expected(0), 0.5 * expected(2)]);
        }
    }
    #[test]
    fn phase_spread_and_live_ramps_keep_stereo_independent_and_bounded() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut c = StereoChorus::new(rate);
            assert!(c.control(449, 0., false));
            assert!(c.control(451, 1., false));
            let mut clone = c.clone();
            let mut different = false;
            for i in 0..rate / 20 {
                let x = (f64::from(i) * 0.17).sin() * 0.25;
                let y = c.sample([x, x]);
                assert_eq!(y[0], y[1]);
                clone.control(449, 0.5, true);
                let z = clone.sample([x, x]);
                different |= (z[0] - z[1]).abs() > 0.001;
            }
            assert!(different);
            assert_eq!(clone.spread.current(), 0.5);
            for (id, v) in [
                (446, 11.),
                (447, 12.),
                (448, 13.),
                (449, -0.1),
                (450, 0.9),
                (451, 1.1),
                (999, 1.),
            ] {
                assert!(!c.control(id, v, true));
                assert!(!c.control(id, f64::NAN, false));
            }
            assert!(c.control(447, 35., true));
            assert!(c.control(448, 12., true));
            assert!(c.control(450, 0.8, true));
            for _ in 0..1024 {
                assert!(
                    c.sample([100., -100.])
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 16.)
                );
            }
            assert!(c.control(451, 0., false));
            assert_eq!(c.sample([0.2, -0.1]), [0.2, -0.1]);
        }
    }
}

/// Stereo gain modulation using a shared sample clock. Tempo changes alter
/// phase velocity, never phase; the third input is an explicit reset gate.
#[derive(Debug, Clone)]
pub(crate) struct StereoTremoloPan {
    rate: f64,
    phase: f64,
    speed: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    pan: bool,
    shape: u8,
    sync: u8,
    reset_phase: f64,
    edge: crate::control::Edge,
}
impl StereoTremoloPan {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            phase: 0.,
            speed: crate::ramp::Ramp::new(2.),
            depth: crate::ramp::Ramp::new(0.5),
            pan: false,
            shape: 0,
            sync: 0,
            reset_phase: 0.,
            edge: Default::default(),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            452 if !live && (value == 0. || value == 1.) => {
                self.pan = value == 1.;
                return true;
            }
            453 if (0.01..=20.).contains(&value) => &mut self.speed,
            454 if (0. ..=1.).contains(&value) => &mut self.depth,
            455 if !live && (0. ..=2.).contains(&value) && value.fract() == 0. => {
                self.shape = value as u8;
                return true;
            }
            456 if !live && (0. ..=5.).contains(&value) && value.fract() == 0. => {
                self.sync = value as u8;
                return true;
            }
            457 if (0. ..=1.).contains(&value) => {
                self.reset_phase = value.rem_euclid(1.);
                return true;
            }
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], gate: f64, bpm: f64) -> [f64; 2] {
        if self.edge.update(gate) {
            self.phase = self.reset_phase;
        }
        let wave = match self.shape {
            0 => (self.phase * TAU).sin(),
            1 => 1. - 4. * (self.phase - 0.5).abs(),
            _ => {
                if self.phase < 0.5 {
                    1.
                } else {
                    -1.
                }
            }
        };
        let speed = self.speed.tick();
        let depth = self.depth.tick();
        let hz = if self.sync == 0 {
            speed
        } else {
            bpm / 60. * [0.25, 0.5, 1., 2., 4.][usize::from(self.sync - 1)]
        };
        self.phase = (self.phase + hz / self.rate).fract();
        let dry = input.map(|v| v.clamp(-16., 16.));
        if depth == 0. {
            return dry;
        }
        let gains = if self.pan {
            let (s, c) = ((wave * depth + 1.) * std::f64::consts::FRAC_PI_4).sin_cos();
            [c * std::f64::consts::SQRT_2, s * std::f64::consts::SQRT_2]
        } else {
            [1. - depth * (wave + 1.) * 0.5; 2]
        };
        std::array::from_fn(|i| (dry[i] * gains[i]).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod tremolo_tests {
    use super::*;
    #[test]
    fn tremolo_and_pan_have_exact_phase_endpoints_and_no_channel_leakage() {
        let mut a = StereoTremoloPan::new(8000);
        assert!(a.control(454, 1., false));
        for (phase, gain) in [(0., 0.5), (0.25, 0.), (0.75, 1.)] {
            a.phase = phase;
            let y = a.sample([0.5, -0.25], 0., 120.);
            assert!((y[0] - gain * 0.5).abs() < 1e-12 && (y[1] + gain * 0.25).abs() < 1e-12);
        }
        assert!(a.control(452, 1., false));
        for phase in [0., 0.25, 0.5, 0.75] {
            a.phase = phase;
            let [l, r] = a.sample([0.5, 0.5], 0., 120.);
            assert!((l * l + r * r - 0.5).abs() < 1e-12);
            a.phase = phase;
            assert_eq!(a.sample([1., 0.], 0., 120.)[1], 0.);
        }
        assert!(a.control(454, 0., false));
        assert_eq!(a.sample([0.3, -0.1], 0., 120.), [0.3, -0.1]);
    }
    #[test]
    fn tempo_sync_changes_velocity_without_phase_jump_and_reset_is_edge_triggered() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut t = StereoTremoloPan::new(rate);
            assert!(t.control(456, 3., false));
            assert!(t.control(455, 1., false));
            assert!(t.control(457, 0.25, true));
            t.sample([0.3, 0.3], 1., 120.);
            assert!((t.phase - (0.25 + 2. / f64::from(rate))).abs() < 1e-12);
            let prior = t.phase;
            t.sample([0.3, 0.3], 1., 60.);
            assert!((t.phase - prior - 1. / f64::from(rate)).abs() < 1e-12);
            t.sample([0.3, 0.3], 0., 60.);
            t.sample([0.3, 0.3], 1., 60.);
            assert!((t.phase - (0.25 + 1. / f64::from(rate))).abs() < 1e-12);
            assert!(t.control(455, 2., false));
            assert!(t.control(454, 0.8, true));
            for _ in 0..rate / 200 {
                t.sample([0.3, 0.3], 1., 120.);
            }
            assert_eq!(t.depth.current(), 0.8);
            for (id, v) in [
                (452, 0.5),
                (453, 0.),
                (454, 1.1),
                (455, 0.5),
                (456, 6.),
                (457, -0.1),
                (999, 1.),
            ] {
                assert!(!t.control(id, v, false));
                assert!(!t.control(id, f64::NAN, true));
            }
            for id in [452, 455, 456] {
                assert!(!t.control(id, 1., true));
            }
        }
    }
}

/// Separate four-stage allpass cascades with bounded per-channel feedback.
/// A shared modulation phase preserves continuity during live edits.
#[derive(Debug, Clone)]
pub(crate) struct StereoPhaser {
    state: [[f64; 4]; 2],
    previous: [f64; 2],
    rate: f64,
    phase: f64,
    speed: crate::ramp::Ramp,
    center: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    spread: crate::ramp::Ramp,
    feedback: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl StereoPhaser {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            state: [[0.; 4]; 2],
            previous: [0.; 2],
            rate: f64::from(rate),
            phase: 0.,
            speed: Ramp::new(0.3),
            center: Ramp::new(1000.),
            depth: Ramp::new(1.4),
            spread: Ramp::new(0.5),
            feedback: Ramp::new(0.2),
            mix: Ramp::new(0.5),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            463 if (0.01..=10.).contains(&value) => &mut self.speed,
            464 if (100. ..=4000.).contains(&value) => &mut self.center,
            465 if (0. ..=3.).contains(&value) => &mut self.depth,
            466 if (0. ..=1.).contains(&value) => &mut self.spread,
            467 if (-0.85..=0.85).contains(&value) => &mut self.feedback,
            468 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let center = self.center.tick();
        let depth = self.depth.tick();
        let phase_offset = self.spread.tick();
        let feedback = self.feedback.tick();
        let mix = self.mix.tick();
        let phase = [self.phase, self.phase + phase_offset];
        let output = std::array::from_fn(|i| {
            let hz = (center * (depth * (phase[i] * TAU).sin()).exp2()).clamp(5., self.rate * 0.45);
            let g = (std::f64::consts::PI * hz / self.rate).tan();
            let a = (g - 1.) / (g + 1.);
            let mut wet = (dry[i] + feedback * self.previous[i]).clamp(-16., 16.);
            for state in &mut self.state[i] {
                let y = a * wet + *state;
                *state = (wet - a * y).clamp(-64., 64.);
                wet = y;
            }
            self.previous[i] = wet.clamp(-16., 16.);
            (dry[i] * (1. - mix) + self.previous[i] * mix).clamp(-16., 16.)
        });
        self.phase = (self.phase + self.speed.tick() / self.rate).fract();
        output
    }
}
#[cfg(test)]
mod stereo_phaser_tests {
    use super::*;
    #[test]
    fn static_allpass_preserves_small_signal_energy_without_channel_leakage() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut p = StereoPhaser::new(rate);
            for (id, v) in [(464, 1000.), (465, 0.), (467, 0.), (468, 1.)] {
                assert!(p.control(id, v, false));
            }
            let mut energy = 0.;
            for i in 0..rate / 10 {
                let y = p.sample(if i == 0 { [0.25, 0.] } else { [0., 0.] });
                assert_eq!(y[1], 0.);
                energy += y[0] * y[0];
            }
            assert!((energy - 0.0625).abs() < 1e-9);
        }
    }
    #[test]
    fn spread_changes_modulation_without_crosstalk_and_feedback_is_bounded() {
        let mut p = StereoPhaser::new(48000);
        assert!(p.control(466, 0., false));
        let mut q = p.clone();
        assert!(q.control(466, 0.5, true));
        let mut differs = false;
        for i in 0..4800 {
            let x = (f64::from(i) * 0.22).sin() * 0.2;
            let a = p.sample([x, x]);
            assert_eq!(a[0], a[1]);
            let b = q.sample([x, x]);
            differs |= (b[0] - b[1]).abs() > 0.001;
        }
        assert!(differs);
        for (id, v) in [
            (463, 0.),
            (464, 99.),
            (465, 3.1),
            (466, -0.1),
            (467, 0.86),
            (468, 1.1),
            (999, 1.),
        ] {
            assert!(!q.control(id, v, true));
            assert!(!q.control(id, f64::NAN, false));
        }
        assert!(q.control(467, -0.85, true));
        assert!(q.control(465, 3., true));
        for _ in 0..4800 {
            assert!(
                q.sample([100., -100.])
                    .iter()
                    .all(|x| x.is_finite() && x.abs() <= 16.)
            );
        }
        assert!(q.control(468, 0., false));
        assert_eq!(q.sample([0.3, -0.2]), [0.3, -0.2]);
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

/// Two crossfaded fractional read heads shift pitch with fixed memory.
/// This is a time-domain approximation (window sidebands are possible),
/// not a transparent phase-vocoder time stretcher.
pub(crate) const PITCH_SECONDS: f64 = 0.081;
#[derive(Debug, Clone)]
pub(crate) struct PitchShift {
    rate: f64,
    lines: [crate::delay::DelayLine; 2],
    phase: f64,
    semitones: crate::ramp::Ramp,
    window_ms: f64,
    mix: crate::ramp::Ramp,
}
impl PitchShift {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            rate: f64::from(rate),
            lines: std::array::from_fn(|_| crate::delay::DelayLine::new(rate, PITCH_SECONDS)),
            phase: 0.0,
            semitones: Ramp::new(0.0),
            window_ms: 50.0,
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            147 if (-12.0..=12.0).contains(&value) => &mut self.semitones,
            148 if !live && (20.0..=80.0).contains(&value) => {
                self.window_ms = value;
                return true;
            }
            149 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|x| {
            if x.is_finite() {
                x.clamp(-16.0, 16.0)
            } else {
                0.0
            }
        });
        let ratio = (self.semitones.tick() / 12.0).exp2();
        let window = self.window_ms * self.rate / 1000.0;
        let other = (self.phase + 0.5).fract();
        let weight = (std::f64::consts::PI * self.phase).sin().powi(2);
        let mix = self.mix.tick();
        let output = [0, 1].map(|c| {
            let wet = weight * self.lines[c].read(1.0 + self.phase * window)
                + (1.0 - weight) * self.lines[c].read(1.0 + other * window);
            self.lines[c].write(dry[c]);
            dry[c] * (1.0 - mix) + wet * mix
        });
        self.phase = (self.phase + (1.0 - ratio) / window).rem_euclid(1.0);
        output
    }
}
#[cfg(test)]
mod pitch_tests {
    use super::*;
    #[test]
    fn stereo_pitch_octave_shifts_stationary_tone_without_crossfeed() {
        let rate = 48000.0;
        for (semitone, frequency) in [(12.0, 800.0), (-12.0, 200.0)] {
            let mut p = PitchShift::new(rate as u32);
            assert!(p.control(147, semitone, false));
            let mut energy = 0.0;
            let mut fundamental = (0.0, 0.0);
            for i in 0..48000 {
                let x = (std::f64::consts::TAU * 400.0 * f64::from(i) / rate).sin();
                let [l, r] = p.sample([x, 0.0]);
                assert_eq!(r, 0.0);
                if i >= 24000 {
                    energy += l * l;
                    let (sin, cos) =
                        (std::f64::consts::TAU * frequency * f64::from(i) / rate).sin_cos();
                    fundamental.0 += l * cos;
                    fundamental.1 += l * sin;
                }
            }
            let tone = 2.0 * (fundamental.0 * fundamental.0 + fundamental.1 * fundamental.1)
                / 24000.0_f64.powi(2);
            assert!(
                tone > 0.45 && tone > 0.99 * energy / 24000.0,
                "{semitone} {tone} {energy}"
            );
        }
    }
    #[test]
    fn zero_pitch_delay_and_mix_are_exact_and_window_restart_only() {
        let mut p = PitchShift::new(8000);
        assert!(p.control(148, 20.0, false));
        for i in 0..200 {
            assert_eq!(
                p.sample(if i == 0 { [0.5, -0.25] } else { [0.0; 2] }),
                if i == 81 { [0.5, -0.25] } else { [0.0; 2] }
            );
        }
        for (id, bad) in [
            (147, 12.1),
            (148, 19.0),
            (149, 1.1),
            (149, f64::NAN),
            (150, 0.0),
        ] {
            assert!(!p.control(id, bad, false));
        }
        assert!(!p.control(148, 50.0, true));
        assert!(p.control(147, 12.0, true));
        assert!(p.control(149, 0.0, true));
        for _ in 0..40 {
            p.sample([0.1, 0.2]);
        }
        assert_eq!(p.sample([0.25, -0.5]), [0.25, -0.5]);
    }
}

/// Single-sideband frequency translation with a windowed FIR Hilbert
/// transformer. Finite bandwidth and ringing are inherent to this approximation.
const HILBERT_LENGTH: usize = 127;
const HILBERT_CENTER: usize = HILBERT_LENGTH / 2;
#[derive(Debug, Clone)]
pub(crate) struct FrequencyShift {
    rate: f64,
    history: [f64; HILBERT_LENGTH],
    coefficients: [f64; HILBERT_LENGTH],
    next: usize,
    phase: f64,
    frequency: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl FrequencyShift {
    pub(crate) fn new(rate: f64) -> Self {
        use crate::ramp::Ramp;
        let coefficients = std::array::from_fn(|i| {
            let n = i as i32 - HILBERT_CENTER as i32;
            if n % 2 == 0 {
                0.0
            } else {
                let window =
                    0.5 + 0.5 * (std::f64::consts::PI * f64::from(n) / HILBERT_CENTER as f64).cos();
                2.0 * window / (std::f64::consts::PI * f64::from(n))
            }
        });
        Self {
            rate,
            history: [0.0; HILBERT_LENGTH],
            coefficients,
            next: 0,
            phase: 0.0,
            frequency: Ramp::new(0.0),
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            150 if (-2000.0..=2000.0).contains(&value) => &mut self.frequency,
            151 if (0.0..=1.0).contains(&value) => &mut self.mix,
            _ => return false,
        };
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
        self.history[self.next] = dry;
        let real = self.history[(self.next + HILBERT_LENGTH - HILBERT_CENTER) % HILBERT_LENGTH];
        let mut imaginary = 0.0;
        // Nonzero taps have even array indices (odd displacement from center).
        for i in (0..HILBERT_LENGTH).step_by(2) {
            imaginary += self.history[(self.next + HILBERT_LENGTH - i) % HILBERT_LENGTH]
                * self.coefficients[i];
        }
        self.next = (self.next + 1) % HILBERT_LENGTH;
        let (sin, cos) = (self.phase * std::f64::consts::TAU).sin_cos();
        let wet = real * cos - imaginary * sin;
        self.phase = (self.phase + self.frequency.tick() / self.rate).rem_euclid(1.0);
        let mix = self.mix.tick();
        (dry * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod frequency_shift_tests {
    use super::*;
    #[test]
    fn sideband_frequency_shift_suppresses_opposite_sideband() {
        let rate = 48000.0;
        for shift in [500.0, -500.0] {
            let mut s = FrequencyShift::new(rate);
            assert!(s.control(150, shift, false));
            let mut bins = [(0.0, 0.0); 2];
            for i in 0..48000 {
                let x = (std::f64::consts::TAU * 2000.0 * f64::from(i) / rate).sin();
                let y = s.sample(x);
                if i >= 24000 {
                    for (j, hz) in [2000.0 + shift, 2000.0 - shift].into_iter().enumerate() {
                        let (sin, cos) =
                            (std::f64::consts::TAU * hz * f64::from(i) / rate).sin_cos();
                        bins[j].0 += y * cos;
                        bins[j].1 += y * sin;
                    }
                }
            }
            let powers = bins.map(|(re, im)| 2.0 * (re * re + im * im) / 24000.0_f64.powi(2));
            assert!(
                powers[0] > 0.45 && powers[1] < powers[0] * 1e-4,
                "{powers:?}"
            );
        }
    }
    #[test]
    fn frequency_shift_zero_is_delayed_unity_and_mix_ramps() {
        let mut s = FrequencyShift::new(8000.0);
        for i in 0..256 {
            assert_eq!(
                s.sample(if i == 0 { 0.5 } else { 0.0 }),
                if i == 63 { 0.5 } else { 0.0 }
            );
        }
        assert!(s.control(150, -2000.0, true));
        assert!(s.control(151, 0.0, true));
        for _ in 0..40 {
            s.sample(0.25);
        }
        assert_eq!(s.sample(-0.5), -0.5);
        assert_eq!(s.frequency.current(), -2000.0);
        for (id, bad) in [
            (150, -2001.0),
            (150, 2001.0),
            (151, -0.1),
            (151, f64::NAN),
            (152, 0.0),
        ] {
            assert!(!s.control(id, bad, false));
        }
    }
}

/// Short stereo comb modulation. Relative depth bounds both delay taps to
/// one sample or more and under 10 ms at all supported rates.
#[derive(Debug, Clone)]
pub(crate) struct StereoFlanger {
    rate: f64,
    phase: f64,
    lines: [DelayLine; 2],
    speed: crate::ramp::Ramp,
    center: crate::ramp::Ramp,
    depth: crate::ramp::Ramp,
    spread: crate::ramp::Ramp,
    feedback: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    external: bool,
}
impl StereoFlanger {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            rate: f64::from(rate),
            phase: 0.,
            lines: std::array::from_fn(|_| DelayLine::new(rate, FLANGER_SECONDS)),
            speed: Ramp::new(0.25),
            center: Ramp::new(2.),
            depth: Ramp::new(0.5),
            spread: Ramp::new(0.5),
            feedback: Ramp::new(0.2),
            mix: Ramp::new(0.5),
            external: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            539 if (0.01..=10.).contains(&value) => &mut self.speed,
            540 if (0.5..=5.).contains(&value) => &mut self.center,
            541 if (0. ..=0.75).contains(&value) => &mut self.depth,
            542 if (0. ..=1.).contains(&value) => &mut self.spread,
            543 if (-0.9..=0.9).contains(&value) => &mut self.feedback,
            544 if (0. ..=1.).contains(&value) => &mut self.mix,
            545 if !live && (value == 0. || value == 1.) => {
                self.external = value == 1.;
                return true;
            }
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let speed = self.speed.tick();
        let center = self.center.tick() * self.rate / 1000.;
        let depth = self.depth.tick();
        let spread = self.spread.tick();
        let waves = if self.external {
            [cv.clamp(-1., 1.); 2]
        } else {
            [
                (self.phase * TAU).sin(),
                ((self.phase + spread) * TAU).sin(),
            ]
        };
        let feedback = self.feedback.tick();
        let mix = self.mix.tick();
        self.phase = (self.phase + speed / self.rate).fract();
        std::array::from_fn(|i| {
            let dry = input[i].clamp(-16., 16.);
            let wet = self.lines[i].read(center * (1. + depth * waves[i]));
            self.lines[i].write(dry + feedback * wet);
            if mix == 0. {
                dry
            } else {
                (dry + (wet - dry) * mix).clamp(-16., 16.)
            }
        })
    }
}
#[cfg(test)]
mod stereo_flanger_tests {
    use super::*;
    #[test]
    fn short_fixed_tap_negative_feedback_external_sweep_and_dry_endpoint() {
        let mut s = StereoFlanger::new(8000);
        for (id, v) in [(540, 2.), (541, 0.), (543, -0.5), (544, 1.)] {
            assert!(s.control(id, v, false));
        }
        for i in 0..=96 {
            let input = [if i == 0 { 1. } else { 0. }, if i == 3 { 0.5 } else { 0. }];
            let expected = |start: usize| {
                if i > start && (i - start).is_multiple_of(16) {
                    (-0.5_f64).powi(((i - start) / 16 - 1) as i32)
                } else {
                    0.
                }
            };
            assert_eq!(s.sample(input, 0.), [expected(0), 0.5 * expected(3)]);
        }
        let mut s = StereoFlanger::new(8000);
        for (id, v) in [(540, 2.), (541, 0.5), (543, 0.), (544, 1.), (545, 1.)] {
            assert!(s.control(id, v, false));
        }
        for i in 0..40 {
            let x = if i == 0 { 0.25 } else { 0. };
            assert_eq!(
                s.sample([x, -x], 0.5),
                if i == 20 { [0.25, -0.25] } else { [0., 0.] }
            );
        }
        assert!(s.control(544, 0., true));
        for _ in 0..40 {
            s.sample([0.25, -0.125], 1.);
        }
        assert_eq!(s.sample([0.25, -0.125], 1.), [0.25, -0.125]);
        for (id, v) in [
            (539, 0.),
            (540, 0.4),
            (541, 0.8),
            (542, 1.1),
            (543, -1.),
            (544, 1.1),
            (545, 0.5),
            (999, 0.),
        ] {
            assert!(!s.control(id, v, false));
            assert!(!s.control(id, f64::NAN, true));
        }
        assert!(!s.control(545, 0., true));
    }
}
