//! Four-line orthogonal feedback network with independent stereo injection.
use crate::delay::DelayLine;
const TIMES: [f64; 4] = [0.0297, 0.0371, 0.0413, 0.0437];
const DIFFUSE_TIMES: [f64; 4] = [0.0047, 0.0073, 0.0053, 0.0089];
#[derive(Debug, Clone)]
struct Allpass {
    line: DelayLine,
    distance: f64,
}
impl Allpass {
    fn new(rate: u32, seconds: f64) -> Self {
        Self {
            line: DelayLine::new(rate, seconds),
            distance: (f64::from(rate) * seconds).round().max(1.0),
        }
    }
    fn sample(&mut self, input: f64) -> f64 {
        let delayed = self.line.read(self.distance);
        let out = delayed - 0.55 * input;
        self.line.write(input + 0.55 * out);
        out
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Reverb {
    lines: [DelayLine; 4],
    distances: [f64; 4],
    damping: f64,
    memory: [f64; 4],
    gains: [f64; 4],
    mix: f64,
    diffusion: f64,
    diffusers: [Allpass; 4],
    frozen: bool,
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
            .chain(DIFFUSE_TIMES)
            .map(|seconds| DelayLine::capacity(rate, seconds) * std::mem::size_of::<f32>())
            .sum()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            lines: TIMES.map(|t| DelayLine::new(rate, t)),
            distances: TIMES.map(|t| (t * f64::from(rate)).round()),
            damping: 0.2,
            memory: [0.0; 4],
            gains: [0.0; 4],
            mix: 0.35,
            diffusion: 0.0,
            diffusers: DIFFUSE_TIMES.map(|t| Allpass::new(rate, t)),
            frozen: false,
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
    pub(crate) fn set_diffusion(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return false;
        }
        self.diffusion = value;
        true
    }
    pub(crate) fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }
    pub(crate) fn sample(&mut self, input: [f64; 2]) -> [f64; 2] {
        let [l, r] = input.map(|x| x.clamp(-16.0, 16.0));
        let a = self.diffusers[0].sample(if self.frozen { 0.0 } else { l });
        let b = self.diffusers[1].sample(a);
        let c = self.diffusers[2].sample(if self.frozen { 0.0 } else { r });
        let d = self.diffusers[3].sample(c);
        let in_l = l * (1.0 - self.diffusion) + b * self.diffusion;
        let in_r = r * (1.0 - self.diffusion) + d * self.diffusion;
        let wet: [f64; 4] = std::array::from_fn(|i| self.lines[i].read(self.distances[i]));
        for (i, v) in wet.into_iter().enumerate() {
            self.memory[i] +=
                (v - self.memory[i]) * if self.frozen { 1.0 } else { 1.0 - self.damping };
        }
        let network = hadamard(self.memory);
        let injection = if self.frozen {
            [0.0; 4]
        } else {
            [in_l, in_r, in_l, -in_r]
        };
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.write(
                injection[i] * 0.3 + network[i] * if self.frozen { 1.0 } else { self.gains[i] },
            );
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
    fn diffusion_changes_tail_and_freeze_excludes_new_input() {
        let mut plain = Reverb::new(8000);
        plain.configure(1.5, 0.1, 1.0);
        let mut diffused = plain.clone();
        assert!(diffused.set_diffusion(1.0));
        assert!(!diffused.set_diffusion(1.1));
        let mut different = 0;
        for i in 0..2000 {
            let input = if i == 0 { [1.0, 0.0] } else { [0.0; 2] };
            different += usize::from(plain.sample(input) != diffused.sample(input));
        }
        assert!(different > 200);
        plain.set_frozen(true);
        let mut twin = plain.clone();
        let mut energy = 0.0;
        for i in 0..16000 {
            let a = plain.sample([0.0; 2]);
            let b = twin.sample([10.0, -10.0]);
            assert_eq!(a, b);
            if i >= 8000 {
                energy += a[0] * a[0] + a[1] * a[1];
            }
        }
        assert!(energy > 1e-6);
        plain.set_frozen(false);
        assert_ne!(plain.sample([1.0, 1.0]), [0.0; 2]);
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
