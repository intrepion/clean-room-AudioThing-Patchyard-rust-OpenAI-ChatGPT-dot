//! Preallocated fractional delay lines. Reads always precede the current write.
pub(crate) const MAX_DELAY_SECONDS: f64 = 2.0;
#[derive(Debug, Clone)]
pub(crate) struct DelayLine {
    buffer: Vec<f32>,
    cursor: usize,
}
impl DelayLine {
    pub(crate) fn capacity(rate: u32, seconds: f64) -> usize {
        (f64::from(rate) * seconds).ceil() as usize + 2
    }
    pub(crate) fn new(rate: u32, seconds: f64) -> Self {
        Self {
            buffer: vec![0.0; Self::capacity(rate, seconds)],
            cursor: 0,
        }
    }
    pub(crate) fn read(&self, samples: f64) -> f64 {
        let samples = samples.clamp(1.0, (self.buffer.len() - 2) as f64);
        let integer = samples.floor() as usize;
        let fraction = samples - integer as f64;
        let a = (self.cursor + self.buffer.len() - integer) % self.buffer.len();
        let b = (a + self.buffer.len() - 1) % self.buffer.len();
        f64::from(self.buffer[a]) * (1.0 - fraction) + f64::from(self.buffer[b]) * fraction
    }
    pub(crate) fn write(&mut self, sample: f64) {
        self.buffer[self.cursor] = sample.clamp(-16.0, 16.0) as f32;
        self.cursor = (self.cursor + 1) % self.buffer.len();
    }
}
/// Bounded delay-line string; external excitation plus an optional seeded
/// one-period noise burst on a rising gate. Pitch CV is in octaves.
pub(crate) const STRING_SECONDS: f64 = 0.05;
#[derive(Debug, Clone)]
pub(crate) struct PluckedString {
    line: DelayLine,
    rate: f64,
    hz: f64,
    decay: f64,
    damping: f64,
    excitation: f64,
    edge: crate::control::Edge,
    noise: crate::noise::Noise,
    remaining: u32,
    last_hz: f64,
    distance: f64,
    feedback: f64,
    previous: f64,
    pickup_position: f64,
    pickup_amount: f64,
    noise_smoothing: f64,
    noise_memory: f64,
}
impl PluckedString {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, STRING_SECONDS),
            rate: f64::from(rate),
            hz: 220.,
            decay: 1.5,
            damping: 0.5,
            excitation: 0.2,
            edge: Default::default(),
            noise: crate::noise::Noise::new(1),
            remaining: 0,
            last_hz: 0.,
            distance: 1.,
            feedback: 0.,
            previous: 0.,
            pickup_position: 0.5,
            pickup_amount: 0.,
            noise_smoothing: 0.,
            noise_memory: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            378 if (20. ..=4000.).contains(&value) => self.hz = value,
            379 if (0.05..=10.).contains(&value) => self.decay = value,
            380 if (0. ..=0.99).contains(&value) => self.damping = value,
            381 if (0. ..=1.).contains(&value) => self.excitation = value,
            642 if (0.05..=0.95).contains(&value) => self.pickup_position = value,
            643 if (0.0..=1.).contains(&value) => self.pickup_amount = value,
            644 if (0.0..=0.95).contains(&value) => {
                self.noise_smoothing = value;
                self.noise_memory = 0.;
            }
            382 if (0. ..=65535.).contains(&value) && value.fract() == 0. => {
                self.noise = crate::noise::Noise::new(value as u64)
            }
            _ => return false,
        }
        self.last_hz = 0.;
        true
    }
    pub(crate) fn sample(&mut self, external: f64, gate: f64, cv: f64) -> f64 {
        let hz = (if cv == 0. {
            self.hz
        } else {
            self.hz * cv.clamp(-10., 10.).exp2()
        })
        .clamp(20., self.rate * 0.225);
        if hz != self.last_hz {
            self.last_hz = hz;
            // Approximate low-frequency group delay of the two-tap damping filter.
            self.distance = (self.rate / hz - self.damping).max(1.);
            self.feedback = 10_f64.powf(-3. / (hz * self.decay));
        }
        if self.edge.update(gate) {
            self.remaining = (self.rate / hz).ceil() as u32;
            self.noise_memory = 0.;
        }
        let excitation = if self.remaining > 0 {
            self.remaining -= 1;
            let raw = self.noise.sample();
            let shaped = if self.noise_smoothing == 0. {
                raw
            } else {
                let softened =
                    raw * (1. - self.noise_smoothing) + self.noise_memory * self.noise_smoothing;
                self.noise_memory = softened;
                softened
            };
            shaped * self.excitation
        } else {
            0.
        };
        let delayed = self.line.read(self.distance);
        let pickup = if self.pickup_amount == 0. {
            delayed
        } else {
            delayed - self.pickup_amount * self.line.read(self.distance * self.pickup_position)
        };
        let damped = delayed * (1. - self.damping) + self.previous * self.damping;
        self.previous = delayed;
        self.line
            .write(external.clamp(-16., 16.) + excitation + damped * self.feedback);
        pickup
    }
}
#[cfg(test)]
mod string_tests {
    use super::*;
    #[test]
    fn exact_undamped_impulse_period_and_roundtrip_decay() {
        let mut s = PluckedString::new(8000);
        for (id, v) in [(378, 1000.), (379, 0.1), (380, 0.), (381, 0.)] {
            assert!(s.control(id, v));
        }
        let feedback = 10_f64.powf(-3. / 100.);
        for i in 0..81 {
            let y = s.sample(if i == 0 { 1. } else { 0. }, 0., 0.);
            let expected = if i > 0 && i % 8 == 0 {
                feedback.powi(i / 8 - 1)
            } else {
                0.
            };
            assert!((y - expected).abs() < 2e-7);
        }
        let mut s = PluckedString::new(8000);
        assert!(s.control(378, 500.));
        assert!(s.control(380, 0.));
        for i in 0..9 {
            assert_eq!(
                s.sample(if i == 0 { 1. } else { 0. }, 0., 1.),
                if i == 8 { 1. } else { 0. }
            );
        }
    }
    #[test]
    fn seeded_burst_only_on_rising_gate_and_bounded_all_rates() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut a = PluckedString::new(rate);
            assert!(a.control(378, 1000.));
            let mut b = a.clone();
            let mut c = a.clone();
            assert!(c.control(382, 4.));
            for _ in 0..128 {
                assert_eq!(a.sample(0., 0., 0.), 0.);
                assert_eq!(b.sample(0., 0., 0.), 0.);
                assert_eq!(c.sample(0., 0., 0.), 0.);
            }
            let mut differs = false;
            let mut nonzero = false;
            for i in 0..rate / 20 {
                let x = a.sample(0., 1., 0.);
                let y = b.sample(0., if i == 0 { 1. } else { 0. }, 0.);
                assert_eq!(x, y);
                nonzero |= x != 0.;
                differs |= x != c.sample(0., 1., 0.);
            }
            assert!(differs && nonzero);
            assert_eq!(a.remaining, 0);
            a.sample(0., 0., 0.);
            a.sample(0., 1., 0.);
            assert!(a.remaining > 0);
            for (id, v) in [
                (378, 19.),
                (379, 11.),
                (380, 1.),
                (381, 1.1),
                (382, 0.1),
                (999, 1.),
            ] {
                assert!(!a.control(id, v));
                assert!(!a.control(id, f64::NAN));
            }
            assert!(a.control(378, 4000.));
            assert!(a.control(380, 0.99));
            for _ in 0..1000 {
                let y = a.sample(16., 1., 10.);
                assert!(y.is_finite() && y.abs() <= 16.);
            }
            assert!(a.last_hz <= f64::from(rate) * 0.225);
        }
    }
}

