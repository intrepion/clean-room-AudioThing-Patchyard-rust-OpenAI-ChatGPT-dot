//! Bounded clocked pattern sequencer; no musical content is built in.
use crate::control::Edge;
pub const MAX_STEPS: usize = 64;

#[derive(Debug, Clone)]
pub(crate) struct Sequence {
    length: usize,
    pitches: [f64; MAX_STEPS],
    mask: u64,
    width: f64,
    next: usize,
    current: usize,
    remaining: u32,
    clock: Edge,
    reset: Edge,
}
impl Default for Sequence {
    fn default() -> Self {
        Self {
            length: 16,
            pitches: [0.0; MAX_STEPS],
            mask: 0,
            width: 0.05,
            next: 0,
            current: 0,
            remaining: 0,
            clock: Edge::default(),
            reset: Edge::default(),
        }
    }
}
impl Sequence {
    pub(crate) fn configure(&mut self, length: usize, mask: u64, width: f64) -> bool {
        if !(1..=MAX_STEPS).contains(&length)
            || !width.is_finite()
            || !(0.00001..=1.0).contains(&width)
            || (length < 64 && mask >> length != 0)
        {
            return false;
        }
        self.length = length;
        self.mask = mask;
        self.width = width;
        self.restart();
        true
    }
    pub(crate) fn configure_pitch(&mut self, pitches: &[f64], mask: u64, width: f64) -> bool {
        if !pitches
            .iter()
            .all(|x| x.is_finite() && (-10.0..=10.0).contains(x))
        {
            return false;
        }
        if !self.configure(pitches.len(), mask, width) {
            return false;
        }
        self.pitches.fill(0.0);
        self.pitches[..pitches.len()].copy_from_slice(pitches);
        true
    }
    pub(crate) fn sample_pitch(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        let [gate, _] = self.sample(clock, reset, rate);
        [self.pitches[self.current], gate]
    }
    fn restart(&mut self) {
        self.next = 0;
        self.current = 0;
        self.remaining = 0;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        // Reset before processing a simultaneous clock, so step zero fires.
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) {
            self.current = self.next;
            self.next = (self.next + 1) % self.length;
            self.remaining = if self.mask & (1u64 << self.current) != 0 {
                (self.width * rate).round().max(1.0) as u32
            } else {
                0
            };
        }
        let gate = if self.remaining > 0 {
            self.remaining -= 1;
            1.0
        } else {
            0.0
        };
        [gate, self.current as f64]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_and_gate_lanes_wrap_and_rests_do_not_drop_pitch() {
        let mut s = Sequence::default();
        assert!(s.configure_pitch(&[-0.5, 0.0, 0.75], 0b101, 0.000125));
        assert!(!s.configure_pitch(&[f64::NAN], 1, 0.01));
        for want in [[-0.5, 1.0], [0.0, 0.0], [0.75, 1.0], [-0.5, 1.0]] {
            assert_eq!(s.sample_pitch(1.0, 0.0, 8000.0), want);
            assert_eq!(s.sample_pitch(0.0, 0.0, 8000.0), [want[0], 0.0]);
        }
    }

    #[test]
    fn gated_steps_wrap_and_reset_including_simultaneous_clock() {
        let mut s = Sequence::default();
        assert!(s.configure(3, 0b101, 0.00025));
        assert!(!s.configure(3, 8, 0.1));
        for (clock, reset, want) in [
            (1.0, 0.0, [1.0, 0.0]),
            (0.0, 0.0, [1.0, 0.0]),
            (0.0, 0.0, [0.0, 0.0]),
            (1.0, 0.0, [0.0, 1.0]),
            (0.0, 0.0, [0.0, 1.0]),
            (1.0, 0.0, [1.0, 2.0]),
            (0.0, 0.0, [1.0, 2.0]),
            (1.0, 0.0, [1.0, 0.0]),
            (0.0, 0.0, [1.0, 0.0]),
            (1.0, 1.0, [1.0, 0.0]),
        ] {
            assert_eq!(s.sample(clock, reset, 8000.0), want);
        }
        assert!(s.configure(64, u64::MAX, 0.001));
    }
}
