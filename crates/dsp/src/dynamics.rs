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

use crate::delay::DelayLine;
use std::collections::VecDeque;
pub(crate) const LOOKAHEAD_SECONDS: f64 = 0.005;
#[derive(Debug, Clone)]
pub(crate) struct Limiter {
    line: DelayLine,
    window: VecDeque<(u64, f64)>,
    ahead: u64,
    cursor: u64,
    rate: f64,
    ceiling: f64,
    release: f64,
    gain: f64,
}
impl Limiter {
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        DelayLine::capacity(rate, LOOKAHEAD_SECONDS) * std::mem::size_of::<f32>()
            + ((f64::from(rate) * LOOKAHEAD_SECONDS).round() as usize + 1)
                * std::mem::size_of::<(u64, f64)>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        let ahead = (f64::from(rate) * LOOKAHEAD_SECONDS).round() as u64;
        Self {
            line: DelayLine::new(rate, LOOKAHEAD_SECONDS),
            window: VecDeque::with_capacity(ahead as usize + 1),
            ahead,
            cursor: 0,
            rate: f64::from(rate),
            ceiling: 0.95,
            release: coefficient(0.08, f64::from(rate)),
            gain: 1.0,
        }
    }
    pub(crate) fn configure(&mut self, ceiling: f64, release: f64) -> bool {
        if !ceiling.is_finite()
            || !(0.01..=1.0).contains(&ceiling)
            || !release.is_finite()
            || !(0.0..=2.0).contains(&release)
        {
            return false;
        }
        self.ceiling = ceiling;
        self.release = coefficient(release, self.rate);
        true
    }
    pub(crate) fn sample(&mut self, input: f64) -> f64 {
        let input = input.clamp(-16.0, 16.0);
        let peak = input.abs();
        while self
            .window
            .front()
            .is_some_and(|&(index, _)| self.cursor.wrapping_sub(index) > self.ahead)
        {
            self.window.pop_front();
        }
        while self.window.back().is_some_and(|&(_, v)| v <= peak) {
            self.window.pop_back();
        }
        self.window.push_back((self.cursor, peak));
        self.cursor = self.cursor.wrapping_add(1);
        let max = self.window.front().map_or(0.0, |&(_, v)| v);
        let desired = if max > self.ceiling {
            self.ceiling / max
        } else {
            1.0
        };
        if desired < self.gain {
            self.gain = desired;
        } else {
            self.gain += (desired - self.gain) * self.release;
        }
        let delayed = self.line.read(self.ahead as f64);
        self.line.write(input);
        (delayed * self.gain).clamp(-self.ceiling, self.ceiling)
    }
}
#[cfg(test)]
mod limiter_tests {
    use super::*;
    #[test]
    fn lookahead_latency_and_window_ceiling() {
        let mut l = Limiter::new(8000);
        assert!(l.configure(0.5, 0.0));
        assert!(!l.configure(1.1, 0.0));
        let capacity = l.window.capacity();
        for i in 0..96 {
            let y = l.sample(if i == 0 {
                2.0
            } else if i == 45 {
                -4.0
            } else {
                0.0
            });
            assert_eq!(
                y,
                if i == 40 {
                    0.5
                } else if i == 85 {
                    -0.5
                } else {
                    0.0
                }
            );
        }
        for i in 0..10000 {
            assert!(l.sample(f64::from(i % 17) / 2.0).abs() <= 0.5);
        }
        assert_eq!(l.window.capacity(), capacity);
    }
}