/// Driven, lossy waveguide with two abstract boundary polarities.
/// Pressure explicitly opens a bounded nonlinear junction, independent of
/// external excitation. Positive/negative reflections suggest bow/reed-like
/// behavior, without modeling a particular instrument or recording.
#[derive(Debug, Clone)]
pub(crate) struct DrivenWaveguide {
    line: DelayLine,
    rate: f64,
    hz: f64,
    reflection: f64,
    damping: f64,
    drive: f64,
    strength: f64,
    reed: bool,
    previous: f64,
    pressure_coefficient: f64,
    pressure_memory: f64,
}
impl DrivenWaveguide {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, STRING_SECONDS),
            rate: f64::from(rate),
            hz: 220.,
            reflection: 0.9,
            damping: 0.25,
            drive: 3.,
            strength: 0.5,
            reed: false,
            previous: 0.,
            pressure_coefficient: 1.,
            pressure_memory: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            383 if (20. ..=4000.).contains(&value) => self.hz = value,
            384 if (0. ..=0.98).contains(&value) => self.reflection = value,
            385 if (0. ..=0.99).contains(&value) => self.damping = value,
            386 if (0.1..=8.).contains(&value) => self.drive = value,
            387 if (0. ..=1.).contains(&value) => self.strength = value,
            388 if value == 0. || value == 1. => self.reed = value == 1.,
            645 if (0.0..=500.).contains(&value) => {
                self.pressure_coefficient = if value == 0. {
                    1.
                } else {
                    -(-1000. / (value * self.rate)).exp_m1()
                };
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, excitation: f64, pressure: f64, cv: f64) -> f64 {
        let hz = (if cv == 0. {
            self.hz
        } else {
            self.hz * cv.clamp(-10., 10.).exp2()
        })
        .clamp(20., self.rate * 0.125);
        // A negative reflection takes two traversals for the same polarity.
        let period = self.rate / hz * if self.reed { 0.5 } else { 1. };
        let delayed = self.line.read((period - self.damping).max(1.));
        let damped = delayed * (1. - self.damping) + self.previous * self.damping;
        self.previous = delayed;
        let reflected = if self.reed { -damped } else { damped };
        let target = if pressure.is_finite() {
            pressure.clamp(0., 1.)
        } else {
            0.
        };
        self.pressure_memory = if self.pressure_coefficient == 1. {
            target
        } else {
            self.pressure_memory + (target - self.pressure_memory) * self.pressure_coefficient
        };
        let p = self.pressure_memory * self.strength;
        let junction = p * (self.drive * (p - reflected)).tanh();
        self.line
            .write(excitation.clamp(-16., 16.) + self.reflection * reflected + junction);
        delayed
    }
}

#[cfg(test)]
mod driven_tests {
    use super::*;
    #[test]
    fn boundary_polarity_and_pitch_set_exact_undriven_echoes() {
        for reed in [false, true] {
            let mut w = DrivenWaveguide::new(8000);
            for (id, v) in [
                (383, 500.),
                (384, 0.5),
                (385, 0.),
                (388, f64::from(u8::from(reed))),
            ] {
                assert!(w.control(id, v));
            }
            let delay = if reed { 8 } else { 16 };
            let factor = if reed { -0.5_f64 } else { 0.5 };
            for i in 0..65 {
                let out = w.sample(if i == 0 { 1. } else { 0. }, 0., 0.);
                let expected = if i > 0 && i % delay == 0 {
                    factor.powi(i / delay - 1)
                } else {
                    0.
                };
                assert_eq!(out, expected);
            }
        }
    }
    #[test]
    fn explicit_pressure_drives_a_bounded_deterministic_junction_and_decays_on_release() {
        for rate in [8000, 48000, 96000, 384000] {
            for reed in [0., 1.] {
                let mut w = DrivenWaveguide::new(rate);
                for (id, v) in [
                    (383, 1000.),
                    (384, 0.85),
                    (385, 0.25),
                    (386, 5.),
                    (387, 0.8),
                    (388, reed),
                ] {
                    assert!(w.control(id, v));
                }
                for _ in 0..64 {
                    assert_eq!(w.sample(0., 0., 0.), 0.);
                }
                let mut ref_w = w.clone();
                let mut nonzero = false;
                for _ in 0..rate / 10 {
                    let y = w.sample(0., 1., 0.);
                    assert_eq!(y, ref_w.sample(0., 1., 0.));
                    assert!(y.is_finite() && y.abs() <= 16.);
                    nonzero |= y.abs() > 0.01;
                }
                assert!(nonzero);
                let mut peak = 0_f64;
                for i in 0..rate / 2 {
                    let y = w.sample(0., 0., 0.);
                    if i >= rate / 2 - 64 {
                        peak = peak.max(y.abs());
                    }
                }
                assert!(peak < 1e-7);
                for (id, v) in [
                    (383, 19.),
                    (384, 1.),
                    (385, 1.),
                    (386, 8.1),
                    (387, 1.1),
                    (388, 0.5),
                    (999, 1.),
                ] {
                    assert!(!w.control(id, v));
                    assert!(!w.control(id, f64::NAN));
                }
                assert!(w.control(383, 4000.));
                assert!(w.control(384, 0.98));
                for _ in 0..1024 {
                    let y = w.sample(100., 4., 10.);
                    assert!(y.is_finite() && y.abs() <= 16.);
                }
            }
        }
    }
}

