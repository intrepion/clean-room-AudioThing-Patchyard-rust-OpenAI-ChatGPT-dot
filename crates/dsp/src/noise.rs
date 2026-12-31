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
