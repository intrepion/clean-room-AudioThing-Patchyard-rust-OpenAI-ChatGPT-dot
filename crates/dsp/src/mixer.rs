//! Four mono input channels with independent gain and constant-power panning.
use std::f64::consts::FRAC_PI_4;

#[derive(Debug, Clone)]
pub(crate) struct Mixer {
    weights: [[f64; 2]; 4],
}
impl Default for Mixer {
    fn default() -> Self {
        Self {
            weights: [[std::f64::consts::FRAC_1_SQRT_2; 2]; 4],
        }
    }
}
impl Mixer {
    pub(crate) fn configure(&mut self, channel: usize, level: f64, pan: f64) -> bool {
        if channel >= 4
            || !level.is_finite()
            || !(0.0..=2.0).contains(&level)
            || !pan.is_finite()
            || !(-1.0..=1.0).contains(&pan)
        {
            return false;
        }
        let (l, r) = if pan == -1.0 {
            (1.0, 0.0)
        } else if pan == 1.0 {
            (0.0, 1.0)
        } else {
            let (sin, cos) = ((pan + 1.0) * FRAC_PI_4).sin_cos();
            (cos, sin)
        };
        self.weights[channel] = [l * level, r * level];
        true
    }
    pub(crate) fn sample(&self, inputs: [f64; 4]) -> [f64; 2] {
        let mut output = [0.0; 2];
        for (input, [l, r]) in inputs.into_iter().zip(self.weights) {
            output[0] += input * l;
            output[1] += input * r;
        }
        output.map(|x| x.clamp(-16.0, 16.0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pan_preserves_power_and_hard_pan_is_exact() {
        let mut m = Mixer::default();
        for p in [-1.0, -0.75, 0.0, 0.75, 1.0] {
            assert!(m.configure(0, 1.0, p));
            let [l, r] = m.sample([1.0, 0.0, 0.0, 0.0]);
            assert!((l * l + r * r - 1.0).abs() < 1e-12);
        }
        assert_eq!(m.sample([1.0, 0.0, 0.0, 0.0]), [0.0, 1.0]);
        assert!(!m.configure(4, 1.0, 0.0));
        assert!(!m.configure(0, 1.0, f64::NAN));
        assert!(m.configure(1, 0.5, -1.0));
        assert_eq!(m.sample([1.0, 0.5, 0.0, 0.0]), [0.25, 1.0]);
    }
}