/// Independent cascades of integer-delay allpasses. All eight lines are
/// preallocated for the largest scale; no render-time allocation or resizing.
const DIFFUSION_TIMES: [f64; 8] = [
    0.0023, 0.0037, 0.0059, 0.0091, 0.0029, 0.0043, 0.0071, 0.0113,
];
#[derive(Debug, Clone)]
pub(crate) struct StereoDiffusion {
    lines: [DelayLine; 8],
    distances: [f64; 8],
    rate: f64,
    coefficient: f64,
    stages: usize,
    mix: f64,
}
impl StereoDiffusion {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        DIFFUSION_TIMES
            .iter()
            .map(|&s| DelayLine::capacity(rate, s * 2.) * std::mem::size_of::<f32>())
            .sum()
    }
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            lines: DIFFUSION_TIMES.map(|s| DelayLine::new(rate, s * 2.)),
            distances: DIFFUSION_TIMES.map(|s| (s * f64::from(rate)).round().max(1.)),
            rate: f64::from(rate),
            coefficient: 0.55,
            stages: 4,
            mix: 0.5,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            374 if (0.25..=2.).contains(&value) => {
                self.distances = DIFFUSION_TIMES.map(|s| (s * self.rate * value).round().max(1.))
            }
            375 if (-0.85..=0.85).contains(&value) => self.coefficient = value,
            376 if (1. ..=4.).contains(&value) && value.fract() == 0. => {
                self.stages = value as usize
            }
            377 if (0. ..=1.).contains(&value) => self.mix = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|channel| {
            let dry = input[channel].clamp(-16., 16.);
            let mut y = dry;
            for stage in 0..self.stages {
                let at = channel * 4 + stage;
                let delayed = self.lines[at].read(self.distances[at]);
                let out = delayed - self.coefficient * y;
                self.lines[at].write(y + self.coefficient * out);
                y = out.clamp(-16., 16.);
            }
            dry * (1. - self.mix) + y * self.mix
        })
    }
}
#[cfg(test)]
mod diffusion_tests {
    use super::*;
    #[test]
    fn single_stage_impulse_is_energy_preserving_and_stereo_independent() {
        let mut d = StereoDiffusion::new(8000);
        for (id, v) in [(374, 1.), (375, 0.5), (376, 1.), (377, 1.)] {
            assert!(d.control(id, v));
        }
        let distance = d.distances[0] as usize;
        let mut energy = 0.;
        for i in 0..1000 {
            let [l, r] = d.sample([if i == 0 { 1. } else { 0. }, 0.]);
            assert_eq!(r, 0.);
            energy += l * l;
            let expected = if i == 0 {
                -0.5
            } else if i % distance == 0 {
                0.75 * 0.5_f64.powi((i / distance - 1) as i32)
            } else {
                0.
            };
            assert!((l - expected).abs() < 1e-8);
        }
        assert!((energy - 1.).abs() < 1e-8);
    }
    #[test]
    fn four_stages_preserve_small_signal_energy_at_all_rates_and_bound_loud_input() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut d = StereoDiffusion::new(rate);
            for (id, v) in [(374, 2.), (375, -0.7), (376, 4.), (377, 1.)] {
                assert!(d.control(id, v));
            }
            let mut energy = [0.; 2];
            let mut nonzero = [0; 2];
            for i in 0..rate {
                let y = d.sample(if i == 0 { [0.1, 0.2] } else { [0., 0.] });
                for c in 0..2 {
                    energy[c] += y[c] * y[c];
                    nonzero[c] += usize::from(y[c].abs() > 1e-8);
                }
            }
            assert!((energy[0] - 0.01).abs() < 1e-7 && (energy[1] - 0.04).abs() < 1e-7);
            assert!(nonzero[0] > 50 && nonzero[1] > 50);
            for (id, v) in [(374, 0.), (375, 0.9), (376, 1.5), (377, 1.1), (999, 0.)] {
                assert!(!d.control(id, v));
                assert!(!d.control(id, f64::NAN));
            }
            for _ in 0..10000 {
                assert!(
                    d.sample([100., -100.])
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= 16.)
                );
            }
            assert!(d.control(377, 0.));
            assert_eq!(d.sample([0.3, -0.1]), [0.3, -0.1]);
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Delay {
    line: DelayLine,
    samples: f64,
    mix: f64,
    rate: f64,
    feedback: f64,
    damping: f64,
    memory: f64,
}
impl Delay {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, MAX_DELAY_SECONDS),
            samples: f64::from(rate) * 0.25,
            mix: 1.0,
            rate: f64::from(rate),
            feedback: 0.0,
            damping: 0.0,
            memory: 0.0,
        }
    }
    pub(crate) fn configure(&mut self, seconds: f64, mix: f64) -> bool {
        if !seconds.is_finite()
            || !(1.0 / self.rate..=MAX_DELAY_SECONDS).contains(&seconds)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.samples = seconds * self.rate;
        self.mix = mix;
        true
    }
    pub(crate) fn set_feedback(&mut self, feedback: f64, damping: f64) -> bool {
        if !feedback.is_finite()
            || !(-0.95..=0.95).contains(&feedback)
            || !damping.is_finite()
            || !(0.0..=0.99).contains(&damping)
        {
            return false;
        }
        self.feedback = feedback;
        self.damping = damping;
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let wet = self.line.read(self.samples);
        self.memory += (wet - self.memory) * (1.0 - self.damping);
        self.line.write(input + self.memory * self.feedback);
        input * (1.0 - self.mix) + wet * self.mix
    }
}

/// Frequency-tuned feedforward/feedback comb with a bounded fractional
/// history, octave CV, and independently signed coefficients.
#[derive(Debug, Clone)]
pub(crate) struct TunedComb {
    line: DelayLine,
    rate: f64,
    frequency: crate::ramp::Ramp,
    feedforward: crate::ramp::Ramp,
    feedback: crate::ramp::Ramp,
    damping: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    memory: f64,
}
impl TunedComb {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            line: DelayLine::new(rate, STRING_SECONDS),
            rate: f64::from(rate),
            frequency: Ramp::new(440.),
            feedforward: Ramp::new(-0.5),
            feedback: Ramp::new(0.5),
            damping: Ramp::new(0.1),
            mix: Ramp::new(1.),
            memory: 0.,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            458 if (20. ..=4000.).contains(&value) => &mut self.frequency,
            459 if (-1. ..=1.).contains(&value) => &mut self.feedforward,
            460 if (-0.95..=0.95).contains(&value) => &mut self.feedback,
            461 if (0. ..=0.99).contains(&value) => &mut self.damping,
            462 if (0. ..=1.).contains(&value) => &mut self.mix,
            _ => return false,
        };
        if live {
            ramp.target(value, self.rate);
        } else {
            ramp.set_now(value);
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64, cv: f64) -> f64 {
        let dry = input.clamp(-16., 16.);
        let base = self.frequency.tick();
        let hz = (if cv == 0. {
            base
        } else {
            base * cv.clamp(-10., 10.).exp2()
        })
        .clamp(20., self.rate * 0.25);
        let delayed = self.line.read(self.rate / hz);
        self.memory += (delayed - self.memory) * (1. - self.damping.tick());
        self.line.write(dry + self.memory * self.feedback.tick());
        (dry + delayed * self.feedforward.tick() * self.mix.tick()).clamp(-16., 16.)
    }
}
#[cfg(test)]
mod tuned_comb_tests {
    use super::*;
    #[test]
    fn signed_feedforward_and_feedback_match_exact_impulse_reference() {
        for (ff, fb) in [(0.5, 0.5), (-0.5, -0.5)] {
            let mut c = TunedComb::new(8000);
            for (id, v) in [(458, 1000.), (459, ff), (460, fb), (461, 0.), (462, 1.)] {
                assert!(c.control(id, v, false));
            }
            for i in 0..65 {
                let y = c.sample(if i == 0 { 1. } else { 0. }, 0.);
                let expected = if i == 0 {
                    1.
                } else if i % 8 == 0 {
                    ff * fb.powi(i / 8 - 1)
                } else {
                    0.
                };
                assert_eq!(y, expected);
            }
        }
    }
    #[test]
    fn positive_feedforward_cancels_half_frequency_and_pitch_cv_moves_notch() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut c = TunedComb::new(rate);
            for (id, v) in [(458, 500.), (459, 1.), (460, 0.), (461, 0.), (462, 1.)] {
                assert!(c.control(id, v, false));
            }
            let mut peak = 0_f64;
            for i in 0..rate / 20 {
                let x =
                    (std::f64::consts::TAU * 500. * f64::from(i) / f64::from(rate)).sin() * 0.25;
                let y = c.sample(x, 1.);
                if i >= rate / 40 {
                    peak = peak.max(y.abs());
                }
            }
            assert!(peak < 1e-7);
            for (id, v) in [
                (458, 19.),
                (459, 1.1),
                (460, 1.),
                (461, 1.),
                (462, 1.1),
                (999, 1.),
            ] {
                assert!(!c.control(id, v, true));
                assert!(!c.control(id, f64::NAN, false));
            }
            assert!(c.control(460, 0.95, true));
            for _ in 0..1024 {
                let y = c.sample(100., 10.);
                assert!(y.is_finite() && y.abs() <= 16.);
            }
            assert!(c.control(462, 0., false));
            assert_eq!(c.sample(0.1, 0.), 0.1);
        }
    }
}

