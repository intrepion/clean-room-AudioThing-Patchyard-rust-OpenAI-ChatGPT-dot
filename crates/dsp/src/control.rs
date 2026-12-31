//! Sample-clock control generators and processors.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrSettings {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}
impl Default for AdsrSettings {
    fn default() -> Self {
        Self {
            attack: 0.01,
            decay: 0.2,
            sustain: 0.65,
            release: 0.3,
        }
    }
}
impl AdsrSettings {
    fn valid(self) -> bool {
        [self.attack, self.decay, self.release]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=30.0).contains(&v))
            && self.sustain.is_finite()
            && (0.0..=1.0).contains(&self.sustain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub(crate) struct Adsr {
    settings: AdsrSettings,
    stage: Stage,
    value: f64,
    start: f64,
    goal: f64,
    length: u32,
    elapsed: u32,
    held: bool,
}
impl Default for Adsr {
    fn default() -> Self {
        Self {
            settings: AdsrSettings::default(),
            stage: Stage::Idle,
            value: 0.0,
            start: 0.0,
            goal: 0.0,
            length: 0,
            elapsed: 0,
            held: false,
        }
    }
}
impl Adsr {
    pub(crate) fn configure(&mut self, settings: AdsrSettings) -> bool {
        if !settings.valid() {
            return false;
        }
        self.settings = settings;
        true
    }

    fn begin(&mut self, stage: Stage, rate: f64) {
        self.stage = stage;
        let (goal, seconds) = match stage {
            Stage::Attack => (1.0, self.settings.attack),
            Stage::Decay | Stage::Sustain => (self.settings.sustain, self.settings.decay),
            Stage::Release => (0.0, self.settings.release),
            Stage::Idle => (0.0, 0.0),
        };
        self.start = self.value;
        self.goal = goal;
        self.length = (seconds * rate).round() as u32;
        self.elapsed = 0;
    }

    pub(crate) fn sample(&mut self, gate: f64, rate: f64) -> f64 {
        let high = gate >= 0.5;
        if high && !self.held {
            self.begin(Stage::Attack, rate);
        }
        if !high && self.held {
            self.begin(Stage::Release, rate);
        }
        self.held = high;
        // Skip instantaneous stages without consuming a sample; at most three transitions.
        loop {
            match self.stage {
                Stage::Idle => {
                    self.value = 0.0;
                    return self.value;
                }
                Stage::Sustain => {
                    self.value = self.settings.sustain;
                    return self.value;
                }
                _ => {}
            }
            if self.length == 0 {
                self.value = self.goal;
            } else {
                self.elapsed += 1;
                self.value = self.start
                    + (self.goal - self.start) * f64::from(self.elapsed) / f64::from(self.length);
                if self.elapsed < self.length {
                    return self.value;
                }
                self.value = self.goal;
            }
            let instantaneous = self.length == 0;
            self.begin(
                match self.stage {
                    Stage::Attack => Stage::Decay,
                    Stage::Decay => Stage::Sustain,
                    _ => Stage::Idle,
                },
                rate,
            );
            if !instantaneous {
                return self.value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adsr_exact_sample_counts_and_release_from_current_level() {
        let mut e = Adsr::default();
        assert!(e.configure(AdsrSettings {
            attack: 0.0005,
            decay: 0.0005,
            sustain: 0.5,
            release: 0.0005
        }));
        assert_eq!(e.sample(0.0, 8000.0), 0.0);
        for expected in [0.25, 0.5, 0.75, 1.0, 0.875, 0.75, 0.625, 0.5, 0.5] {
            assert_eq!(e.sample(1.0, 8000.0), expected);
        }
        for expected in [0.375, 0.25, 0.125, 0.0, 0.0] {
            assert_eq!(e.sample(0.0, 8000.0), expected);
        }
        assert_eq!(e.sample(1.0, 8000.0), 0.25);
        assert_eq!(e.sample(0.0, 8000.0), 0.1875);
        assert_eq!(e.sample(1.0, 8000.0), 0.390625);
    }
    #[test]
    fn zero_segments_and_bad_settings_are_safe() {
        let mut e = Adsr::default();
        assert!(e.configure(AdsrSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 0.8,
            release: 0.0
        }));
        assert!(!e.configure(AdsrSettings {
            attack: f64::NAN,
            ..AdsrSettings::default()
        }));
        assert!(!e.configure(AdsrSettings {
            sustain: 1.1,
            ..AdsrSettings::default()
        }));
        assert_eq!(e.sample(1.0, 48000.0), 0.8);
        assert_eq!(e.sample(0.0, 48000.0), 0.0);
    }
}
