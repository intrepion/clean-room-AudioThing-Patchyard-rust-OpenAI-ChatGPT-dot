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
