//! Sample-clock onset detection from a fast/slow absolute-amplitude difference.
#[derive(Debug, Clone)]
pub(crate) struct TransientDetector {
    fast: f64,
    slow: f64,
    fast_alpha: f64,
    slow_alpha: f64,
    rate: f64,
    threshold: f64,
    holdoff_ms: f64,
    pulse_ms: f64,
    previous_high: bool,
    holdoff: u32,
    pulse: u32,
}
impl TransientDetector {
    pub(crate) fn new(rate: f64) -> Self {
        Self {
            fast: 0.0,
            slow: 0.0,
            fast_alpha: -(-1.0 / (rate * 0.001)).exp_m1(),
            slow_alpha: -(-1.0 / (rate * 0.020)).exp_m1(),
            rate,
            threshold: 0.1,
            holdoff_ms: 50.0,
            pulse_ms: 2.0,
            previous_high: false,
            holdoff: 0,
            pulse: 0,
        }
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            59 if (0.005..=1.0).contains(&value) => {
                self.threshold = value;
                true
            }
            60 if (0.0..=1000.0).contains(&value) => {
                self.holdoff_ms = value;
                true
            }
            61 if (1.0..=20.0).contains(&value) => {
                self.pulse_ms = value;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn sample(&mut self, input: f64) -> [f64; 2] {
        let magnitude = if input.is_finite() {
            input.abs().min(1.0)
        } else {
            0.0
        };
        self.fast += (magnitude - self.fast) * self.fast_alpha;
        self.slow += (magnitude - self.slow) * self.slow_alpha;
        let novelty = (self.fast - self.slow).max(0.0);
        let high = novelty >= self.threshold;
        if high && !self.previous_high && self.holdoff == 0 {
            self.holdoff = (self.rate * self.holdoff_ms / 1000.0).round() as u32;
            self.pulse = (self.rate * self.pulse_ms / 1000.0).round().max(1.0) as u32;
        }
        self.previous_high = high;
        self.holdoff = self.holdoff.saturating_sub(1);
        let trigger = f64::from(self.pulse > 0);
        self.pulse = self.pulse.saturating_sub(1);
        [trigger, novelty]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_detector_polarity_independence_and_exact_holdoff() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut detector = TransientDetector::new(rate);
            let mut opposite = detector.clone();
            assert!(detector.control(60, 100.0));
            assert!(opposite.control(60, 100.0));
            assert!(detector.control(61, 2.0));
            assert!(opposite.control(61, 2.0));
            let mut trigger_count = 0;
            let mut last = false;
            let mut high_frames = 0;
            // Three separate bursts. The second occurs inside the holdoff,
            // the third outside it; silence between them rearms novelty.
            for i in 0..(rate * 0.25) as usize {
                let seconds = i as f64 / rate;
                let burst = [0.0, 0.05, 0.15]
                    .iter()
                    .any(|start| seconds >= *start && seconds < *start + 0.005);
                let input = if burst { 1.0 } else { 0.0 };
                let [pulse, novelty] = detector.sample(input);
                assert_eq!([pulse, novelty], opposite.sample(-input));
                assert!((0.0..=1.0).contains(&novelty));
                trigger_count += usize::from(pulse > 0.0 && !last);
                high_frames += usize::from(pulse > 0.0);
                last = pulse > 0.0;
            }
            assert_eq!(trigger_count, 2);
            assert_eq!(high_frames, 2 * (rate * 0.002).round() as usize);
        }
    }
    #[test]
    fn steady_input_has_no_repeated_trigger_and_bad_controls_are_rejected() {
        let mut detector = TransientDetector::new(8000.0);
        for (id, v) in [
            (59, 0.0),
            (59, 1.1),
            (60, -1.0),
            (60, 1001.0),
            (61, 0.0),
            (61, 21.0),
            (61, f64::NAN),
            (62, 0.0),
        ] {
            assert!(!detector.control(id, v));
        }
        assert_eq!(detector.sample(f64::NAN), [0.0, 0.0]);
        let mut count = 0;
        let mut prior = false;
        for _ in 0..8000 {
            let [pulse, _] = detector.sample(5.0);
            count += usize::from(pulse > 0.0 && !prior);
            prior = pulse > 0.0;
        }
        assert_eq!(count, 1);
        let [pulse, novelty] = detector.sample(1.0);
        assert_eq!(pulse, 0.0);
        assert!(novelty < 1e-10);
    }
}

/// Instantaneous peak with exponential decay and an independent
/// exponentially weighted mean-square estimate. Both outputs use 0..1 scale.
#[derive(Debug, Clone)]
pub(crate) struct LevelDetector {
    rate: f64,
    peak: f64,
    square: f64,
    peak_decay: f64,
    rms_alpha: f64,
}
impl LevelDetector {
    pub(crate) fn new(rate: f64) -> Self {
        let mut detector = Self {
            rate,
            peak: 0.0,
            square: 0.0,
            peak_decay: 0.0,
            rms_alpha: 0.0,
        };
        detector.control(62, 100.0);
        detector.control(63, 50.0);
        detector
    }
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        if !(1.0..=1000.0).contains(&value) {
            return false;
        }
        let exponent = -1000.0 / (self.rate * value);
        match parameter {
            62 => self.peak_decay = exponent.exp(),
            63 => self.rms_alpha = -exponent.exp_m1(),
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> [f64; 2] {
        let magnitude = if input.is_finite() {
            input.abs().min(1.0)
        } else {
            0.0
        };
        self.peak = magnitude.max(self.peak * self.peak_decay);
        self.square += (magnitude * magnitude - self.square) * self.rms_alpha;
        [self.peak, self.square.max(0.0).sqrt()]
    }
}

#[cfg(test)]
mod level_tests {
    use super::*;
    #[test]
    fn peak_release_and_rms_step_follow_independent_exponential_reference() {
        for rate in [8000.0, 44100.0, 48000.0, 384000.0] {
            let mut d = LevelDetector::new(rate);
            assert!(d.control(62, 20.0));
            assert!(d.control(63, 10.0));
            let n = (rate * 0.01) as usize;
            for i in 1..=n {
                let [peak, rms] = d.sample(-0.5);
                assert_eq!(peak, 0.5);
                let expected = 0.5 * (1.0 - (-(i as f64) / (rate * 0.01)).exp()).sqrt();
                assert!((rms - expected).abs() < 1e-12);
            }
            let initial = d.square;
            for i in 1..=n {
                let [peak, rms] = d.sample(0.0);
                assert!((peak - 0.5 * (-(i as f64) / (rate * 0.02)).exp()).abs() < 1e-12);
                assert!(
                    (rms - (initial * (-(i as f64) / (rate * 0.01)).exp()).sqrt()).abs() < 1e-12
                );
            }
        }
    }
    #[test]
    fn rms_converges_to_known_sine_power_and_rejects_invalid_controls() {
        let mut d = LevelDetector::new(48000.0);
        for (id, bad) in [(62, 0.0), (62, 1001.0), (63, f64::NAN), (64, 10.0)] {
            assert!(!d.control(id, bad));
        }
        for i in 0..48000 {
            d.sample(0.5 * (std::f64::consts::TAU * 1000.0 * f64::from(i) / 48000.0).sin());
        }
        let [peak, rms] = d.sample(0.0);
        assert!((peak - 0.5).abs() < 0.005);
        assert!((rms - 0.5_f64 / std::f64::consts::SQRT_2).abs() < 0.001);
        assert_eq!(d.sample(10.0)[0], 1.0);
        assert!(
            d.sample(f64::INFINITY)
                .iter()
                .all(|v| (0.0..=1.0).contains(v))
        );
    }
}

/// Count rising bipolar crossings with a symmetric Schmitt threshold.
/// A timeout prevents stale square/DC output when the source stops crossing.
#[derive(Debug, Clone)]
pub(crate) struct SubharmonicDivider {
    rate: u32,
    division: u8,
    threshold: f64,
    timeout: u32,
    level: f64,
    armed: bool,
    active: bool,
    count: u8,
    age: u32,
}
impl SubharmonicDivider {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            rate,
            division: 2,
            threshold: 0.05,
            timeout: (f64::from(rate) * 0.2).round() as u32,
            level: 0.5,
            armed: false,
            active: false,
            count: 0,
            age: 0,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            415 if (2. ..=16.).contains(&value) && value.fract() == 0. => {
                self.division = value as u8;
                self.count = 0;
                self.active = false;
            }
            416 if (0.001..=1.).contains(&value) => {
                self.threshold = value;
                self.armed = false;
                self.active = false;
            }
            417 if (0.01..=2.).contains(&value) => {
                self.timeout = (f64::from(self.rate) * value).round().max(1.) as u32
            }
            418 if (0. ..=1.).contains(&value) => self.level = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        if input <= -self.threshold {
            self.armed = true;
        }
        if self.armed && input >= self.threshold {
            self.armed = false;
            self.count = if self.active {
                (self.count + 1) % self.division
            } else {
                0
            };
            self.age = 0;
            self.active = true;
        } else if self.active {
            self.age = self.age.saturating_add(1);
            if self.age >= self.timeout {
                self.active = false;
                self.count = 0;
            }
        }
        if !self.active {
            0.
        } else if self.count < self.division.div_ceil(2) {
            self.level
        } else {
            -self.level
        }
    }
}
#[cfg(test)]
mod subharmonic_tests {
    use super::*;
    #[test]
    fn divides_every_integer_crossing_cycle_and_hysteresis_rejects_chatter() {
        for division in 2_u8..=16 {
            let mut d = SubharmonicDivider::new(8000);
            assert!(d.control(415, f64::from(division)));
            assert_eq!(d.sample(1.), 0.);
            assert_eq!(d.sample(-0.01), 0.);
            assert_eq!(d.sample(0.1), 0.);
            for i in 0..u16::from(division) * 3 {
                d.sample(-1.);
                let expected = if i % u16::from(division) < u16::from(division.div_ceil(2)) {
                    0.5
                } else {
                    -0.5
                };
                assert_eq!(d.sample(1.), expected);
                for x in [0.04, -0.04, 0.05, 0.9] {
                    assert_eq!(d.sample(x), expected);
                }
            }
        }
    }
    #[test]
    fn silence_timeout_stops_dc_exactly_and_restarts_phase_at_every_rate() {
        for rate in [8000, 48000, 96000, 384000] {
            let mut d = SubharmonicDivider::new(rate);
            assert!(d.control(417, 0.01));
            assert!(d.control(418, 0.75));
            assert_eq!(d.sample(-1.), 0.);
            assert_eq!(d.sample(1.), 0.75);
            for _ in 1..rate / 100 {
                assert_eq!(d.sample(1.), 0.75);
            }
            assert_eq!(d.sample(1.), 0.);
            for _ in 0..128 {
                assert_eq!(d.sample(1.), 0.);
            }
            d.sample(-1.);
            assert_eq!(d.sample(1.), 0.75);
            assert_eq!(d.sample(-1.), 0.75);
            assert_eq!(d.sample(1.), -0.75);
            for _ in 1..rate / 100 {
                assert_eq!(d.sample(0.), -0.75);
            }
            assert_eq!(d.sample(0.), 0.);
            for (id, v) in [(415, 2.5), (416, 0.), (417, 2.1), (418, 1.1), (999, 1.)] {
                assert!(!d.control(id, v));
                assert!(!d.control(id, f64::NAN));
            }
        }
    }
}

/// Complementary measurements, not stereo output: linked peak uses the larger
/// magnitude and linked RMS uses mean channel energy. The selected channel or
/// mid source can instead be inspected without changing the signal patch.
#[derive(Debug, Clone)]
pub(crate) struct StereoPeakRms {
    rate: f64,
    attack: f64,
    release: f64,
    rms: f64,
    peak: f64,
    power: f64,
    mode: u8,
}
impl StereoPeakRms {
    pub(crate) fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        let coefficient = |ms: f64| -(-1000. / (rate * ms)).exp_m1();
        Self {
            rate,
            attack: coefficient(5.),
            release: coefficient(100.),
            rms: coefficient(50.),
            peak: 0.,
            power: 0.,
            mode: 0,
        }
    }
    pub(crate) fn control(&mut self, id: u32, value: f64, live: bool) -> bool {
        let coefficient = |ms: f64| {
            if ms == 0. {
                1.
            } else {
                -(-1000. / (self.rate * ms)).exp_m1()
            }
        };
        match id {
            511 if (0. ..=2000.).contains(&value) => self.attack = coefficient(value),
            512 if (0. ..=2000.).contains(&value) => self.release = coefficient(value),
            513 if (1. ..=2000.).contains(&value) => self.rms = coefficient(value),
            514 if !live && (0. ..=3.).contains(&value) && value.fract() == 0. => {
                self.mode = value as u8
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn sample(&mut self, left: f64, right: f64) -> [f64; 2] {
        let sanitize = |x: f64| {
            if x.is_finite() {
                x.clamp(-16., 16.)
            } else {
                0.
            }
        };
        let (l, r) = (sanitize(left), sanitize(right));
        let (magnitude, power) = match self.mode {
            0 => (l.abs().max(r.abs()), (l * l + r * r) * 0.5),
            1 => (l.abs(), l * l),
            2 => (r.abs(), r * r),
            _ => {
                let mid = (l + r) * 0.5;
                (mid.abs(), mid * mid)
            }
        };
        let coefficient = if magnitude >= self.peak {
            self.attack
        } else {
            self.release
        };
        self.peak += (magnitude - self.peak) * coefficient;
        self.power += (power - self.power) * self.rms;
        [self.peak, self.power.sqrt()]
    }
}
#[cfg(test)]
mod stereo_peak_rms_tests {
    use super::*;
    #[test]
    fn analytic_envelopes_independent_peak_release_and_channel_source() {
        for rate in [8000, 48000, 96000, 384000] {
            for (mode, magnitude, power) in [
                (0, 0.8, 0.34),
                (1, 0.8, 0.64),
                (2, 0.2, 0.04),
                (3, 0.3, 0.09),
            ] {
                let mut d = StereoPeakRms::new(rate);
                for (id, v) in [(511, 10.), (512, 20.), (513, 40.), (514, f64::from(mode))] {
                    assert!(d.control(id, v, false));
                }
                for i in 1..=rate / 100 {
                    let y = d.sample(0.8, -0.2);
                    let t = f64::from(i) / f64::from(rate);
                    assert!((y[0] - magnitude * (1. - (-t / 0.01).exp())).abs() < 1e-10);
                    assert!((y[1] - (power * (1. - (-t / 0.04).exp())).sqrt()).abs() < 1e-10);
                }
                let peak = d.peak;
                let energy = d.power;
                for i in 1..=rate / 100 {
                    let y = d.sample(0., 0.);
                    let t = f64::from(i) / f64::from(rate);
                    assert!((y[0] - peak * (-t / 0.02).exp()).abs() < 1e-10);
                    assert!((y[1] - (energy * (-t / 0.04).exp()).sqrt()).abs() < 1e-10);
                }
                assert!(d.control(511, 0., true));
                assert_eq!(d.sample(16., 16.)[0], 16.);
                assert!(d.control(512, 0., true));
                assert_eq!(d.sample(f64::NAN, f64::INFINITY)[0], 0.);
                for (id, v) in [
                    (511, -1.),
                    (512, 2001.),
                    (513, 0.),
                    (514, 1.5),
                    (514, 4.),
                    (999, 0.),
                ] {
                    assert!(!d.control(id, v, false));
                    assert!(!d.control(id, f64::NAN, true));
                }
                assert!(!d.control(514, 1., true));
            }
        }
    }
}
