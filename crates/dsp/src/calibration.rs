//! Original analytic stereo sine probe; no external media or device access.
#[derive(Debug, Clone)]
pub(crate) struct Calibration {
    enabled: bool,
    phase: f64,
    hz: f64,
    level: f64,
    mode: u8,
}
impl Default for Calibration {
    fn default() -> Self {
        Self {
            enabled: false,
            phase: 0.,
            hz: 1000.,
            level: 0.1,
            mode: 2,
        }
    }
}
impl Calibration {
    pub fn control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            350 if value == 0. || value == 1. => {
                self.enabled = value == 1.;
                self.phase = 0.;
            }
            351 if (20.0..=20000.0).contains(&value) => self.hz = value,
            352 if (0.0..=1.0).contains(&value) => self.level = value,
            353 if (0.0..=3.0).contains(&value) && value.fract() == 0. => self.mode = value as u8,
            _ => return false,
        }
        true
    }
    pub fn sample(&mut self, rate: f64) -> [f64; 2] {
        if !self.enabled {
            return [0.; 2];
        }
        let x = (self.phase * std::f64::consts::TAU).sin() * self.level;
        self.phase = (self.phase + self.hz.min(rate * 0.45) / rate).fract();
        match self.mode {
            0 => [x, 0.],
            1 => [0., x],
            2 => [x, x],
            _ => [x, -x],
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibration_is_silent_by_default_and_has_exact_routes_and_levels() {
        let mut p = Calibration::default();
        assert_eq!(p.sample(8000.), [0.; 2]);
        assert!(p.control(351, 2000.));
        assert!(p.control(352, 0.25));
        for (mode, expected) in [[0.25, 0.], [0., 0.25], [0.25, 0.25], [0.25, -0.25]]
            .into_iter()
            .enumerate()
        {
            assert!(p.control(353, mode as f64));
            assert!(p.control(350, 1.));
            assert_eq!(p.sample(8000.), [0.; 2]);
            assert_eq!(p.sample(8000.), expected);
        }
        assert!(p.control(350, 0.));
        assert_eq!(p.sample(8000.), [0.; 2]);
        for (id, value) in [
            (350, 0.5),
            (351, 19.),
            (351, 20001.),
            (351, f64::NAN),
            (352, -0.1),
            (352, 1.1),
            (353, 1.5),
            (353, 4.),
            (999, 1.),
        ] {
            assert!(!p.control(id, value));
        }
    }
    #[test]
    fn frequency_is_clamped_below_nyquist_at_low_rates() {
        let mut p = Calibration::default();
        assert!(p.control(351, 20000.));
        assert!(p.control(350, 1.));
        p.sample(8000.);
        let [l, r] = p.sample(8000.);
        assert!((l - 0.1 * (0.45 * std::f64::consts::TAU).sin()).abs() < 1e-14);
        assert_eq!(l, r);
    }
}
