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
