//! Bounded time-domain dynamics with explicit sidechain routing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorSettings {
    pub threshold: f64,
    pub ratio: f64,
    pub attack: f64,
    pub release: f64,
    pub makeup: f64,
}
impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            threshold: 0.5,
            ratio: 4.0,
            attack: 0.01,
            release: 0.1,
            makeup: 1.0,
        }
    }
}
fn coefficient(seconds: f64, rate: f64) -> f64 {
    if seconds == 0.0 {
        1.0
    } else {
        -(-1.0 / (seconds * rate)).exp_m1()
    }
}
#[derive(Debug, Clone)]
pub(crate) struct Compressor {
    settings: CompressorSettings,
    attack: f64,
    release: f64,
    envelope: f64,
    rate: f64,
}
impl Compressor {
    pub(crate) fn new(rate: u32) -> Self {
        let mut s = Self {
            settings: CompressorSettings::default(),
            attack: 0.0,
            release: 0.0,
            envelope: 0.0,
            rate: f64::from(rate),
        };
        s.configure(s.settings);
        s
    }
    pub(crate) fn configure(&mut self, s: CompressorSettings) -> bool {
        if !s.threshold.is_finite()
            || !(0.001..=1.0).contains(&s.threshold)
            || !s.ratio.is_finite()
            || !(1.0..=20.0).contains(&s.ratio)
            || ![s.attack, s.release]
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=2.0).contains(&v))
            || !s.makeup.is_finite()
            || !(0.0..=4.0).contains(&s.makeup)
        {
            return false;
        }
        self.settings = s;
        self.attack = coefficient(s.attack, self.rate);
        self.release = coefficient(s.release, self.rate);
        true
    }
    pub(crate) fn sample(&mut self, input: f64, sidechain: f64) -> f64 {
        let detector = sidechain.abs().min(16.0);
        let alpha = if detector > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope += (detector - self.envelope) * alpha;
        let gain = if self.envelope > self.settings.threshold {
            (self.envelope / self.settings.threshold).powf(1.0 / self.settings.ratio - 1.0)
        } else {
            1.0
        };
        (input.clamp(-16.0, 16.0) * gain * self.settings.makeup).clamp(-16.0, 16.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_ratio_and_sidechain_curve() {
        let mut c = Compressor::new(48000);
        assert!(c.configure(CompressorSettings {
            threshold: 0.25,
            ratio: 2.0,
            attack: 0.0,
            release: 0.0,
            makeup: 1.0
        }));
        assert_eq!(c.sample(0.2, 0.2), 0.2);
        assert_eq!(c.sample(1.0, 1.0), 0.5);
        assert_eq!(c.sample(-0.4, 1.0), -0.2);
        assert!(!c.configure(CompressorSettings {
            ratio: 0.0,
            ..CompressorSettings::default()
        }));
        assert_eq!(c.sample(1.0, 1.0), 0.5);
    }
    #[test]
    fn time_constants_and_recovery() {
        let mut c = Compressor::new(8000);
        c.configure(CompressorSettings {
            threshold: 0.25,
            ratio: 4.0,
            attack: 0.01,
            release: 0.02,
            makeup: 1.0,
        });
        for _ in 0..80 {
            c.sample(1.0, 1.0);
        }
        let peak = 1.0 - (-1.0_f64).exp();
        assert!((c.envelope - peak).abs() < 1e-12);
        for _ in 0..160 {
            c.sample(1.0, 0.0);
        }
        assert!((c.envelope - peak * (-1.0_f64).exp()).abs() < 1e-12);
        assert_eq!(c.sample(0.2, 0.0), 0.2);
    }
}
