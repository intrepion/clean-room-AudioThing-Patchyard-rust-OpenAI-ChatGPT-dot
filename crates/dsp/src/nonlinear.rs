//! Original mathematical transfer curves and sample quantization.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ShapeMode {
    Soft,
    Fold,
}
#[derive(Debug, Clone)]
pub(crate) struct Shaper {
    mode: ShapeMode,
    drive: f64,
    mix: f64,
}
impl Shaper {
    pub(crate) fn new(mode: ShapeMode) -> Self {
        Self {
            mode,
            drive: 1.0,
            mix: 1.0,
        }
    }
    pub(crate) fn configure(&mut self, drive: f64, mix: f64) -> bool {
        if !drive.is_finite()
            || !(0.1..=20.0).contains(&drive)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return false;
        }
        self.drive = drive;
        self.mix = mix;
        true
    }
    pub(crate) fn sample(&self, input: f64) -> f64 {
        let dry = input.clamp(-16.0, 16.0);
        let x = dry * self.drive;
        let wet = match self.mode {
            ShapeMode::Soft => x.tanh(),
            // Reflect a linear signal at alternating +/-1 limits, including negative input.
            ShapeMode::Fold => 1.0 - ((x + 1.0).rem_euclid(4.0) - 2.0).abs(),
        };
        dry * (1.0 - self.mix) + wet * self.mix
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturator_and_folder_are_bounded_odd_curves() {
        let mut fold = Shaper::new(ShapeMode::Fold);
        for (x, y) in [
            (0.0, 0.0),
            (0.5, 0.5),
            (1.0, 1.0),
            (1.5, 0.5),
            (2.0, 0.0),
            (3.0, -1.0),
            (-1.5, -0.5),
        ] {
            assert_eq!(fold.sample(x), y);
        }
        assert!(fold.configure(2.0, 0.5));
        assert_eq!(fold.sample(0.75), 0.625);
        assert!(!fold.configure(f64::NAN, 0.5));
        let mut soft = Shaper::new(ShapeMode::Soft);
        soft.configure(4.0, 1.0);
        for i in -160..=160 {
            let x = f64::from(i) / 10.0;
            let y = soft.sample(x);
            assert!(y.abs() <= 1.0);
            assert!((y + soft.sample(-x)).abs() < 1e-12);
        }
        assert!((soft.sample(1.0) - 4.0_f64.tanh()).abs() < 1e-12);
    }
}
