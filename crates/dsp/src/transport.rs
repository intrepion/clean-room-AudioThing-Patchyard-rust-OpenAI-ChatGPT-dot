//! Deterministic integer phase accumulator; no drift from repeatedly rounding beat lengths.
const MICRO: u64 = 1_000_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportPosition {
    pub rendered_frames: u64,
    pub beat: u64,
    pub phase_numerator: u64,
    pub phase_denominator: u64,
    pub playing: bool,
}
#[derive(Debug, Clone, Copy)]
pub struct ClockFrame {
    pub position: TransportPosition,
    pub beat_pulse: bool,
    pub epoch: u64,
}
#[derive(Debug, Clone)]
pub(crate) struct Transport {
    position: TransportPosition,
    tempo_micro: u64,
    pending: bool,
    epoch: u64,
}
impl Transport {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            position: TransportPosition {
                rendered_frames: 0,
                beat: 0,
                phase_numerator: 0,
                phase_denominator: u64::from(rate) * 60 * MICRO,
                playing: false,
            },
            tempo_micro: 120 * MICRO,
            pending: true,
            epoch: 0,
        }
    }
    pub(crate) fn set_tempo(&mut self, bpm: f64) -> bool {
        if !bpm.is_finite() || !(20.0..=300.0).contains(&bpm) {
            return false;
        }
        self.tempo_micro = (bpm * MICRO as f64).round() as u64;
        true
    }
    pub(crate) fn tempo(&self) -> f64 {
        self.tempo_micro as f64 / MICRO as f64
    }
    pub(crate) fn play(&mut self, playing: bool) {
        self.position.playing = playing;
    }
    pub(crate) fn reset(&mut self) {
        self.position.beat = 0;
        self.position.phase_numerator = 0;
        self.pending = true;
        self.epoch = self.epoch.wrapping_add(1);
    }
    pub(crate) fn position(&self) -> TransportPosition {
        self.position
    }
    pub(crate) fn tick(&mut self) -> ClockFrame {
        let frame = ClockFrame {
            position: self.position,
            beat_pulse: self.position.playing && self.pending,
            epoch: self.epoch,
        };
        self.position.rendered_frames = self.position.rendered_frames.saturating_add(1);
        if self.position.playing {
            self.pending = false;
            self.position.phase_numerator += self.tempo_micro;
            if self.position.phase_numerator >= self.position.phase_denominator {
                self.position.phase_numerator -= self.position.phase_denominator;
                self.position.beat = self.position.beat.saturating_add(1);
                self.pending = true;
            }
        }
        frame
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_has_exact_integer_phase_and_pause_resume_reset() {
        let mut t = Transport::new(8000);
        assert!(!t.tick().beat_pulse);
        t.play(true);
        for i in 0..8001 {
            let f = t.tick();
            assert_eq!(f.beat_pulse, i % 4000 == 0);
            assert_eq!(f.position.beat, (i / 4000) as u64);
        }
        t.play(false);
        let p = t.position();
        for _ in 0..123 {
            assert!(!t.tick().beat_pulse);
        }
        assert_eq!(t.position().phase_numerator, p.phase_numerator);
        t.play(true);
        assert!(!t.tick().beat_pulse);
        t.reset();
        assert!(t.tick().beat_pulse);
    }
    #[test]
    fn fractional_tempo_does_not_accumulate_rounded_period_error() {
        let mut t = Transport::new(44100);
        assert!(t.set_tempo(123.456789));
        assert!(!t.set_tempo(f64::NAN));
        t.play(true);
        let n = 1_000_003u64;
        for _ in 0..n {
            t.tick();
        }
        let p = t.position();
        let exact = n as u128 * 123_456_789u128;
        assert_eq!(
            p.beat as u128 * p.phase_denominator as u128 + p.phase_numerator as u128,
            exact
        );
    }
}
