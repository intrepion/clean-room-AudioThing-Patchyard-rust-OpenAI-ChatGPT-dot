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
pub(crate) fn bounded(state: &mut u64, bound: usize) -> usize {
    ((u128::from(draw(state)) * bound as u128) >> 64) as usize
}

pub const PATTERN_SLOTS: usize = 8;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pattern {
    length: usize,
    mask: u64,
    width: f64,
    pitches: [f64; MAX_STEPS],
    probability: [u8; MAX_STEPS],
    order: StepOrder,
    seed: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Sequence {
    bank: [Option<Pattern>; PATTERN_SLOTS],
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
            bank: [None; PATTERN_SLOTS],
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
    pub(crate) fn save(&mut self, slot: usize) -> bool {
        let Some(target) = self.bank.get_mut(slot) else {
            return false;
        };
        *target = Some(Pattern {
            length: self.length,
            mask: self.mask,
            width: self.width,
            pitches: self.pitches,
            probability: self.probability,
            order: self.order,
            seed: self.seed,
        });
        true
    }
    pub(crate) fn recall(&mut self, slot: usize) -> bool {
        let Some(Some(pattern)) = self.bank.get(slot).copied() else {
            return false;
        };
        self.length = pattern.length;
        self.mask = pattern.mask;
        self.width = pattern.width;
        self.pitches = pattern.pitches;
        self.probability = pattern.probability;
        self.order = pattern.order;
        self.seed = pattern.seed;
        self.restart();
        true
    }
    pub(crate) fn clear(&mut self, slot: usize) -> bool {
        self.bank
            .get_mut(slot)
            .is_some_and(|value| value.take().is_some())
    }
    pub(crate) fn occupied(&self, slot: usize) -> bool {
        self.bank.get(slot).is_some_and(Option::is_some)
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
    fn pattern_slots_capture_complete_independent_state_and_reset_on_recall() {
        let mut s = Sequence::default();
        assert!(!s.recall(0));
        assert!(!s.save(8));
        s.configure_pitch(&[-0.2, 0.0, 0.5], 0b101, 0.00025);
        s.set_order(StepOrder::Random, 27);
        s.set_probability(2, 40);
        assert!(s.save(0));
        assert!(s.occupied(0));
        let mut reference = s.clone();
        s.configure_pitch(&[1.0], 1, 0.001);
        s.set_order(StepOrder::Forward, 0);
        assert!(s.save(1));
        assert!(s.recall(0));
        assert_eq!(s.pitches, reference.pitches);
        assert_eq!(s.probability, reference.probability);
        for _ in 0..64 {
            assert_eq!(
                s.sample_pitch(1.0, 0.0, 8000.0),
                reference.sample_pitch(1.0, 0.0, 8000.0)
            );
            s.sample_pitch(0.0, 0.0, 8000.0);
            reference.sample_pitch(0.0, 0.0, 8000.0);
        }
        assert!(s.recall(1));
        assert_eq!(s.sample_pitch(1.0, 0.0, 8000.0), [1.0, 1.0]);
        assert!(s.clear(0));
        assert!(!s.occupied(0));
        assert!(!s.recall(0));
        assert!(!s.clear(0));
        assert!(s.occupied(1));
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ArpMode {
    #[default]
    Up,
    Down,
    Pendulum,
}
#[derive(Debug, Clone)]
pub(crate) struct Arpeggiator {
    notes: [f64; 16],
    count: usize,
    octaves: usize,
    mode: ArpMode,
    width: f64,
    next: usize,
    pitch: f64,
    remaining: u32,
    clock: Edge,
    reset: Edge,
}
impl Default for Arpeggiator {
    fn default() -> Self {
        Self {
            notes: [0.0; 16],
            count: 0,
            octaves: 1,
            mode: ArpMode::Up,
            width: 0.05,
            next: 0,
            pitch: 0.0,
            remaining: 0,
            clock: Edge::default(),
            reset: Edge::default(),
        }
    }
}
impl Arpeggiator {
    pub(crate) fn configure(
        &mut self,
        notes: &[f64],
        octaves: usize,
        mode: ArpMode,
        width: f64,
    ) -> bool {
        if notes.len() > 16
            || !(1..=4).contains(&octaves)
            || !width.is_finite()
            || !(0.00001..=1.0).contains(&width)
            || !notes
                .iter()
                .all(|&n| n.is_finite() && (-10.0..=10.0 - (octaves - 1) as f64).contains(&n))
        {
            return false;
        }
        let mut sorted = [0.0; 16];
        sorted[..notes.len()].copy_from_slice(notes);
        sorted[..notes.len()].sort_unstable_by(f64::total_cmp);
        let mut count = 0;
        for &note in &sorted[..notes.len()] {
            if count == 0 || self.notes[count - 1] != note {
                self.notes[count] = note;
                count += 1;
            }
        }
        self.count = count;
        self.octaves = octaves;
        self.mode = mode;
        self.width = width;
        self.restart();
        true
    }
    fn restart(&mut self) {
        self.next = 0;
        self.pitch = 0.0;
        self.remaining = 0;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) && self.count > 0 {
            let total = self.count * self.octaves;
            let cycle = if self.mode == ArpMode::Pendulum && total > 1 {
                2 * total - 2
            } else {
                total
            };
            let index = match self.mode {
                ArpMode::Up => self.next,
                ArpMode::Down => total - 1 - self.next,
                ArpMode::Pendulum => {
                    if self.next < total {
                        self.next
                    } else {
                        cycle - self.next
                    }
                }
            };
            self.next = (self.next + 1) % cycle;
            self.pitch = self.notes[index % self.count] + (index / self.count) as f64;
            self.remaining = (self.width * rate).round().max(1.0) as u32;
        }
        let gate = if self.remaining > 0 {
            self.remaining -= 1;
            1.0
        } else {
            0.0
        };
        [self.pitch, gate]
    }
}
#[cfg(test)]
mod arp_tests {
    use super::*;
    #[test]
    fn sorted_deduplicated_notes_and_pendulum_direction() {
        let mut a = Arpeggiator::default();
        assert_eq!(a.sample(1.0, 0.0, 8000.0), [0.0, 0.0]);
        a.sample(0.0, 0.0, 8000.0);
        assert!(a.configure(&[0.7, -0.2, 0.7], 2, ArpMode::Pendulum, 0.000125));
        assert!(!a.configure(&[f64::NAN], 1, ArpMode::Up, 0.01));
        for want in [-0.2, 0.7, 0.8, 1.7, 0.8, 0.7, -0.2] {
            assert_eq!(a.sample(1.0, 0.0, 8000.0), [want, 1.0]);
            assert_eq!(a.sample(0.0, 0.0, 8000.0), [want, 0.0]);
        }
        assert!(a.configure(&[0.2, 0.8], 1, ArpMode::Down, 0.01));
        assert_eq!(a.sample(1.0, 0.0, 8000.0), [0.8, 1.0]);
        a.sample(0.0, 0.0, 8000.0);
        assert_eq!(a.sample(1.0, 0.0, 8000.0), [0.2, 1.0]);
    }
}

/// Procedural pulses over a bounded grid, not an embedded rhythm.
#[derive(Debug, Clone)]
pub(crate) struct EuclideanGate {
    steps: usize,
    pulses: usize,
    rotation: usize,
    width: f64,
    mask: u64,
    accents: usize,
    accent_rotation: usize,
    accent_mask: u64,
    accent_active: bool,
    next: usize,
    remaining: u32,
    clock: Edge,
    reset: Edge,
}
impl Default for EuclideanGate {
    fn default() -> Self {
        let mut s = Self {
            steps: 16,
            pulses: 0,
            rotation: 0,
            width: 0.05,
            mask: 0,
            accents: 0,
            accent_rotation: 0,
            accent_mask: 0,
            accent_active: false,
            next: 0,
            remaining: 0,
            clock: Edge::default(),
            reset: Edge::default(),
        };
        s.configure();
        s
    }
}
impl EuclideanGate {
    fn configure(&mut self) {
        self.mask = euclidean_mask(self.steps, self.pulses.min(self.steps), self.rotation).unwrap();
        let active = self.mask.count_ones() as usize;
        self.accent_mask = 0;
        self.accent_active = false;
        if active > 0 {
            let accents =
                euclidean_mask(active, self.accents.min(active), self.accent_rotation).unwrap();
            let mut ordinal = 0;
            for i in 0..self.steps {
                if self.mask & (1u64 << i) != 0 {
                    if accents & (1u64 << ordinal) != 0 {
                        self.accent_mask |= 1u64 << i;
                    }
                    ordinal += 1;
                }
            }
        }
        self.next = 0;
        self.remaining = 0;
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            725 if (1.0..=64.).contains(&value) && value.fract() == 0. => {
                self.steps = value as usize
            }
            726 if (0.0..=64.).contains(&value) && value.fract() == 0. => {
                self.pulses = value as usize
            }
            727 if (0.0..=63.).contains(&value) && value.fract() == 0. => {
                self.rotation = value as usize
            }
            728 if (0.00001..=1.).contains(&value) => self.width = value,
            729 if (0.0..=64.).contains(&value) && value.fract() == 0. => {
                self.accents = value as usize
            }
            730 if (0.0..=63.).contains(&value) && value.fract() == 0. => {
                self.accent_rotation = value as usize
            }
            _ => return false,
        }
        self.configure();
        true
    }
    #[cfg(test)]
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> f64 {
        self.sample_accent(clock, reset, rate)[0]
    }
    pub(crate) fn sample_accent(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.next = 0;
            self.remaining = 0;
            self.accent_active = false;
        }
        if self.clock.update(clock) {
            self.accent_active = self.accent_mask & (1u64 << self.next) != 0;
            self.remaining = if self.mask & (1u64 << self.next) != 0 {
                (rate * self.width).round().max(1.) as u32
            } else {
                0
            };
            self.next = (self.next + 1) % self.steps;
        }
        if self.remaining > 0 {
            self.remaining -= 1;
            [1., f64::from(self.accent_active)]
        } else {
            [0.; 2]
        }
    }
}
#[cfg(test)]
mod euclidean_gate_tests {
    use super::*;
    #[test]
    fn authored_euclidean_gate_has_exact_rotated_count_width_and_reset() {
        let mut e = EuclideanGate::default();
        assert_eq!(e.sample(1., 0., 8000.), 0.);
        e.sample(0., 0., 8000.);
        for (id, v) in [(725, 8.), (726, 3.), (727, 2.), (728, 0.000125)] {
            assert!(e.control(id, v));
        }
        let mask = euclidean_mask(8, 3, 2).unwrap();
        for i in 0..16 {
            assert_eq!(
                e.sample(1., 0., 8000.),
                f64::from(mask & (1 << (i % 8)) != 0)
            );
            assert_eq!(e.sample(0., 0., 8000.), 0.);
        }
        assert_eq!(e.sample(1., 1., 8000.), f64::from(mask & 1 != 0));
        assert!(e.control(725, 1.));
        assert_eq!(e.mask, 1);
        assert!(!e.control(725, 0.));
        assert!(!e.control(726, 65.));
        assert!(!e.control(727, 1.5));
    }
}

#[cfg(test)]
mod euclidean_accent_tests {
    use super::*;
    #[test]
    fn accents_are_exact_subset_of_active_gates_and_do_not_change_main_mask() {
        let mut a = EuclideanGate::default();
        for (id, v) in [(725, 13.), (726, 5.), (727, 2.), (728, 0.000125)] {
            assert!(a.control(id, v));
        }
        let mut b = a.clone();
        assert!(b.control(729, 2.));
        assert!(b.control(730, 1.));
        assert_eq!(a.mask, b.mask);
        assert_eq!(b.accent_mask.count_ones(), 2);
        assert_eq!(b.accent_mask & !b.mask, 0);
        let mut accents = 0;
        for _ in 0..13 {
            let [g, ac] = b.sample_accent(1., 0., 8000.);
            assert_eq!(g, a.sample(1., 0., 8000.));
            assert!(ac <= g);
            accents += ac as usize;
            b.sample_accent(0., 0., 8000.);
            a.sample(0., 0., 8000.);
        }
        assert_eq!(accents, 2);
        assert!(b.control(729, 64.));
        assert_eq!(b.accent_mask, b.mask);
        assert!(b.control(726, 0.));
        assert_eq!(b.accent_mask, 0);
        assert!(!b.control(730, 64.));
    }
}
