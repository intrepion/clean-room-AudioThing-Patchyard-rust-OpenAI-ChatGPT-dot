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