/// Orthogonal cross-feedback with a bounded short allpass on each path.
/// Frozen wet history receives no injection once the transition settles.
/// Integer delay distances and an orthogonal rotation preserve small-signal
/// energy in the ideal steady-state loop; actual f32 storage is finite.
const CROSS_DIFFUSION_SECONDS: [f64; 2] = [0.0031, 0.0047];
#[derive(Debug, Clone)]
pub(crate) struct CrossFeedbackDelay {
    lines: [DelayLine; 2],
    distance: [f64; 2],
    diffusion: [DelayLine; 2],
    diffusion_distance: [f64; 2],
    rate: f64,
    feedback: f64,
    damping: f64,
    memory: [f64; 2],
    cos: f64,
    sin: f64,
    coefficient: f64,
    mix: f64,
    freeze: crate::ramp::Ramp,
}
impl CrossFeedbackDelay {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        (2 * DelayLine::capacity(rate, MAX_DELAY_SECONDS)
            + CROSS_DIFFUSION_SECONDS
                .iter()
                .map(|s| DelayLine::capacity(rate, *s))
                .sum::<usize>())
            * std::mem::size_of::<f32>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let r = f64::from(rate);
        Self {
            lines: std::array::from_fn(|_| DelayLine::new(rate, MAX_DELAY_SECONDS)),
            distance: [(0.25 * r).round(), (0.375 * r).round()],
            diffusion: CROSS_DIFFUSION_SECONDS.map(|s| DelayLine::new(rate, s)),
            diffusion_distance: CROSS_DIFFUSION_SECONDS.map(|s| (s * r).round().max(1.)),
            rate: r,
            feedback: 0.45,
            damping: 0.2,
            memory: [0.; 2],
            cos: std::f64::consts::FRAC_1_SQRT_2,
            sin: std::f64::consts::FRAC_1_SQRT_2,
            coefficient: 0.5,
            mix: 0.5,
            freeze: crate::ramp::Ramp::new(0.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        if live && id != 445 {
            return false;
        }
        match id {
            438 | 439 if (1. ..=2000.).contains(&value) => {
                self.distance[(id - 438) as usize] = (self.rate * value / 1000.).round().max(1.)
            }
            440 if (0. ..=0.95).contains(&value) => self.feedback = value,
            441 if (0. ..=1.).contains(&value) => {
                (self.sin, self.cos) = (std::f64::consts::FRAC_PI_2 * value).sin_cos();
            }
            442 if (0. ..=0.99).contains(&value) => self.damping = value,
            443 if (-0.85..=0.85).contains(&value) => self.coefficient = value,
            444 if (0. ..=1.).contains(&value) => self.mix = value,
            445 if value == 0. || value == 1. => {
                if live {
                    self.freeze.target(value, self.rate);
                } else {
                    self.freeze.set_now(value);
                }
            }
            _ => return false,
        }
        true
    }
    fn rotate(&self, [l, r]: [f64; 2]) -> [f64; 2] {
        [self.cos * l - self.sin * r, self.sin * l + self.cos * r]
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let f = self.freeze.tick();
        let wet: [f64; 2] = std::array::from_fn(|i| self.lines[i].read(self.distance[i]));
        let diffused = std::array::from_fn(|i| {
            self.memory[i] += (wet[i] - self.memory[i]) * (1. - self.damping);
            let x = self.memory[i] * (1. - f) + wet[i] * f;
            let z = self.diffusion[i].read(self.diffusion_distance[i]);
            let y = z - self.coefficient * x;
            self.diffusion[i].write(x + self.coefficient * y);
            y.clamp(-16., 16.)
        });
        let rotated = self.rotate(diffused);
        let feedback = self.feedback * (1. - f) + f;
        for i in 0..2 {
            self.lines[i].write(dry[i] * (1. - f) + rotated[i] * feedback);
        }
        std::array::from_fn(|i| (dry[i] * (1. - self.mix) + wet[i] * self.mix).clamp(-16., 16.))
    }
}
#[cfg(test)]
mod cross_delay_tests {
    use super::*;
    #[test]
    fn rotation_is_orthogonal_and_independent_times_have_exact_first_echo() {
        let mut d = CrossFeedbackDelay::new(8000);
        for i in 0..=10 {
            assert!(d.control(441, f64::from(i) / 10., false));
            let [l, r] = d.rotate([0.3, -0.4]);
            assert!((l * l + r * r - 0.25).abs() < 1e-12);
        }
        let [l, r] = d.rotate([1., 0.]);
        assert!(l.abs() < 1e-12 && (r - 1.).abs() < 1e-12);
        for (id, v) in [(438, 1.), (439, 2.), (440, 0.), (444, 1.)] {
            assert!(d.control(id, v, false));
        }
        for i in 0..33 {
            let y = d.sample(if i == 0 { [1., -0.5] } else { [0., 0.] });
            assert_eq!(
                y,
                [
                    if i == 8 { 1. } else { 0. },
                    if i == 16 { -0.5 } else { 0. }
                ]
            );
        }
    }
    #[test]
    fn freeze_transition_rejects_new_wet_injection_and_retains_history_until_release() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut d = CrossFeedbackDelay::new(rate);
            for (id, v) in [
                (438, 1.),
                (439, 2.),
                (440, 0.9),
                (441, 0.75),
                (442, 0.2),
                (443, 0.6),
                (444, 1.),
            ] {
                assert!(d.control(id, v, false));
            }
            d.sample([0.25, -0.125]);
            assert!(d.control(445, 1., true));
            for _ in 0..rate / 200 {
                d.sample([0., 0.]);
            }
            assert_eq!(d.freeze.current(), 1.);
            let mut b = d.clone();
            let mut energy = 0.;
            for _ in 0..rate / 5 {
                let y = d.sample([1., -1.]);
                assert_eq!(y, b.sample([0., 0.]));
                energy += y[0] * y[0] + y[1] * y[1];
            }
            assert!(energy > 1e-6);
            assert!(d.control(445, 0., true));
            let mut peak = 0_f64;
            for i in 0..rate {
                let y = d.sample([0., 0.]);
                if i >= rate - 64 {
                    peak = peak.max(y[0].abs()).max(y[1].abs());
                }
            }
            assert!(peak < 0.001);
            for (id, v) in [
                (438, 0.),
                (439, 2001.),
                (440, 1.),
                (441, 1.1),
                (442, 1.),
                (443, 0.9),
                (444, -0.1),
                (445, 0.5),
                (999, 1.),
            ] {
                assert!(!d.control(id, v, false));
                assert!(!d.control(id, f64::NAN, false));
            }
            assert!(!d.control(440, 0.3, true));
        }
    }
}

