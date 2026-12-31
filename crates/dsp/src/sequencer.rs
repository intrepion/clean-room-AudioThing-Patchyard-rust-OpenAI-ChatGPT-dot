//! Bounded clocked pattern sequencer; no musical content is built in.
use crate::control::Edge;
pub const MAX_STEPS: usize = 64;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepOrder {
    #[default]
    Forward,
    Random,
}
fn draw(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *state;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn bounded(state: &mut u64, bound: usize) -> usize {
    ((u128::from(draw(state)) * bound as u128) >> 64) as usize
}

#[derive(Debug, Clone)]
pub(crate) struct Sequence {
    length: usize,
    order: StepOrder,
    probability: [u8; MAX_STEPS],
    seed: u64,
    random: u64,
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
            order: StepOrder::Forward,
            probability: [100; MAX_STEPS],
            seed: 0,
            random: 0,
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
        self.probability.fill(100);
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
    pub(crate) fn set_probability(&mut self, step: usize, percent: u8) -> bool {
        if step >= self.length || percent > 100 {
            return false;
        }
        self.probability[step] = percent;
        true
    }
    pub(crate) fn set_order(&mut self, order: StepOrder, seed: u64) {
        self.order = order;
        self.seed = seed;
        self.restart();
    }
    fn restart(&mut self) {
        self.random = self.seed;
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
            self.current = match self.order {
                StepOrder::Forward => self.next,
                StepOrder::Random => bounded(&mut self.random, self.length),
            };
            self.next = (self.next + 1) % self.length;
            let probability = self.probability[self.current];
            let accepted = probability == 100
                || (probability != 0 && bounded(&mut self.random, 100) < usize::from(probability));
            self.remaining = if accepted && self.mask & (1u64 << self.current) != 0 {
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
    fn seeded_random_order_probability_endpoints_and_replay() {
        let mut s = Sequence::default();
        assert!(s.configure(8, 0xff, 0.000125));
        s.set_order(StepOrder::Random, 42);
        assert!(s.set_probability(0, 0));
        assert!(s.set_probability(1, 50));
        assert!(!s.set_probability(8, 50));
        assert!(!s.set_probability(1, 101));
        let mut twin = s.clone();
        let mut distinct = 0u32;
        let mut fired = 0;
        for _ in 0..512 {
            let v = s.sample(1.0, 0.0, 8000.0);
            assert_eq!(v, twin.sample(1.0, 0.0, 8000.0));
            let step = v[1] as usize;
            distinct |= 1 << step;
            if step == 0 {
                assert_eq!(v[0], 0.0);
            } else if step >= 2 {
                assert_eq!(v[0], 1.0);
            }
            fired += v[0] as usize;
            s.sample(0.0, 0.0, 8000.0);
            twin.sample(0.0, 0.0, 8000.0);
        }
        assert_eq!(distinct, 0xff);
        assert!((350..500).contains(&fired));
        s.restart();
        let first = s.sample(1.0, 0.0, 8000.0);
        s.sample(0.0, 0.0, 8000.0);
        s.restart();
        assert_eq!(first, s.sample(1.0, 0.0, 8000.0));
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

/// Evenly distribute a requested number of pulses around a cyclic step grid.
/// Rotation is modulo the number of steps. No preset patterns are embedded.
pub fn euclidean_mask(steps: usize, pulses: usize, rotation: usize) -> Option<u64> {
    if !(1..=MAX_STEPS).contains(&steps) || pulses > steps {
        return None;
    }
    let mut mask = 0;
    let rotation = rotation % steps;
    for i in 0..steps {
        if (i * pulses) % steps < pulses {
            mask |= 1u64 << ((i + rotation) % steps);
        }
    }
    Some(mask)
}
#[cfg(test)]
mod euclidean_tests {
    use super::*;
    #[test]
    fn every_valid_pair_distributes_exact_count_and_even_cyclic_spacing() {
        for steps in 1..=64 {
            for pulses in 0..=steps {
                let mask = euclidean_mask(steps, pulses, 0).unwrap();
                assert_eq!(mask.count_ones() as usize, pulses);
                let positions = (0..steps)
                    .filter(|&i| mask & (1 << i) != 0)
                    .collect::<Vec<_>>();
                if pulses > 0 {
                    let gaps = (0..pulses)
                        .map(|i| {
                            if i + 1 < pulses {
                                positions[i + 1] - positions[i]
                            } else {
                                steps + positions[0] - positions[i]
                            }
                        })
                        .collect::<Vec<_>>();
                    assert!(gaps.iter().max().unwrap() - gaps.iter().min().unwrap() <= 1);
                }
                let rotated = euclidean_mask(steps, pulses, 1).unwrap();
                assert_eq!(rotated.count_ones(), mask.count_ones());
                for i in 0..steps {
                    assert_eq!((mask >> i) & 1, (rotated >> ((i + 1) % steps)) & 1);
                }
            }
        }
        assert_eq!(euclidean_mask(0, 0, 0), None);
        assert_eq!(euclidean_mask(64, 65, 0), None);
    }
}
