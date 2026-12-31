//! Utility signal math and DC preservation/removal.
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(crate) struct DcBlock {
    previous: f64,
    output: f64,
    pole: f64,
    rate: f64,
}
impl DcBlock {
    pub(crate) fn new(rate: u32) -> Self {
        let mut f = Self {
            previous: 0.0,
            output: 0.0,
            pole: 0.0,
            rate: f64::from(rate),
        };
        f.configure(10.0);
        f
    }
    pub(crate) fn configure(&mut self, hz: f64) -> bool {
        if !hz.is_finite() || !(1.0..=100.0).contains(&hz) {
            return false;
        }
        self.pole = (-TAU * hz / self.rate).exp();
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let x = input.clamp(-16.0, 16.0);
        self.output = (x - self.previous + self.pole * self.output).clamp(-16.0, 16.0);
        self.previous = x;
        self.output
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MathMode {
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Minimum,
    Maximum,
    Absolute,
}
impl MathMode {
    pub(crate) fn sample(self, a: f64, b: f64) -> f64 {
        let a = a.clamp(-16.0, 16.0);
        let b = b.clamp(-16.0, 16.0);
        match self {
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => {
                if b.abs() < 1e-12 {
                    0.0
                } else {
                    a / b
                }
            }
            Self::Minimum => a.min(b),
            Self::Maximum => a.max(b),
            Self::Absolute => a.abs(),
        }
        .clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dc_blocker_step_response() {
        let mut f = DcBlock::new(8000);
        assert!(f.configure(10.0));
        assert!(!f.configure(0.0));
        let pole = (-TAU * 10.0 / 8000.0).exp();
        for i in 0..4000 {
            assert!((f.sample(0.5) - 0.5 * pole.powi(i)).abs() < 1e-12);
        }
        assert!((f.sample(0.0) + 0.5).abs() < 1e-12);
    }
    #[test]
    fn math_operations_have_safe_zero_and_clipping() {
        for (mode, y) in [
            (MathMode::Add, -1.0),
            (MathMode::Subtract, 5.0),
            (MathMode::Multiply, -6.0),
            (MathMode::Divide, -2.0 / 3.0),
            (MathMode::Minimum, -3.0),
            (MathMode::Maximum, 2.0),
            (MathMode::Absolute, 2.0),
        ] {
            assert_eq!(mode.sample(2.0, -3.0), y);
        }
        assert_eq!(MathMode::Divide.sample(1.0, 0.0), 0.0);
        assert_eq!(MathMode::Multiply.sample(15.0, 15.0), 16.0);
    }
}

/// Independently smoothed signed mid/side transform, decoded back to L/R.
#[derive(Debug, Clone)]
pub(crate) struct StereoMatrix {
    coefficients: [crate::ramp::Ramp; 4],
}
impl Default for StereoMatrix {
    fn default() -> Self {
        use crate::ramp::Ramp;
        Self {
            coefficients: [
                Ramp::new(1.0),
                Ramp::new(1.0),
                Ramp::new(0.0),
                Ramp::new(0.0),
            ],
        }
    }
}
impl StereoMatrix {
    pub(crate) fn control(&mut self, parameter: u32, value: f64, rate: Option<f64>) -> bool {
        if !(24..=27).contains(&parameter) || !(-2.0..=2.0).contains(&value) {
            return false;
        }
        let r = &mut self.coefficients[(parameter - 24) as usize];
        if let Some(rate) = rate {
            r.target(value, rate);
        } else {
            r.set_now(value);
        }
        true
    }

    pub(crate) fn sample(&mut self, left: f64, right: f64) -> [f64; 2] {
        let mid = (left + right) * 0.5;
        let side = (left - right) * 0.5;
        let [mm, ss, ms, sm] = self.coefficients.each_mut().map(|r| r.tick());
        let m = mid * mm + side * sm;
        let s = side * ss + mid * ms;
        [(m + s).clamp(-16.0, 16.0), (m - s).clamp(-16.0, 16.0)]
    }
}

#[cfg(test)]
mod matrix_tests {
    use super::*;
    #[test]
    fn mid_side_matrix_identity_width_swap_crossfeed_and_ramps() {
        let mut matrix = StereoMatrix::default();
        assert_eq!(matrix.sample(0.5, -0.25), [0.5, -0.25]);
        assert!(matrix.control(25, 0.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [0.125, 0.125]);
        assert!(matrix.control(25, -1.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [-0.25, 0.5]);
        assert!(matrix.control(24, 0.0, None));
        assert!(matrix.control(25, 0.0, None));
        assert!(matrix.control(26, 1.0, None));
        assert!(matrix.control(27, 1.0, None));
        assert_eq!(matrix.sample(0.5, -0.25), [0.5, 0.25]);
        for (id, bad) in [(23, 1.0), (28, 1.0), (24, f64::NAN), (25, -2.1), (26, 2.1)] {
            assert!(!matrix.control(id, bad, None));
        }
        assert!(matrix.control(26, -1.0, Some(8000.0)));
        for i in 1..=40 {
            let side = 0.125 * (1.0 - 2.0 * f64::from(i) / 40.0);
            let [l, r] = matrix.sample(0.5, -0.25);
            assert!((l - (0.375 + side)).abs() < 1e-12);
            assert!((r - (0.375 - side)).abs() < 1e-12);
        }
        assert_eq!(matrix.sample(1000.0, -1000.0), [16.0, 16.0]);
    }
}
