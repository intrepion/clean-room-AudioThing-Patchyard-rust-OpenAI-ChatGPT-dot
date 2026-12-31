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