/// Stereo delay with independent times and a linked wet-only ducking envelope.
/// Unattenuated echoes feed back, so ducking never erases the delay history.
#[derive(Debug, Clone)]
pub(crate) struct DuckingStereoDelay {
    delays: [Delay; 2],
    rate: f64,
    feedback: f64,
    damping: f64,
    mix: f64,
    threshold: f64,
    depth: f64,
    attack: f64,
    release: f64,
    duck_db: f64,
    external: bool,
}
impl DuckingStereoDelay {
    fn coefficient(seconds: f64, rate: f64) -> f64 {
        if seconds == 0. {
            1.
        } else {
            -(-1. / (seconds * rate)).exp_m1()
        }
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut delays = [Delay::new(rate), Delay::new(rate)];
        let _ = delays[0].configure(0.25, 1.);
        let _ = delays[1].configure(0.375, 1.);
        for d in &mut delays {
            let _ = d.set_feedback(0.35, 0.2);
        }
        let rate = f64::from(rate);
        Self {
            delays,
            rate,
            feedback: 0.35,
            damping: 0.2,
            mix: 0.5,
            threshold: 10_f64.powf(-24. / 20.),
            depth: 18.,
            attack: Self::coefficient(0.01, rate),
            release: Self::coefficient(0.2, rate),
            duck_db: 0.,
            external: false,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            428 | 429 if (1. ..=2000.).contains(&value) => {
                return self.delays[(id - 428) as usize].configure(value / 1000., 1.);
            }
            430 if (-0.95..=0.95).contains(&value) => {
                self.feedback = value;
                for d in &mut self.delays {
                    let _ = d.set_feedback(self.feedback, self.damping);
                }
            }
            431 if (0. ..=0.99).contains(&value) => {
                self.damping = value;
                for d in &mut self.delays {
                    let _ = d.set_feedback(self.feedback, self.damping);
                }
            }
            432 if (0. ..=1.).contains(&value) => self.mix = value,
            433 if (-80. ..=0.).contains(&value) => self.threshold = 10_f64.powf(value / 20.),
            434 if (0. ..=60.).contains(&value) => self.depth = value,
            435 if (0. ..=2.).contains(&value) => self.attack = Self::coefficient(value, self.rate),
            436 if (0. ..=2.).contains(&value) => {
                self.release = Self::coefficient(value, self.rate)
            }
            437 if value == 0. || value == 1. => self.external = value == 1.,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], sidechain: f64) -> [f64; 2] {
        let dry = input.map(|v| v.clamp(-16., 16.));
        let peak = if self.external {
            sidechain.abs()
        } else {
            dry[0].abs().max(dry[1].abs())
        };
        let target = ((peak - self.threshold) / self.threshold).clamp(0., 1.) * self.depth;
        let alpha = if target > self.duck_db {
            self.attack
        } else {
            self.release
        };
        self.duck_db = (self.duck_db + (target - self.duck_db) * alpha).clamp(0., self.depth);
        let gain = 10_f64.powf(-self.duck_db / 20.);
        std::array::from_fn(|i| {
            (dry[i] * (1. - self.mix) + self.delays[i].sample(dry[i]) * self.mix * gain)
                .clamp(-16., 16.)
        })
    }
}
#[cfg(test)]
mod ducking_tests {
    use super::*;
    #[test]
    fn ducking_changes_only_wet_echo_and_preserves_feedback_history() {
        let mut d = DuckingStereoDelay::new(8000);
        for (id, v) in [
            (428, 1.),
            (429, 2.),
            (430, 0.5),
            (431, 0.),
            (432, 1.),
            (433, -20.),
            (434, 20.),
            (435, 0.),
            (436, 0.),
            (437, 1.),
        ] {
            assert!(d.control(id, v));
        }
        for i in 0..33 {
            let dry = if i == 0 { [1., -0.5] } else { [0., 0.] };
            let got = d.sample(dry, if i == 8 { 1. } else { 0. });
            let left = if i == 8 {
                0.1
            } else if i > 0 && i % 8 == 0 {
                0.5_f64.powi(i / 8 - 1)
            } else {
                0.
            };
            let right = if i > 0 && i % 16 == 0 {
                -0.5 * 0.5_f64.powi(i / 16 - 1)
            } else {
                0.
            };
            assert!((got[0] - left).abs() < 1e-12 && (got[1] - right).abs() < 1e-12);
        }
        assert!(d.control(432, 0.));
        assert_eq!(d.sample([0.2, -0.1], 1.), [0.2, -0.1]);
    }
    #[test]
    fn attack_release_are_rate_scaled_and_internal_detector_is_linked() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut d = DuckingStereoDelay::new(rate);
            for (id, v) in [(433, -20.), (434, 20.), (435, 0.01), (436, 0.02)] {
                assert!(d.control(id, v));
            }
            for _ in 0..rate / 100 {
                d.sample([0., 1.], 0.);
            }
            let rise = 20. * (1. - (-1_f64).exp());
            assert!((d.duck_db - rise).abs() < 1e-10);
            for _ in 0..rate / 50 {
                d.sample([0., 0.], 1.);
            }
            assert!((d.duck_db - rise * (-1_f64).exp()).abs() < 1e-10);
            for (id, v) in [
                (428, 0.),
                (429, 2001.),
                (430, 1.),
                (431, 1.),
                (432, -0.1),
                (433, -81.),
                (434, 61.),
                (435, 3.),
                (436, -1.),
                (437, 0.5),
                (999, 1.),
            ] {
                assert!(!d.control(id, v));
                assert!(!d.control(id, f64::NAN));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_delay_impulse_and_ring_wrap() {
        let mut line = DelayLine::new(8000, 0.001);
        let mut values = Vec::new();
        for i in 0..25 {
            values.push(line.read(2.5));
            line.write(if i == 0 || i == 13 { 1.0 } else { 0.0 });
        }
        for (i, x) in values.into_iter().enumerate() {
            assert_eq!(
                x,
                if [2, 3, 15, 16].contains(&i) {
                    0.5
                } else {
                    0.0
                }
            );
        }
    }
    #[test]
    fn feedback_impulses_decay_and_damping_spreads_repeats() {
        let mut d = Delay::new(8000);
        d.configure(2.0 / 8000.0, 1.0);
        assert!(d.set_feedback(0.5, 0.0));
        assert!(!d.set_feedback(1.0, 0.0));
        assert!(!d.set_feedback(0.5, f64::NAN));
        for i in 0..12 {
            let actual = d.sample(if i == 0 { 1.0 } else { 0.0 });
            let want = if i >= 2 && i % 2 == 0 {
                0.5_f64.powi(i / 2 - 1)
            } else {
                0.0
            };
            assert_eq!(actual, want);
        }
        let mut d = Delay::new(8000);
        d.configure(2.0 / 8000.0, 1.0);
        d.set_feedback(0.5, 0.5);
        for (i, want) in [0.0, 0.0, 1.0, 0.0, 0.25, 0.125].into_iter().enumerate() {
            assert_eq!(d.sample(if i == 0 { 1.0 } else { 0.0 }), want);
        }
        d.set_feedback(-0.95, 0.99);
        assert!((0..10000).all(|_| d.sample(100.0).abs() <= 16.0));
    }

    #[test]
    fn delay_time_mix_and_invalid_edits() {
        let mut d = Delay::new(8000);
        assert!(d.configure(2.0 / 8000.0, 0.75));
        assert!(!d.configure(0.0, 0.75));
        assert!(!d.configure(0.5, f64::NAN));
        for (x, want) in [(1.0, 0.25), (0.0, 0.0), (0.0, 0.75), (0.0, 0.0)] {
            assert_eq!(d.sample(x), want);
        }
    }
}

/// Four feedforward taps share one fractional delay line. Independent signed
/// gains preserve authored polarity; only the final output is bounded.
#[derive(Debug, Clone)]
pub(crate) struct MultiTap {
    line: DelayLine,
    rate: f64,
    times: [crate::ramp::Ramp; 4],
    levels: [crate::ramp::Ramp; 4],
    mix: crate::ramp::Ramp,
    sync_mode: u8,
    local_bpm: f64,
    divisions: [usize; 4],
    synced_times: [crate::ramp::Ramp; 4],
    last_bpm: Option<f64>,
}
impl MultiTap {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        Self {
            line: DelayLine::new(rate, MAX_DELAY_SECONDS),
            rate: f64::from(rate),
            times: [125., 250., 375., 500.].map(Ramp::new),
            levels: [0.5, 0.35, 0.25, 0.15].map(Ramp::new),
            mix: Ramp::new(1.0),
            sync_mode: 0,
            local_bpm: 120.0,
            divisions: [2, 4, 5, 6],
            synced_times: [125., 250., 375., 500.].map(Ramp::new),
            last_bpm: None,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            120..=127 if id.is_multiple_of(2) && (1.0..=2000.0).contains(&value) => {
                &mut self.times[((id - 120) / 2) as usize]
            }
            120..=127 if !id.is_multiple_of(2) && (-1.0..=1.0).contains(&value) => {
                &mut self.levels[((id - 120) / 2) as usize]
            }
            128 if (0.0..=1.0).contains(&value) => &mut self.mix,
            129 if (20.0..=300.0).contains(&value) => {
                self.local_bpm = value;
                return true;
            }
            130 if !live && (0.0..=2.0).contains(&value) && value.fract() == 0.0 => {
                self.sync_mode = value as u8;
                self.last_bpm = None;
                return true;
            }
            131..=134 if !live && (0.0..=10.0).contains(&value) && value.fract() == 0.0 => {
                self.divisions[(id - 131) as usize] = value as usize;
                self.last_bpm = None;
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
    pub(crate) fn sample(&mut self, input: f64, transport_bpm: f64) -> f64 {
        const BEATS: [f64; 11] = [
            0.125,
            1.0 / 6.0,
            0.25,
            1.0 / 3.0,
            0.5,
            0.75,
            1.0,
            1.5,
            2.0,
            3.0,
            4.0,
        ];
        if self.sync_mode != 0 {
            let bpm = if self.sync_mode == 1 {
                self.local_bpm
            } else {
                transport_bpm.clamp(20.0, 300.0)
            };
            if self.last_bpm != Some(bpm) {
                for (i, time) in self.synced_times.iter_mut().enumerate() {
                    let ms = (60000.0 * BEATS[self.divisions[i]] / bpm).clamp(1.0, 2000.0);
                    if self.last_bpm.is_some() {
                        time.target(ms, self.rate);
                    } else {
                        time.set_now(ms);
                    }
                }
                self.last_bpm = Some(bpm);
            }
        }

        let dry = if input.is_finite() {
            input.clamp(-16.0, 16.0)
        } else {
            0.0
        };
        let times = if self.sync_mode == 0 {
            &mut self.times
        } else {
            &mut self.synced_times
        };
        let wet = times
            .iter_mut()
            .zip(&mut self.levels)
            .map(|(time, gain)| self.line.read(time.tick() * self.rate / 1000.0) * gain.tick())
            .sum::<f64>();
        self.line.write(dry);
        let mix = self.mix.tick();
        (dry * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod multi_tap_tests {
    use super::*;
    #[test]
    fn tempo_sync_uses_exact_subdivision_and_glides_on_bpm_changes() {
        for (mode, bpm, transport, expected) in [(1.0, 120.0, 90.0, 2000), (2.0, 120.0, 60.0, 4000)]
        {
            let mut d = MultiTap::new(8000);
            for (id, v) in [
                (129, bpm),
                (130, mode),
                (131, 4.0),
                (121, 1.0),
                (123, 0.0),
                (125, 0.0),
                (127, 0.0),
            ] {
                assert!(d.control(id, v, false));
            }
            for i in 0..expected + 2 {
                assert_eq!(
                    d.sample(if i == 0 { 1.0 } else { 0.0 }, transport),
                    f64::from(i == expected)
                );
            }
            let old = d.synced_times[0].current();
            if mode == 1.0 {
                assert!(d.control(129, 240.0, true));
            }
            d.sample(0.0, 120.0);
            assert!((d.synced_times[0].current() - old).abs() > 0.0);
            for _ in 1..40 {
                d.sample(0.0, 120.0);
            }
            assert_eq!(
                d.synced_times[0].current(),
                if mode == 1.0 { 125.0 } else { 250.0 }
            );
        }
        let mut d = MultiTap::new(8000);
        assert!(
            d.control(130, 1.0, false)
                && d.control(129, 20.0, false)
                && d.control(131, 10.0, false)
        );
        d.sample(0.0, 120.0);
        assert_eq!(d.synced_times[0].current(), 2000.0);
        assert!(!d.control(130, 0.0, true));
        assert!(!d.control(131, 2.0, true));
    }

    #[test]
    fn multi_tap_signed_impulses_overlap_and_fractional_times_are_exact() {
        let mut d = MultiTap::new(8000);
        for (id, value) in [
            (120, 1.0),
            (121, 0.5),
            (122, 2.0),
            (123, -0.25),
            (124, 2.0),
            (125, 0.125),
            (126, 3.0625),
            (127, 0.5),
        ] {
            assert!(d.control(id, value, false));
        }
        for i in 0..48 {
            let expected = match i {
                8 => 0.5,
                16 => -0.125,
                24 | 25 => 0.25,
                _ => 0.0,
            };
            assert_eq!(d.sample(if i == 0 { 1.0 } else { 0.0 }, 120.0), expected);
        }
        for (id, bad) in [
            (119, 1.0),
            (120, 0.0),
            (120, 2001.0),
            (121, 1.1),
            (123, -1.1),
            (128, f64::NAN),
            (129, 0.0),
            (130, 1.5),
            (131, 11.0),
        ] {
            assert!(!d.control(id, bad, false));
        }
        assert!(d.control(120, 1000.0, true));
        assert!(d.control(121, -1.0, true));
        assert!(d.control(128, 0.0, true));
        for _ in 0..40 {
            d.sample(0.25, 120.0);
        }
        assert_eq!(d.times[0].current(), 1000.0);
        assert_eq!(d.levels[0].current(), -1.0);
        assert_eq!(d.sample(0.125, 120.0), 0.125);
    }
}

/// Two preallocated windows: capture the current window and play the
/// preceding window backwards. Window-size changes require stopped playback.
#[derive(Debug, Clone)]
pub(crate) struct ReverseEcho {
    capture: Vec<f32>,
    playback: Vec<f32>,
    rate: f64,
    length: usize,
    cursor: usize,
    fade: usize,
    feedback: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
}
impl ReverseEcho {
    pub(crate) fn new(rate: u32) -> Self {
        use crate::ramp::Ramp;
        let capacity = DelayLine::capacity(rate, MAX_DELAY_SECONDS);
        Self {
            capture: vec![0.0; capacity],
            playback: vec![0.0; capacity],
            rate: f64::from(rate),
            length: (f64::from(rate) * 0.25).round() as usize,
            cursor: 0,
            fade: (f64::from(rate) * 0.005).round() as usize,
            feedback: Ramp::new(0.0),
            mix: Ramp::new(1.0),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            135 if !live && (50.0..=2000.0).contains(&value) => {
                self.length = (self.rate * value / 1000.0).round() as usize;
                self.cursor = 0;
                self.capture.fill(0.0);
                self.playback.fill(0.0);
                return true;
            }
            136 if !live && (0.0..=10.0).contains(&value) => {
                self.fade = (self.rate * value / 1000.0).round() as usize;
                return true;
            }
            137 if (-0.9..=0.9).contains(&value) => &mut self.feedback,
            138 if (0.0..=1.0).contains(&value) => &mut self.mix,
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
        let fade = if self.fade == 0 {
            1.0
        } else {
            (self.cursor.min(self.length - 1 - self.cursor) as f64 / self.fade as f64).min(1.0)
        };
        let wet = f64::from(self.playback[self.length - 1 - self.cursor]) * fade;
        self.capture[self.cursor] = (dry + wet * self.feedback.tick()).clamp(-16.0, 16.0) as f32;
        self.cursor += 1;
        if self.cursor == self.length {
            std::mem::swap(&mut self.capture, &mut self.playback);
            self.cursor = 0;
        }
        let mix = self.mix.tick();
        (dry * (1.0 - mix) + wet * mix).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod reverse_tests {
    use super::*;
    #[test]
    fn reverse_echo_reverses_exact_windows_and_feedback_repeats_with_polarity() {
        let mut r = ReverseEcho::new(8000);
        assert!(r.control(135, 50.0, false));
        assert!(r.control(136, 0.0, false));
        assert!(r.control(137, -0.5, false));
        for i in 0..400 {
            assert_eq!(r.sample(f64::from(i) / 512.0), 0.0);
        }
        for i in 0..400 {
            assert_eq!(r.sample(0.0), f64::from(399 - i) / 512.0);
        }
        for i in 0..400 {
            assert_eq!(r.sample(0.0), -0.5 * f64::from(i) / 512.0);
        }
        assert!(!r.control(135, 49.0, false));
        assert!(!r.control(135, 100.0, true));
        assert!(!r.control(136, 5.0, true));
        assert!(!r.control(137, 0.91, false));
        assert!(!r.control(138, f64::NAN, false));
        assert!(r.control(135, 100.0, false));
        assert_eq!(r.sample(0.0), 0.0);
    }
    #[test]
    fn reverse_echo_edges_are_windowed_and_dry_endpoint_is_exact() {
        let mut r = ReverseEcho::new(8000);
        assert!(r.control(135, 50.0, false));
        assert!(r.control(136, 2.0, false));
        for _ in 0..400 {
            r.sample(1.0);
        }
        for i in 0..400 {
            assert_eq!(r.sample(0.0), (i.min(399 - i) as f64 / 16.0).min(1.0));
        }
        assert!(r.control(138, 0.0, true));
        for _ in 0..40 {
            r.sample(0.5);
        }
        assert_eq!(r.sample(-0.25), -0.25);
    }
}

pub(crate) const PRECEDENCE_SECONDS: f64 = 0.04;
/// Signed inter-channel delay, interpolating even below one sample from the
/// current dry frame. An optional original-mid anchor trades width for a
/// stable mono component in the wet signal.
#[derive(Debug, Clone)]
pub(crate) struct StereoPrecedence {
    rate: f64,
    lines: [DelayLine; 2],
    shift: crate::ramp::Ramp,
    mix: crate::ramp::Ramp,
    anchor: crate::ramp::Ramp,
}
impl StereoPrecedence {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            lines: std::array::from_fn(|_| DelayLine::new(rate, PRECEDENCE_SECONDS)),
            shift: crate::ramp::Ramp::new(12.),
            mix: crate::ramp::Ramp::new(0.5),
            anchor: crate::ramp::Ramp::new(0.),
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let ramp = match id {
            536 if (-40. ..=40.).contains(&value) => &mut self.shift,
            537 if (0. ..=1.).contains(&value) => &mut self.mix,
            538 if (0. ..=1.).contains(&value) => &mut self.anchor,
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
        let dry = input.map(|x| x.clamp(-16., 16.));
        let signed = self.shift.tick() * self.rate / 1000.;
        let delays = [(-signed).max(0.), signed.max(0.)];
        let mix = self.mix.tick();
        let anchor = self.anchor.tick();
        let mid = (dry[0] + dry[1]) * 0.5;
        std::array::from_fn(|i| {
            let offset = delays[i];
            let shifted = if offset < 1. {
                dry[i] * (1. - offset) + self.lines[i].read(1.) * offset
            } else {
                self.lines[i].read(offset)
            };
            self.lines[i].write(dry[i]);
            let wet = shifted + (mid - shifted) * anchor;
            if mix == 0. {
                dry[i]
            } else {
                (dry[i] + (wet - dry[i]) * mix).clamp(-16., 16.)
            }
        })
    }
}
#[cfg(test)]
mod stereo_precedence_tests {
    use super::*;
    #[test]
    fn signed_channel_impulse_fractional_subsample_and_anchor_are_exact() {
        for shift in [-2., 2.] {
            let mut s = StereoPrecedence::new(8000);
            assert!(s.control(536, shift, false));
            assert!(s.control(537, 1., false));
            for i in 0..=20 {
                let input = if i == 0 { [0.25, -0.5] } else { [0., 0.] };
                let want = if shift < 0. {
                    [
                        if i == 16 { 0.25 } else { 0. },
                        if i == 0 { -0.5 } else { 0. },
                    ]
                } else {
                    [
                        if i == 0 { 0.25 } else { 0. },
                        if i == 16 { -0.5 } else { 0. },
                    ]
                };
                assert_eq!(s.sample(input), want);
            }
        }
        let mut s = StereoPrecedence::new(8000);
        assert!(s.control(536, 0.0625, false));
        assert!(s.control(537, 1., false));
        assert_eq!(s.sample([0.25, -0.5]), [0.25, -0.25]);
        assert_eq!(s.sample([0., 0.]), [0., -0.25]);
        assert!(s.control(538, 1., false));
        assert_eq!(s.sample([0.25, -0.5]), [-0.125, -0.125]);
        assert!(s.control(537, 0., true));
        for _ in 0..40 {
            s.sample([0.25, -0.5]);
        }
        assert_eq!(s.sample([0.25, -0.5]), [0.25, -0.5]);
        for (id, v) in [(536, -40.1), (537, 1.1), (538, -0.1), (999, 0.)] {
            assert!(!s.control(id, v, false));
            assert!(!s.control(id, f64::NAN, true));
        }
    }
}

#[cfg(test)]
mod pickup_tests {
    use super::*;
    #[test]
    fn differential_pickup_changes_output_but_never_the_string_loop() {
        let mut a = PluckedString::new(8000);
        for (id, v) in [(378, 1000.), (379, 0.1), (380, 0.), (381, 0.)] {
            assert!(a.control(id, v));
        }
        let mut b = a.clone();
        assert!(b.control(642, 0.5));
        assert!(b.control(643, 1.));
        assert!(!b.control(642, 0.));
        assert!(!b.control(643, 1.1));
        assert!(!b.control(643, f64::NAN));
        let feedback = 10_f64.powf(-3. / 100.);
        for i in 0..32 {
            let input = if i == 0 { 1. } else { 0. };
            let dry = a.sample(input, 0., 0.);
            let color = b.sample(input, 0., 0.);
            let difference = if i >= 4 && (i - 4) % 8 == 0 {
                -feedback.powi((i - 4) / 8)
            } else {
                0.
            };
            assert!((color - dry - difference).abs() < 2e-7);
            assert_eq!(a.line.buffer, b.line.buffer);
            assert_eq!(a.line.cursor, b.line.cursor);
        }
    }
}

#[cfg(test)]
mod pluck_color_tests {
    use super::*;
    #[test]
    fn seeded_color_smooths_each_excitation_sample_and_resets_on_retrigger() {
        let mut neutral = PluckedString::new(8000);
        assert!(neutral.control(378, 1000.));
        assert!(neutral.control(380, 0.));
        assert!(neutral.control(381, 1.));
        assert!(neutral.control(382, 42.));
        let mut colored = neutral.clone();
        assert!(colored.control(644, 0.75));
        assert!(!colored.control(644, 0.96));
        let mut noise = crate::noise::Noise::new(42);
        let mut memory = 0.;
        for i in 0..8 {
            let raw = noise.sample();
            memory = raw * 0.25 + memory * 0.75;
            neutral.sample(0., 1., 0.);
            colored.sample(0., 1., 0.);
            assert!((f64::from(neutral.line.buffer[i]) - raw).abs() < 1e-7);
            assert!((f64::from(colored.line.buffer[i]) - memory).abs() < 1e-7);
        }
        colored.sample(0., 0., 0.);
        let raw = noise.sample();
        colored.sample(0., 1., 0.);
        assert!((colored.noise_memory - raw * 0.25).abs() < 1e-12);
    }
}

#[cfg(test)]
mod pressure_smoothing_tests {
    use super::*;
    #[test]
    fn pressure_envelope_has_rate_correct_attack_release_and_exact_zero_time() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut w = DrivenWaveguide::new(rate);
            let mut base = w.clone();
            assert!(w.control(645, 10.));
            assert!(!w.control(645, 501.));
            assert!(!w.control(645, f64::NAN));
            let count = rate / 100;
            for _ in 0..count {
                assert!(w.sample(0., 1., 0.).is_finite());
            }
            let expected = 1. - (-1_f64).exp();
            assert!((w.pressure_memory - expected).abs() < 1e-12);
            for _ in 0..count {
                assert!(w.sample(0., 0., 0.).is_finite());
            }
            assert!((w.pressure_memory - expected * (-1_f64).exp()).abs() < 1e-12);
            let mut same = base.clone();
            assert!(same.control(645, 0.));
            for i in 0..256 {
                let p = if i < 128 { 0.7 } else { 0. };
                assert_eq!(base.sample(0., p, 0.), same.sample(0., p, 0.));
            }
            assert!(w.sample(0., f64::NAN, 0.).is_finite());
        }
    }
}

/// Two coupled, independently tuned delay-line resonators. The two returning
/// signals are read before either write; an absolute-sum-bounded matrix cannot
/// introduce feedback gain. Only the preallocated delay buffers hold history.
#[derive(Debug, Clone)]
pub(crate) struct CoupledStrings {
    lines: [DelayLine; 2],
    rate: f64,
    hz: [f64; 2],
    decay: f64,
    right_decay_ratio: f64,
    right_damping_bias: f64,
    coupling: f64,
    cross_inverted: bool,
    damping: f64,
    last_hz: [f64; 2],
    distances: [f64; 2],
    feedback: [f64; 2],
    previous: [f64; 2],
}
impl CoupledStrings {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            lines: std::array::from_fn(|_| DelayLine::new(rate, STRING_SECONDS)),
            rate: f64::from(rate),
            hz: [220., 330.],
            decay: 1.5,
            right_decay_ratio: 1.,
            right_damping_bias: 0.,
            coupling: 0.15,
            cross_inverted: false,
            damping: 0.25,
            last_hz: [0.; 2],
            distances: [1.; 2],
            feedback: [0.; 2],
            previous: [0.; 2],
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            646 | 647 if (20.0..=4000.).contains(&value) => self.hz[(id - 646) as usize] = value,
            648 if (0.05..=10.).contains(&value) => self.decay = value,
            649 if (0.0..=0.5).contains(&value) => self.coupling = value,
            650 if (0.0..=0.99).contains(&value) => self.damping = value,
            651 if value == 0. || value == 1. => self.cross_inverted = value == 1.,
            652 if (0.25..=4.).contains(&value) => self.right_decay_ratio = value,
            653 if (-0.5..=0.5).contains(&value) => self.right_damping_bias = value,
            _ => return false,
        }
        self.last_hz = [0.; 2];
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2], cv: f64) -> [f64; 2] {
        let multiplier = if cv.is_finite() && cv != 0. {
            cv.clamp(-10., 10.).exp2()
        } else {
            1.
        };
        let damping = [
            self.damping,
            (self.damping + self.right_damping_bias).clamp(0., 0.99),
        ];
        for (c, base) in self.hz.iter().copied().enumerate() {
            let hz = (base * multiplier).clamp(20., self.rate * 0.225);
            if hz != self.last_hz[c] {
                self.last_hz[c] = hz;
                self.distances[c] = (self.rate / hz - damping[c]).max(1.);
                let decay = if c == 0 {
                    self.decay
                } else {
                    (self.decay * self.right_decay_ratio).clamp(0.05, 10.)
                };
                self.feedback[c] = 10_f64.powf(-3. / (hz * decay));
            }
        }
        let delayed = std::array::from_fn(|c| self.lines[c].read(self.distances[c]));
        let damped: [f64; 2] =
            std::array::from_fn(|c| delayed[c] * (1. - damping[c]) + self.previous[c] * damping[c]);
        self.previous = delayed;
        let cross = if self.cross_inverted {
            -self.coupling
        } else {
            self.coupling
        };
        for (c, external) in input.into_iter().enumerate() {
            let mixed = damped[c] * (1. - self.coupling) + damped[1 - c] * cross;
            let x = if external.is_finite() {
                external.clamp(-16., 16.)
            } else {
                0.
            };
            self.lines[c].write(x + self.feedback[c] * mixed);
        }
        delayed
    }
}
#[cfg(test)]
mod coupling_tests {
    use super::*;
    #[test]
    fn two_resonators_are_independent_at_zero_and_transfer_energy_at_known_times() {
        let mut coupled = CoupledStrings::new(8000);
        for (id, v) in [(646, 1000.), (647, 500.), (648, 0.1), (649, 0.5), (650, 0.)] {
            assert!(coupled.control(id, v));
        }
        let mut independent = coupled.clone();
        assert!(independent.control(649, 0.));
        assert!(!independent.control(649, 0.51));
        let ga = 10_f64.powf(-3. / 100.);
        let gb = 10_f64.powf(-3. / 50.);
        for i in 0..40 {
            let x = [if i == 0 { 1. } else { 0. }, 0.];
            let a = coupled.sample(x, 0.);
            let b = independent.sample(x, 0.);
            assert_eq!(b[1], 0.);
            if i == 8 {
                assert_eq!(a, [1., 0.]);
            }
            if i == 16 {
                assert!((a[0] - ga * 0.5).abs() < 1e-7);
                assert_eq!(a[1], 0.);
            }
            if i == 24 {
                assert!((a[1] - gb * 0.5).abs() < 1e-7);
            }
        }
    }
    #[test]
    fn coupled_string_feedback_remains_finite_at_extreme_rates_and_inputs() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut s = CoupledStrings::new(rate);
            assert!(s.control(648, 10.));
            assert!(s.control(649, 0.5));
            assert!(s.control(650, 0.99));
            for i in 0..4096 {
                let out = s.sample([16., -16.], if i % 2 == 0 { 10. } else { -10. });
                assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 16.));
            }
        }
    }
}

