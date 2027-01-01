//! Deterministic integer phase accumulator; no drift from repeatedly rounding beat lengths.
const MICRO: u64 = 1_000_000;
pub const MAX_TEMPO_EVENTS: usize = 128;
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
    events: [(u64, u64); MAX_TEMPO_EVENTS],
    event_count: usize,
}
impl Transport {
    pub(crate) fn new(rate: u32) -> Self {
        Self::with_denominator(u64::from(rate) * 60 * MICRO)
    }
    /// Only the fixed host I/O path uses fractional sample rates.
    /// The phase denominator is rounded once, not at each block or beat.
    pub(crate) fn for_host_rate(rate: f64) -> Self {
        Self::with_denominator((rate * 60.0 * MICRO as f64).round() as u64)
    }
    fn with_denominator(denominator: u64) -> Self {
        Self {
            position: TransportPosition {
                rendered_frames: 0,
                beat: 0,
                phase_numerator: 0,
                phase_denominator: denominator,
                playing: false,
            },
            tempo_micro: 120 * MICRO,
            pending: true,
            epoch: 0,
            events: [(0, 0); MAX_TEMPO_EVENTS],
            event_count: 0,
        }
    }
    pub(crate) fn set_tempo(&mut self, bpm: f64) -> bool {
        if !bpm.is_finite() || !(20.0..=300.0).contains(&bpm) {
            return false;
        }
        self.tempo_micro = (bpm * MICRO as f64).round() as u64;
        true
    }
    /// Absolute render-frame changes, consumed before that sample's clock tick.
    /// Insertion happens outside the sample callback; the queue never allocates.
    pub(crate) fn schedule(&mut self, frame: u64, bpm: f64) -> bool {
        if !(20.0..=300.0).contains(&bpm)
            || frame < self.position.rendered_frames
            || self.event_count == MAX_TEMPO_EVENTS
        {
            return false;
        }
        let Err(index) = self.events[..self.event_count].binary_search_by_key(&frame, |e| e.0)
        else {
            return false;
        };
        self.events.copy_within(index..self.event_count, index + 1);
        self.events[index] = (frame, (bpm * MICRO as f64).round() as u64);
        self.event_count += 1;
        true
    }
    pub(crate) fn clear_scheduled(&mut self) {
        self.event_count = 0;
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
    /// Synchronize a nonnegative host beat encoded in signed Q31.
    /// Suppress tiny rounding differences at ordinary block boundaries.
    pub(crate) fn sync_q31(&mut self, beat: i64) -> bool {
        if beat < 0 {
            self.reset();
            self.play(false);
            return false;
        }
        let denominator = u128::from(self.position.phase_denominator);
        let target = (beat as u128 * denominator + (1 << 30)) >> 31;
        let actual = u128::from(self.position.beat) * denominator
            + u128::from(self.position.phase_numerator);
        // Half a sample is enough to absorb Q31 quantization, but not a real seek.
        if actual.abs_diff(target) > u128::from(self.tempo_micro / 2) {
            self.position.beat = (target / denominator) as u64;
            self.position.phase_numerator = (target % denominator) as u64;
            self.pending = self.position.phase_numerator == 0;
            self.epoch = self.epoch.wrapping_add(1);
        }
        true
    }
    pub(crate) fn position(&self) -> TransportPosition {
        self.position
    }
    pub(crate) fn tick(&mut self) -> ClockFrame {
        if self.event_count > 0 && self.events[0].0 == self.position.rendered_frames {
            self.tempo_micro = self.events[0].1;
            self.events.copy_within(1..self.event_count, 0);
            self.event_count -= 1;
        }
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
    fn scheduled_tempo_changes_integrate_exactly_at_absolute_frames() {
        let mut t = Transport::new(8000);
        assert!(t.schedule(300, 60.));
        assert!(t.schedule(100, 180.));
        assert!(!t.schedule(100, 90.));
        assert!(!t.schedule(5, f64::NAN));
        t.play(true);
        for i in 0..500 {
            t.tick();
            assert_eq!(
                t.tempo(),
                if i < 100 {
                    120.
                } else if i < 300 {
                    180.
                } else {
                    60.
                }
            );
        }
        assert_eq!(t.position().phase_numerator, 60_000_000_000);
        assert!(!t.schedule(499, 90.));
        for i in 500..628 {
            assert!(t.schedule(i, 120.));
        }
        assert!(!t.schedule(628, 120.));
        t.clear_scheduled();
        assert!(t.schedule(500, 90.));
        t.play(false);
        t.tick();
        assert_eq!(t.tempo(), 90.);
    }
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

/// Rational pulses per master beat, synchronized to the master position.
#[derive(Debug, Clone)]
pub(crate) struct Division {
    numerator: u8,
    denominator: u8,
    swing: u16,
    phase_offset: u16,
    last: Option<(u64, u128)>,
}
impl Default for Division {
    fn default() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
            swing: 500,
            phase_offset: 0,
            last: None,
        }
    }
}
impl Division {
    pub(crate) fn configure(&mut self, numerator: u8, denominator: u8) -> bool {
        if !(1..=64).contains(&numerator) || !(1..=64).contains(&denominator) {
            return false;
        }
        self.numerator = numerator;
        self.denominator = denominator;
        self.last = None;
        true
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if !value.is_finite() || value.fract() != 0. {
            return false;
        }
        match id {
            720 if (1.0..=64.).contains(&value) => self.numerator = value as u8,
            721 if (1.0..=64.).contains(&value) => self.denominator = value as u8,
            722 if (500.0..=750.).contains(&value) => self.swing = value as u16,
            723 if (0.0..=999.).contains(&value) => self.phase_offset = value as u16,
            _ => return false,
        }
        self.last = None;
        true
    }
    pub(crate) fn sample(&mut self, frame: ClockFrame) -> [f64; 2] {
        if !frame.position.playing {
            return [0.0; 2];
        }
        let p = frame.position;
        let top = (u128::from(p.beat) * u128::from(p.phase_denominator)
            + u128::from(p.phase_numerator))
            * u128::from(self.numerator);
        let bottom = u128::from(p.phase_denominator) * u128::from(self.denominator);
        let (index, phase) = if self.swing == 500 && self.phase_offset == 0 {
            (top / bottom, (top % bottom) as f64 / bottom as f64)
        } else {
            // Split whole index before scaling. The bounded remainder avoids
            // overflowing large host positions while preserving exact offset.
            let unit = bottom * 1000;
            let offset = (top % bottom) * 1000 + bottom * u128::from(self.phase_offset);
            let whole = top / bottom + offset / unit;
            let fraction = offset % unit;
            let pair = whole / 2;
            let scaled = (whole % 2) * unit + fraction;
            let boundary = 2 * bottom * u128::from(self.swing);
            if scaled < boundary {
                (pair * 2, scaled as f64 / boundary as f64)
            } else {
                (
                    pair * 2 + 1,
                    (scaled - boundary) as f64 / (2 * unit - boundary) as f64,
                )
            }
        };
        let key = (frame.epoch, index);
        let pulse = self.last != Some(key);
        self.last = Some(key);
        [f64::from(pulse), phase]
    }
}
#[cfg(test)]
mod division_tests {
    use super::*;
    #[test]
    fn rational_triplets_and_half_speed_are_sample_exact() {
        let mut t = Transport::new(8000);
        let mut multiply = Division::default();
        let mut divide = Division::default();
        assert!(multiply.configure(3, 1));
        assert!(divide.configure(1, 2));
        assert!(!divide.configure(1, 0));
        t.play(true);
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..8001 {
            let frame = t.tick();
            if multiply.sample(frame)[0] == 1.0 {
                a.push(i);
            }
            if divide.sample(frame)[0] == 1.0 {
                b.push(i);
            }
        }
        assert_eq!(a, [0, 1334, 2667, 4000, 5334, 6667, 8000]);
        assert_eq!(b, [0, 8000]);
        t.play(false);
        assert_eq!(multiply.sample(t.tick()), [0.0; 2]);
        t.play(true);
        assert_eq!(multiply.sample(t.tick())[0], 0.0);
        t.reset();
        assert_eq!(multiply.sample(t.tick()), [1.0, 0.0]);
    }
}

#[cfg(test)]
mod host_sync_tests {
    use super::*;
    #[test]
    fn q31_host_seek_pause_and_fraction() {
        let mut t = Transport::new(48000);
        assert!(t.sync_q31(0));
        assert!(t.sync_q31(3 * (1 << 31) + (1 << 30)));
        assert_eq!(t.position().beat, 3);
        assert_eq!(
            t.position().phase_numerator,
            t.position().phase_denominator / 2
        );
        t.play(true);
        let tick = t.tick();
        assert!(tick.position.playing);
        let frame = t.position().rendered_frames;
        assert!(!t.sync_q31(-1));
        assert_eq!(t.position().beat, 0);
        assert!(!t.position().playing);
        assert_eq!(t.position().rendered_frames, frame);
    }
}

#[cfg(test)]
mod swing_tests {
    use super::*;
    #[test]
    fn rational_swing_preserves_pair_duration_and_exact_neutral() {
        let mut t = Transport::new(8000);
        let mut straight = Division::default();
        let mut swung = Division::default();
        assert!(straight.configure(2, 1));
        assert!(swung.control(720, 2.));
        assert!(swung.control(722, 625.));
        assert!(!swung.control(722, 499.));
        assert!(!swung.control(721, 0.));
        t.play(true);
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..8001 {
            let frame = t.tick();
            let x = straight.sample(frame);
            let y = swung.sample(frame);
            assert!((0.0..1.).contains(&y[1]));
            if x[0] == 1. {
                a.push(i);
            }
            if y[0] == 1. {
                b.push(i);
            }
        }
        assert_eq!(a, [0, 2000, 4000, 6000, 8000]);
        assert_eq!(b, [0, 2500, 4000, 6500, 8000]);
        t.reset();
        assert!(swung.control(722, 500.));
        for _ in 0..8001 {
            let frame = t.tick();
            assert_eq!(straight.sample(frame), swung.sample(frame));
        }
    }
}

#[cfg(test)]
mod subdivision_offset_tests {
    use super::*;
    #[test]
    fn phase_offset_advances_grid_without_accumulated_drift_and_resets_by_epoch() {
        let mut t = Transport::new(8000);
        let mut clock = Division::default();
        assert!(clock.configure(2, 1));
        assert!(clock.control(723, 250.));
        assert!(!clock.control(723, 1000.));
        t.play(true);
        let mut pulses = Vec::new();
        for i in 0..8001 {
            let v = clock.sample(t.tick());
            if i == 0 {
                assert_eq!(v, [1., 0.25]);
            }
            if v[0] == 1. {
                pulses.push(i);
            }
        }
        assert_eq!(pulses, [0, 1500, 3500, 5500, 7500]);
        t.reset();
        assert_eq!(clock.sample(t.tick()), [1., 0.25]);
        assert!(clock.control(722, 625.));
        t.reset();
        assert_eq!(clock.sample(t.tick()), [1., 0.2]);
    }
}

/// Shared transport beat and downbeat pulses. No additional phase accumulator.
#[derive(Debug, Clone)]
pub(crate) struct BarCounter {
    beats: u8,
}
impl Default for BarCounter {
    fn default() -> Self {
        Self { beats: 4 }
    }
}
impl BarCounter {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if id != 724 || !(1.0..=32.).contains(&value) || value.fract() != 0. {
            return false;
        }
        self.beats = value as u8;
        true
    }
    pub(crate) fn sample(&self, frame: ClockFrame) -> [f64; 2] {
        let beat = frame.position.playing && frame.beat_pulse;
        [
            f64::from(beat),
            f64::from(beat && frame.position.beat.is_multiple_of(u64::from(self.beats))),
        ]
    }
}
#[cfg(test)]
mod bar_tests {
    use super::*;
    #[test]
    fn bar_counter_shares_exact_beat_and_downbeat_events_and_respects_seek() {
        let mut t = Transport::new(8000);
        let mut b = BarCounter::default();
        assert!(b.control(724, 3.));
        assert!(!b.control(724, 0.));
        assert!(!b.control(724, 3.5));
        t.play(true);
        let mut beats = Vec::new();
        let mut bars = Vec::new();
        for i in 0..24001 {
            let [beat, bar] = b.sample(t.tick());
            if beat == 1. {
                beats.push(i);
            }
            if bar == 1. {
                bars.push(i);
            }
        }
        assert_eq!(beats, [0, 4000, 8000, 12000, 16000, 20000, 24000]);
        assert_eq!(bars, [0, 12000, 24000]);
        t.play(false);
        assert_eq!(b.sample(t.tick()), [0.; 2]);
        t.play(true);
        t.reset();
        assert_eq!(b.sample(t.tick()), [1.; 2]);
        assert!(t.sync_q31(2 * (1 << 31)));
        assert_eq!(b.sample(t.tick()), [1., 0.]);
    }
}
