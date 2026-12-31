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
