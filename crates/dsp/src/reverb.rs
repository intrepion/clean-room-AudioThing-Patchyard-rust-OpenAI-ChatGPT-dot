//! Four-line orthogonal feedback network with independent stereo injection.
use crate::delay::DelayLine;
const TIMES: [f64; 4] = [0.0297, 0.0371, 0.0413, 0.0437];
#[derive(Debug, Clone)]
pub(crate) struct Reverb {
    lines: [DelayLine; 4],
    distances: [f64; 4],
    damping: f64,
    memory: [f64; 4],
    gains: [f64; 4],
    mix: f64,
}
fn hadamard([a, b, c, d]: [f64; 4]) -> [f64; 4] {
    [
        (a + b + c + d) * 0.5,
        (a - b + c - d) * 0.5,
        (a + b - c - d) * 0.5,
        (a - b - c + d) * 0.5,
    ]
}
impl Reverb {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        TIMES
            .into_iter()
            .map(|seconds| DelayLine::capacity(rate, seconds) * std::mem::size_of::<f32>())
            .sum()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            lines: TIMES.map(|t| DelayLine::new(rate, t)),
            distances: TIMES.map(|t| t * f64::from(rate)),
            damping: 0.2,
            memory: [0.0; 4],
            gains: [0.0; 4],
            mix: 0.35,
        };
        s.configure(1.5, 0.2, 0.35);
        s
    }
    pub(crate) fn configure(&mut self, decay: f64, damping: f64, mix: f64) -> bool {
        if !decay.is_finite()
            || !(0.1..=10.0).contains(&decay)
            || !damping.is_finite()
            || !(0.0..=0.99).contains(&damping)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.gains = TIMES.map(|t| 10.0_f64.powf(-3.0 * t / decay));
        self.damping = damping;
        self.mix = mix;
        true
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let [l, r] = input.map(|x| x.clamp(-16.0, 16.0));
        let wet: [f64; 4] = std::array::from_fn(|i| self.lines[i].read(self.distances[i]));
        for (i, v) in wet.into_iter().enumerate() {
            self.memory[i] += (v - self.memory[i]) * (1.0 - self.damping);
        }
        let network = hadamard(self.memory);
        let injection = [l, r, l, -r];
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.write(injection[i] * 0.3 + network[i] * self.gains[i]);
        }
        [
            l * (1.0 - self.mix) + (wet[0] + wet[2]) * 0.5 * self.mix,
            r * (1.0 - self.mix) + (wet[1] + wet[3]) * 0.5 * self.mix,
        ]
        .map(|v| v.clamp(-16.0, 16.0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feedback_matrix_preserves_energy() {
        let input = [0.5, -0.7, 0.3, 0.9];
        let output = hadamard(input);
        let energy = |x: [f64; 4]| x.into_iter().map(|v| v * v).sum::<f64>();
        assert!((energy(input) - energy(output)).abs() < 1e-12);
    }
    #[test]
    fn stereo_impulse_reverberates_and_decays() {
        let mut r = Reverb::new(8000);
        assert!(r.configure(0.5, 0.15, 1.0));
        assert!(!r.configure(0.0, 0.15, 1.0));
        let mut early = 0.0;
        let mut late = 0.0;
        let mut spread = 0.0;
        for i in 0..16000 {
            let [a, b] = r.sample(if i == 0 { [1.0, 0.0] } else { [0.0; 2] });
            if i < 200 {
                assert_eq!([a, b], [0.0; 2]);
            }
            if i < 4000 {
                early += a * a + b * b;
            } else if i > 12000 {
                late += a * a + b * b;
            }
            spread += (a - b).abs();
            assert!(a.is_finite() && b.is_finite());
        }
        assert!(early > 0.01);
        assert!(late < early * 1e-6);
        assert!(spread > 0.1);
    }
}
