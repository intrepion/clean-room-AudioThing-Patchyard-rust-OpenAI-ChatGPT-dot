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
        let wet = self
            .times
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
            assert_eq!(d.sample(if i == 0 { 1.0 } else { 0.0 }), expected);
        }
        for (id, bad) in [
            (119, 1.0),
            (120, 0.0),
            (120, 2001.0),
            (121, 1.1),
            (123, -1.1),
            (128, f64::NAN),
            (129, 0.0),
        ] {
            assert!(!d.control(id, bad, false));
        }
        assert!(d.control(120, 1000.0, true));
        assert!(d.control(121, -1.0, true));
        assert!(d.control(128, 0.0, true));
        for _ in 0..40 {
            d.sample(0.25);
        }
        assert_eq!(d.times[0].current(), 1000.0);
        assert_eq!(d.levels[0].current(), -1.0);
        assert_eq!(d.sample(0.125), 0.125);
    }
}
