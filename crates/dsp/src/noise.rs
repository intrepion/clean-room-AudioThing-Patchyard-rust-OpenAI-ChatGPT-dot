//! Independent reproducible white-noise streams; never use system randomness in render.
#[derive(Debug, Clone)]
pub(crate) struct Noise(u64);
impl Noise {
    pub(crate) fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e3779b97f4a7c15 } else { seed })
    }
    pub(crate) fn sample(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        // Convert the high 53 bits to [0,1), then center on zero.
        (x >> 11) as f64 * (1.0 / 4503599627370496.0) - 1.0
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn white_noise_is_reproducible_bounded_and_centered() {
        let mut a = Noise::new(72);
        let mut b = a.clone();
        let mut other = Noise::new(73);
        let mut sum = 0.0;
        let mut differing = 0;
        for _ in 0..100_000 {
            let x = a.sample();
            assert_eq!(x, b.sample());
            assert!((-1.0..1.0).contains(&x));
            sum += x;
            differing += usize::from(x != other.sample());
        }
        assert!(differing > 99_990);
        assert!((sum / 100_000.0).abs() < 0.01);
        assert_ne!(Noise::new(0).sample(), -1.0);
    }
}

/// Approximate pink noise via a bounded octave-rate random source bank.
/// A counter selects the single held band that changes per output frame.
#[derive(Debug, Clone)]
pub(crate) struct PinkNoise {
    noise: Noise,
    bands: [f64; 16],
    counter: u16,
    sum: f64,
}
impl PinkNoise {
    pub(crate) fn new(seed: u64) -> Self {
        let mut noise = Noise::new(seed);
        let bands = std::array::from_fn(|_| noise.sample());
        Self {
            noise,
            bands,
            counter: 0,
            sum: bands.iter().sum(),
        }
    }
    pub(crate) fn sample(&mut self) -> f64 {
        self.counter = self.counter.wrapping_add(1);
        let band = self.counter.trailing_zeros() as usize;
        if let Some(held) = self.bands.get_mut(band) {
            let next = self.noise.sample();
            self.sum += next - *held;
            *held = next;
        }
        ((self.sum + self.noise.sample()) / 17.0).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod pink_tests {
    use super::*;
    use crate::spectrum::{FFT_SIZE, Spectrum};

    #[test]
    fn pink_noise_is_reproducible_bounded_and_octave_power_is_approximately_flat() {
        let mut pink = PinkNoise::new(123);
        let mut copy = pink.clone();
        let mut other = PinkNoise::new(124);
        let mut white = Noise::new(123);
        let mut fft = Spectrum::default();
        let mut samples = [0.0; FFT_SIZE];
        let mut pink_power = [0.0_f64; 5];
        let mut white_power = [0.0_f64; 5];
        let mut differing = 0;
        for _ in 0..128 {
            for x in &mut samples {
                let v = pink.sample();
                assert_eq!(v, copy.sample());
                assert!(v.abs() <= 1.0);
                differing += usize::from(v != other.sample());
                *x = v as f32;
            }
            let bins = fft.analyze(&samples).unwrap();
            for (i, power) in pink_power.iter_mut().enumerate() {
                let start = 16 << i;
                *power += bins[start..2 * start]
                    .iter()
                    .map(|x| f64::from(*x).powi(2))
                    .sum::<f64>();
            }
            for x in &mut samples {
                *x = white.sample() as f32;
            }
            let bins = fft.analyze(&samples).unwrap();
            for (i, power) in white_power.iter_mut().enumerate() {
                let start = 16 << i;
                *power += bins[start..2 * start]
                    .iter()
                    .map(|x| f64::from(*x).powi(2))
                    .sum::<f64>();
            }
        }
        assert!(differing > 128 * FFT_SIZE - 10);
        let minimum = pink_power.iter().copied().fold(f64::INFINITY, f64::min);
        let maximum = pink_power.iter().copied().fold(0.0, f64::max);
        assert!(maximum / minimum < 2.2, "{pink_power:?}");
        assert!(white_power[4] / white_power[0] > 10.0, "{white_power:?}");
        let exact_sum: f64 = pink.bands.iter().sum();
        assert!((pink.sum - exact_sum).abs() < 1e-9);
    }
}

/// Mix a small authored seed before using the sample-clock random generator.
/// Adjacent seed values should not have adjacent initial voltages.
fn authored_seed(seed: u16) -> u64 {
    let mut x = u64::from(seed).wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// Hold an independently selected random voltage for each sample-clock period.
#[derive(Debug, Clone)]
pub(crate) struct RandomVoltage {
    noise: Noise,
    rate: crate::ramp::Ramp,
    phase: f64,
    held: f64,
    next: f64,
    smooth: bool,
}
impl Default for RandomVoltage {
    fn default() -> Self {
        let mut noise = Noise::new(authored_seed(1));
        let held = noise.sample();
        let next = noise.sample();
        Self {
            noise,
            rate: crate::ramp::Ramp::new(2.0),
            phase: 0.0,
            held,
            next,
            smooth: false,
        }
    }
}
impl RandomVoltage {
    pub(crate) fn smooth() -> Self {
        Self {
            smooth: true,
            ..Self::default()
        }
    }

    pub(crate) fn control(&mut self, parameter: u32, value: f64, live_rate: Option<f64>) -> bool {
        match parameter {
            28 if (0.01..=40.0).contains(&value) => {
                if let Some(rate) = live_rate {
                    self.rate.target(value, rate);
                } else {
                    self.rate.set_now(value);
                }
                true
            }
            29 if live_rate.is_none()
                && (0.0..=65535.0).contains(&value)
                && value.fract() == 0.0 =>
            {
                self.noise = Noise::new(authored_seed(value as u16));
                self.phase = 0.0;
                self.held = self.noise.sample();
                self.next = self.noise.sample();
                true
            }
            _ => false,
        }
    }

    pub(crate) fn sample(&mut self, sample_rate: f64) -> f64 {
        let output = if self.smooth {
            let t = self.phase / sample_rate;
            self.held + (self.next - self.held) * t * t * (3.0 - 2.0 * t)
        } else {
            self.held
        };
        // Count in Hz-sample units: integer rates hit integer boundaries exactly,
        // fractional periods retain the overshoot instead of rounding each time.
        self.phase += self.rate.tick();
        if self.phase >= sample_rate {
            self.phase -= sample_rate;
            self.held = self.next;
            self.next = self.noise.sample();
        }
        output
    }
}

#[cfg(test)]
mod random_voltage_tests {
    use super::*;
    #[test]
    fn random_voltage_exact_hold_boundaries_reseed_and_fractional_rate() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut voltage = RandomVoltage::default();
            assert!(voltage.control(28, 40.0, None));
            assert!(voltage.control(29, 123.0, None));
            let mut independent = Noise::new(authored_seed(123));
            for _ in 0..5 {
                let expected = independent.sample();
                for _ in 0..(rate / 40.0) as usize {
                    assert_eq!(voltage.sample(rate), expected);
                }
            }
            assert!(voltage.control(29, 123.0, None));
            assert_eq!(
                voltage.sample(rate),
                Noise::new(authored_seed(123)).sample()
            );
        }
        let mut a = RandomVoltage::default();
        let mut b = a.clone();
        assert!(a.control(28, 7.3, None));
        assert!(b.control(28, 7.3, None));
        let mut changes = 0;
        let mut last = a.held;
        for _ in 0..80000 {
            let x = a.sample(8000.0);
            assert_eq!(x, b.sample(8000.0));
            assert!(x.abs() <= 1.0);
            changes += usize::from(x != last);
            last = x;
        }
        assert_eq!(changes, 72);
        assert!(a.control(29, 2.0, None));
        assert_ne!(a.held, b.held);
    }

    #[test]
    fn smooth_random_voltage_shares_exact_seeded_knots_and_cubic_segments() {
        let mut step = RandomVoltage::default();
        let mut smooth = RandomVoltage::smooth();
        for v in [&mut step, &mut smooth] {
            assert!(v.control(28, 40.0, None));
            assert!(v.control(29, 123.0, None));
        }
        let mut rng = Noise::new(authored_seed(123));
        let mut from = rng.sample();
        let mut to = rng.sample();
        for _ in 0..16 {
            for frame in 0..200 {
                let t = f64::from(frame) / 200.0;
                let y = smooth.sample(8000.0);
                assert!((y - (from + (to - from) * t * t * (3.0 - 2.0 * t))).abs() < 1e-12);
                assert_eq!(step.sample(8000.0), from);
                assert!((from.min(to)..=from.max(to)).contains(&y));
            }
            from = to;
            to = rng.sample();
        }
        let before = smooth.phase;
        assert!(smooth.control(28, 3.0, Some(8000.0)));
        assert_eq!(smooth.phase, before);
        let mut clone = smooth.clone();
        for _ in 0..1234 {
            assert_eq!(smooth.sample(8000.0), clone.sample(8000.0));
        }
    }

    #[test]
    fn random_voltage_validates_controls_and_live_rate_keeps_phase() {
        let mut voltage = RandomVoltage::default();
        for (id, value) in [
            (28, 0.0),
            (28, 41.0),
            (28, f64::NAN),
            (29, -1.0),
            (29, 65536.0),
            (29, 1.5),
            (29, f64::INFINITY),
            (30, 0.0),
        ] {
            assert!(!voltage.control(id, value, None));
        }
        assert!(!voltage.control(29, 2.0, Some(8000.0)));
        voltage.sample(8000.0);
        let phase = voltage.phase;
        let current = voltage.held;
        assert!(voltage.control(28, 40.0, Some(8000.0)));
        assert_eq!(voltage.phase, phase);
        assert_eq!(voltage.sample(8000.0), current);
        for _ in 1..40 {
            voltage.sample(8000.0);
        }
        assert_eq!(voltage.rate.current(), 40.0);
    }
}

/// Seeded Bernoulli trigger opportunities on a free-running sample clock.
/// Pulse length is bounded below the minimum opportunity period.
#[derive(Debug, Clone)]
pub(crate) struct RandomTrigger {
    noise: Noise,
    rate: crate::ramp::Ramp,
    chance: f64,
    pulse_ms: f64,
    phase: f64,
    remaining: u32,
}
impl Default for RandomTrigger {
    fn default() -> Self {
        Self {
            noise: Noise::new(authored_seed(1)),
            rate: crate::ramp::Ramp::new(2.0),
            chance: 0.5,
            pulse_ms: 2.0,
            phase: 0.0,
            remaining: 0,
        }
    }
}
impl RandomTrigger {
    pub(crate) fn control(&mut self, parameter: u32, value: f64, live_rate: Option<f64>) -> bool {
        match parameter {
            28 if (0.01..=40.0).contains(&value) => {
                if let Some(rate) = live_rate {
                    self.rate.target(value, rate);
                } else {
                    self.rate.set_now(value);
                }
                true
            }
            29 if live_rate.is_none()
                && (0.0..=65535.0).contains(&value)
                && value.fract() == 0.0 =>
            {
                self.noise = Noise::new(authored_seed(value as u16));
                self.phase = 0.0;
                self.remaining = 0;
                true
            }
            30 if (0.0..=1.0).contains(&value) => {
                self.chance = value;
                true
            }
            31 if (1.0..=20.0).contains(&value) => {
                self.pulse_ms = value;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn sample(&mut self, sample_rate: f64) -> f64 {
        self.phase += self.rate.tick();
        if self.phase >= sample_rate {
            self.phase -= sample_rate;
            // Advance even at chance=0/1 so automation does not alter the sequence.
            let pick = (self.noise.sample() + 1.0) * 0.5;
            if pick < self.chance {
                self.remaining = (sample_rate * self.pulse_ms / 1000.0).round().max(1.0) as u32;
            }
        }
        if self.remaining == 0 {
            0.0
        } else {
            self.remaining -= 1;
            1.0
        }
    }
}

#[cfg(test)]
mod trigger_tests {
    use super::*;
    #[test]
    fn random_trigger_has_exact_seeded_opportunities_and_bounded_pulse_length() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut a = RandomTrigger::default();
            assert!(a.control(28, 40.0, None));
            assert!(a.control(29, 117.0, None));
            assert!(a.control(30, 0.37, None));
            assert!(a.control(31, 4.0, None));
            let mut rng = Noise::new(authored_seed(117));
            let mut copy = a.clone();
            let period = (rate / 40.0) as usize;
            let width = (rate * 0.004) as usize;
            let mut expected_width = 0;
            for frame in 0..period * 40 {
                if (frame + 1).is_multiple_of(period) && (rng.sample() + 1.0) * 0.5 < 0.37 {
                    expected_width = width;
                }
                let expected = f64::from(expected_width > 0);
                expected_width = expected_width.saturating_sub(1);
                let x = a.sample(rate);
                assert_eq!(x, expected);
                assert_eq!(x, copy.sample(rate));
            }
        }
    }
    #[test]
    fn trigger_chance_endpoints_reseed_and_control_validation() {
        let mut t = RandomTrigger::default();
        for (id, value) in [
            (28, 0.0),
            (29, 1.5),
            (29, 65536.0),
            (30, -0.1),
            (30, 1.1),
            (31, 0.0),
            (31, 21.0),
            (31, f64::NAN),
            (32, 0.0),
        ] {
            assert!(!t.control(id, value, None));
        }
        assert!(!t.control(29, 1.0, Some(8000.0)));
        assert!(t.control(28, 40.0, None));
        assert!(t.control(30, 0.0, None));
        for _ in 0..2000 {
            assert_eq!(t.sample(8000.0), 0.0);
        }
        assert!(t.control(30, 1.0, Some(8000.0)));
        assert!(t.control(31, 20.0, Some(8000.0)));
        assert!(t.control(29, 0.0, None));
        for _ in 0..199 {
            assert_eq!(t.sample(8000.0), 0.0);
        }
        for _ in 0..160 {
            assert_eq!(t.sample(8000.0), 1.0);
        }
        assert_eq!(t.sample(8000.0), 0.0);
        assert!(t.control(28, 2.0, Some(8000.0)));
        for _ in 0..40 {
            t.sample(8000.0);
        }
        assert_eq!(t.rate.current(), 2.0);
    }
}

/// Seeded random rank of an original author-selected semitone mask, held until
/// a clock edge. Reset is deterministic and takes precedence over clock.
#[derive(Debug, Clone)]
pub(crate) struct RandomScaleStep {
    seed: u16,
    noise: Noise,
    degrees: [u8; 12],
    count: u8,
    root: i8,
    octaves: u8,
    held: u8,
    clock: crate::control::Edge,
    reset: crate::control::Edge,
}
impl Default for RandomScaleStep {
    fn default() -> Self {
        Self {
            seed: 1,
            noise: Self::seeded(1),
            degrees: std::array::from_fn(|i| i as u8),
            count: 12,
            root: 0,
            octaves: 1,
            held: 0,
            clock: Default::default(),
            reset: Default::default(),
        }
    }
}
impl RandomScaleStep {
    fn seeded(seed: u16) -> Noise {
        Noise::new(0x9e3779b97f4a7c15 ^ u64::from(seed))
    }
    fn restart(&mut self) {
        self.noise = Self::seeded(self.seed);
        self.held = self.degrees[0];
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if !value.is_finite() || value.fract() != 0. {
            return false;
        }
        match id {
            502 if (0. ..=65535.).contains(&value) => self.seed = value as u16,
            503 if (1. ..=4095.).contains(&value) => {
                self.count = 0;
                let mask = value as u16;
                for degree in 0..12u8 {
                    if mask & (1 << degree) != 0 {
                        self.degrees[self.count as usize] = degree;
                        self.count += 1;
                    }
                }
            }
            504 if (-24. ..=24.).contains(&value) => self.root = value as i8,
            505 if (1. ..=4.).contains(&value) => self.octaves = value as u8,
            _ => return false,
        }
        self.restart();
        true
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64) -> [f64; 2] {
        let rise = self.clock.update(clock);
        let reset_rise = self.reset.update(reset);
        let pulse = if reset_rise {
            self.restart();
            false
        } else if rise {
            let total = self.count * self.octaves;
            let rank = (((self.noise.sample() + 1.) * 0.5 * f64::from(total)) as u8).min(total - 1);
            self.held = self.degrees[(rank % self.count) as usize] + 12 * (rank / self.count);
            true
        } else {
            false
        };
        [
            (f64::from(self.root) + f64::from(self.held)) / 12.,
            f64::from(pulse),
        ]
    }
}
#[cfg(test)]
mod random_scale_step_tests {
    use super::*;
    #[test]
    fn exact_seeded_rank_mask_and_reset_precedence() {
        let mut s = RandomScaleStep::default();
        for (id, v) in [(502, 77.), (503, 145.), (504, -12.), (505, 2.)] {
            assert!(s.control(id, v));
        }
        let mut reference = 0x9e3779b97f4a7c15u64 ^ 77;
        let steps = [0., 4., 7., 12., 16., 19.];
        let mut sequence = Vec::new();
        for _ in 0..64 {
            let _ = s.sample(0., 0.);
            reference ^= reference << 13;
            reference ^= reference >> 7;
            reference ^= reference << 17;
            let rank = (((reference >> 11) as f64 / (1u64 << 53) as f64) * 6.) as usize;
            let want = (steps[rank] - 12.) / 12.;
            assert_eq!(s.sample(1., 0.), [want, 1.]);
            assert_eq!(s.sample(1., 0.), [want, 0.]);
            sequence.push(want);
        }
        assert_eq!(s.sample(0., 0.)[1], 0.);
        assert_eq!(s.sample(1., 1.), [-1., 0.]);
        assert_eq!(s.sample(1., 1.), [-1., 0.]);
        for want in sequence {
            let _ = s.sample(0., 0.);
            assert_eq!(s.sample(1., 0.), [want, 1.]);
        }
        for (id, v) in [
            (502, -1.),
            (502, 65536.),
            (503, 0.),
            (503, 4096.),
            (504, -25.),
            (505, 5.),
            (505, 1.5),
            (999, 0.),
        ] {
            assert!(!s.control(id, v));
            assert!(!s.control(id, f64::NAN));
        }
        assert!(s.control(503, 2048.));
        assert!(s.control(505, 1.));
        assert_eq!(s.sample(0., 0.), [-1. / 12., 0.]);
        assert_eq!(s.sample(1., 0.), [-1. / 12., 1.]);
    }
}

/// Seeded bounded drift with reflecting boundaries, separate phase clock and
/// smoothing. A held gate pauses phase and random draws, not output settling.
#[derive(Debug, Clone)]
pub(crate) struct RandomWalk {
    rate: f64,
    seed: u16,
    noise: Noise,
    phase: f64,
    target: f64,
    current: f64,
    step_rate: crate::ramp::Ramp,
    amount: crate::ramp::Ramp,
    coefficient: f64,
    reset: crate::control::Edge,
    hold: crate::control::Edge,
}
impl RandomWalk {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        Self {
            rate,
            seed: 1,
            noise: Noise::new(authored_seed(1)),
            phase: 0.,
            target: 0.,
            current: 0.,
            step_rate: crate::ramp::Ramp::new(2.),
            amount: crate::ramp::Ramp::new(0.2),
            coefficient: -(-1. / (rate * 0.1)).exp_m1(),
            reset: Default::default(),
            hold: Default::default(),
        }
    }
    fn restart(&mut self) {
        self.noise = Noise::new(authored_seed(self.seed));
        self.phase = 0.;
        self.target = 0.;
        self.current = 0.;
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        match id {
            532 if (0.01..=50.).contains(&value) => {
                if live {
                    self.step_rate.target(value, self.rate);
                } else {
                    self.step_rate.set_now(value);
                }
            }
            533 if (0. ..=1.).contains(&value) => {
                if live {
                    self.amount.target(value, self.rate);
                } else {
                    self.amount.set_now(value);
                }
            }
            534 if (0. ..=10.).contains(&value) => {
                self.coefficient = if value == 0. {
                    1.
                } else {
                    -(-1. / (self.rate * value)).exp_m1()
                }
            }
            535 if !live && (0. ..=65535.).contains(&value) && value.fract() == 0. => {
                self.seed = value as u16;
                self.restart();
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, reset: f64, hold: f64) -> [f64; 2] {
        let restart = self.reset.update(reset);
        self.hold.update(hold);
        let rate = self.step_rate.tick();
        let amount = self.amount.tick();
        if restart {
            self.restart();
            return [0., 0.];
        }
        if !self.hold.high() {
            self.phase += rate;
            if self.phase >= self.rate {
                self.phase -= self.rate;
                let next = self.target + self.noise.sample() * amount;
                self.target = if next > 1. {
                    2. - next
                } else if next < -1. {
                    -2. - next
                } else {
                    next
                };
            }
        }
        if self.coefficient == 1. {
            self.current = self.target;
        } else {
            self.current += (self.target - self.current) * self.coefficient;
        }
        [self.current, self.target]
    }
}
#[cfg(test)]
mod random_walk_tests {
    use super::*;
    #[test]
    fn exact_phase_reflection_hold_and_seeded_restart() {
        let mut w = RandomWalk::new(8000);
        for (id, v) in [(532, 40.), (533, 1.), (534, 0.), (535, 42.)] {
            assert!(w.control(id, v, false));
        }
        let mut noise = Noise::new(authored_seed(42));
        let mut reference = 0.;
        let mut sequence = Vec::new();
        let mut reflected = false;
        for k in 0..128 {
            for _ in 1..200 {
                assert_eq!(w.sample(0., 0.), [reference, reference]);
            }
            if k == 1 {
                for _ in 0..320 {
                    assert_eq!(w.sample(0., 1.), [reference, reference]);
                }
            }
            let next = reference + noise.sample();
            reflected |= next.abs() > 1.;
            reference = 1. - ((next + 1.).rem_euclid(4.) - 2.).abs();
            let y = w.sample(0., 0.);
            assert!((y[0] - reference).abs() < 1e-12);
            assert!((y[1] - reference).abs() < 1e-12);
            reference = y[1];
            sequence.push(y);
        }
        assert!(reflected);
        assert_eq!(w.sample(1., 0.), [0., 0.]);
        for want in sequence {
            for _ in 1..200 {
                w.sample(0., 0.);
            }
            assert_eq!(w.sample(0., 0.), want);
        }
        for (id, v) in [(532, 0.), (533, 1.1), (534, 11.), (535, 0.5), (999, 0.)] {
            assert!(!w.control(id, v, false));
            assert!(!w.control(id, f64::NAN, true));
        }
        assert!(!w.control(535, 1., true));
        assert!(w.control(534, 0.1, true));
        let before = w.current;
        let target = w.target;
        assert!(
            (w.sample(0., 0.)[0] - (before + (target - before) * (1. - (-1_f64 / 800.).exp())))
                .abs()
                < 1e-12
        );
    }
}
