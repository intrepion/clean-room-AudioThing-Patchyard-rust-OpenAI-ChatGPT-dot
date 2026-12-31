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
}
impl Delay {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            line: DelayLine::new(rate, MAX_DELAY_SECONDS),
            samples: f64::from(rate) * 0.25,
            mix: 1.0,
            rate: f64::from(rate),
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
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let wet = self.line.read(self.samples);
        self.line.write(input);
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
