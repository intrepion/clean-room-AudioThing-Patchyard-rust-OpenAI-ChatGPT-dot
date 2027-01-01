//! Bounded authored envelope points, with deterministic sample-clock timing.
const MAX_SEGMENTS: usize = 4;

#[derive(Debug, Clone, Copy)]
struct Segment {
    seconds: f64,
    target: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct SegmentEnvelope {
    segments: [Segment; MAX_SEGMENTS],
    count: usize,
    segment: usize,
    start: f64,
    value: f64,
    length: u32,
    elapsed: u32,
    high: bool,
    looping: bool,
    retrigger: u8,
    gate_threshold: crate::control::GateThreshold,
}
impl Default for SegmentEnvelope {
    fn default() -> Self {
        Self {
            segments: [
                Segment {
                    seconds: 0.02,
                    target: 1.0,
                },
                Segment {
                    seconds: 0.18,
                    target: 0.5,
                },
                Segment {
                    seconds: 0.22,
                    target: 0.5,
                },
                Segment {
                    seconds: 0.30,
                    target: 0.0,
                },
            ],
            count: MAX_SEGMENTS,
            segment: MAX_SEGMENTS,
            start: 0.0,
            value: 0.0,
            length: 0,
            elapsed: 0,
            high: false,
            looping: false,
            retrigger: 0,
            gate_threshold: crate::control::GateThreshold::default(),
        }
    }
}
impl SegmentEnvelope {
    /// Preparation-only controls. Each pair expresses a duration and target.
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            55..=56 => self.gate_threshold.control(parameter, value),
            32 if (1.0..=MAX_SEGMENTS as f64).contains(&value) && value.fract() == 0.0 => {
                self.count = value as usize;
                self.segment = self.count;
                self.value = 0.0;
                self.high = false;
                true
            }
            33..=40 => {
                let point = &mut self.segments[((parameter - 33) / 2) as usize];
                if !parameter.is_multiple_of(2) && (0.0..=30.0).contains(&value) {
                    point.seconds = value;
                } else if parameter.is_multiple_of(2) && (0.0..=1.0).contains(&value) {
                    point.target = value;
                } else {
                    return false;
                }
                true
            }
            41 if value == 0.0 || value == 1.0 => {
                self.looping = value == 1.0;
                true
            }
            42 if (0.0..=2.0).contains(&value) && value.fract() == 0.0 => {
                self.retrigger = value as u8;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn sample(&mut self, gate: f64, rate: f64) -> f64 {
        let high = self.gate_threshold.high(gate, self.high);
        if high && !self.high && (self.retrigger != 2 || self.segment >= self.count) {
            self.segment = 0;
            self.elapsed = 0;
            if self.retrigger != 1 {
                self.value = 0.0;
            }
        } else if high && self.looping && self.segment >= self.count {
            // Loops start from the preceding endpoint, not an implicit zero.
            self.segment = 0;
            self.elapsed = 0;
        }
        self.high = high;
        // At most four zero-length stages may be skipped in a frame.
        while self.segment < self.count {
            let point = self.segments[self.segment];
            if self.elapsed == 0 {
                self.length = (point.seconds * rate).round() as u32;
                self.start = self.value;
            }
            if self.length == 0 {
                self.value = point.target;
                self.segment += 1;
                continue;
            }
            self.elapsed += 1;
            if self.elapsed >= self.length {
                self.value = point.target;
                self.segment += 1;
                self.elapsed = 0;
            } else {
                self.value = self.start
                    + (point.target - self.start) * f64::from(self.elapsed)
                        / f64::from(self.length);
            }
            break;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_authored_points_have_exact_endpoints_and_one_shot_gate() {
        for rate in [8000.0, 48000.0, 384000.0] {
            let mut env = SegmentEnvelope::default();
            for (id, value) in [
                (32, 3.0),
                (33, 0.0),
                (34, 0.2),
                (35, 0.001),
                (36, 1.0),
                (37, 0.002),
                (38, 0.3),
            ] {
                assert!(env.control(id, value));
            }
            assert_eq!(env.sample(0.0, rate), 0.0);
            let n = (rate * 0.001) as u32;
            let m = (rate * 0.002) as u32;
            for i in 1..=n {
                let expected = 0.2 + 0.8 * f64::from(i) / f64::from(n);
                assert!((env.sample(1.0, rate) - expected).abs() < 1e-12);
            }
            for i in 1..=m {
                let expected = 1.0 - 0.7 * f64::from(i) / f64::from(m);
                assert!((env.sample(0.0, rate) - expected).abs() < 1e-12);
            }
            assert_eq!(env.sample(0.0, rate), 0.3);
            assert!((env.sample(1.0, rate) - (0.2 + 0.8 / f64::from(n))).abs() < 1e-12);
        }
    }

    #[test]
    fn envelope_loop_finishes_cycle_on_gate_release_and_zero_loop_is_bounded() {
        let mut env = SegmentEnvelope::default();
        for (id, v) in [
            (32, 2.0),
            (33, 0.00025),
            (34, 1.0),
            (35, 0.00025),
            (36, 0.0),
            (41, 1.0),
        ] {
            assert!(env.control(id, v));
        }
        for expected in [0.5, 1.0, 0.5, 0.0, 0.5, 1.0] {
            assert_eq!(env.sample(1.0, 8000.0), expected);
        }
        for expected in [0.5, 0.0, 0.0, 0.0] {
            assert_eq!(env.sample(0.0, 8000.0), expected);
        }
        assert!(env.control(33, 0.0));
        assert!(env.control(35, 0.0));
        for _ in 0..128 {
            assert_eq!(env.sample(1.0, 8000.0), 0.0);
        }
    }

    #[test]
    fn retrigger_policies_restart_continue_or_ignore_an_active_cycle() {
        for (policy, expected) in [(0.0, 0.25), (1.0, 0.625), (2.0, 0.75)] {
            let mut env = SegmentEnvelope::default();
            for (id, v) in [(32, 1.0), (33, 0.0005), (34, 1.0), (42, policy)] {
                assert!(env.control(id, v));
            }
            assert_eq!(env.sample(1.0, 8000.0), 0.25);
            assert_eq!(env.sample(0.0, 8000.0), 0.5);
            assert_eq!(env.sample(1.0, 8000.0), expected);
        }
        let mut env = SegmentEnvelope::default();
        assert!(!env.control(41, 0.5));
        assert!(!env.control(42, 1.5));
        assert!(!env.control(42, 3.0));
        assert!(env.control(32, 1.0));
        assert!(env.control(33, 0.00025));
        assert!(env.control(34, 0.75));
        assert!(env.control(42, 2.0));
        assert_eq!(env.sample(1.0, 8000.0), 0.375);
        assert_eq!(env.sample(0.0, 8000.0), 0.75);
        assert_eq!(env.sample(1.0, 8000.0), 0.375);
    }

    #[test]
    fn envelope_loop_hysteresis_keeps_gate_held_on_noisy_input() {
        let mut e = SegmentEnvelope::default();
        for (id, v) in [
            (32, 2.0),
            (33, 0.00025),
            (34, 1.0),
            (35, 0.00025),
            (36, 0.0),
            (41, 1.0),
            (55, 0.7),
            (56, 0.3),
        ] {
            assert!(e.control(id, v));
        }
        for (gate, want) in [
            (0.69, 0.0),
            (0.7, 0.5),
            (0.5, 1.0),
            (0.6, 0.5),
            (0.41, 0.0),
            (0.45, 0.5),
            (0.39, 1.0),
            (0.6, 0.5),
            (0.65, 0.0),
            (0.69, 0.0),
            (0.7, 0.5),
        ] {
            assert_eq!(e.sample(gate, 8000.0), want);
        }
    }

    #[test]
    fn envelope_limits_and_zero_time_segments_terminate() {
        let mut env = SegmentEnvelope::default();
        for (id, value) in [
            (32, 0.0),
            (32, 4.5),
            (33, -1.0),
            (33, 31.0),
            (34, -0.1),
            (34, 1.1),
            (34, f64::NAN),
            (43, 0.0),
        ] {
            assert!(!env.control(id, value));
        }
        for i in 0..4 {
            assert!(env.control(33 + i * 2, 0.0));
            assert!(env.control(34 + i * 2, (f64::from(i) + 1.0) / 4.0));
        }
        for _ in 0..8 {
            assert_eq!(env.sample(1.0, 48000.0), 1.0);
        }
        assert!(env.control(32, 1.0));
        assert_eq!(env.sample(1.0, 48000.0), 0.25);
    }
}