#[cfg(test)]
mod coupling_polarity_tests {
    use super::*;
    #[test]
    fn inverted_coupling_reverses_cross_path_and_retains_self_path() {
        let mut a = CoupledStrings::new(8000);
        for (id, v) in [(646, 1000.), (647, 500.), (650, 0.), (649, 0.5)] {
            assert!(a.control(id, v));
        }
        let mut b = a.clone();
        assert!(b.control(651, 1.));
        assert!(!b.control(651, 0.5));
        for i in 0..96 {
            let x = [if i == 0 { 1. } else { 0. }, 0.];
            let p = a.sample(x, 0.);
            let q = b.sample(x, 0.);
            assert_eq!(p[0], q[0]);
            assert_eq!(p[1], -q[1]);
            if i == 24 {
                assert!(p[1] > 0.);
            }
        }
    }
}

#[cfg(test)]
mod coupled_decay_tests {
    use super::*;
    #[test]
    fn right_decay_and_damping_are_independent_and_bounded() {
        let mut a = CoupledStrings::new(8000);
        for (id, v) in [
            (646, 1000.),
            (647, 1000.),
            (648, 0.1),
            (649, 0.),
            (650, 0.),
            (652, 2.),
        ] {
            assert!(a.control(id, v));
        }
        let mut b = a.clone();
        assert!(b.control(653, 0.5));
        assert!(!b.control(652, 0.1));
        assert!(!b.control(653, 0.51));
        let gains = [10_f64.powf(-3. / 100.), 10_f64.powf(-3. / 200.)];
        let mut right_differs = false;
        for i in 0..80 {
            let x = [if i == 0 { 1. } else { 0. }; 2];
            let p = a.sample(x, 0.);
            let q = b.sample(x, 0.);
            assert_eq!(p[0], q[0]);
            right_differs |= p[1] != q[1];
            if i > 0 && i % 8 == 0 {
                for c in 0..2 {
                    assert!((p[c] - gains[c].powi(i / 8 - 1)).abs() < 2e-7);
                }
            }
        }
        assert!(right_differs);
        assert_eq!(b.distances, [8., 7.5]);
        assert!(b.control(648, 10.));
        assert!(b.control(652, 4.));
        b.sample([0.; 2], 0.);
        assert_eq!(b.feedback[0], b.feedback[1]);
    }
}
