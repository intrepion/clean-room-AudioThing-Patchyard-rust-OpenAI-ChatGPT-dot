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
