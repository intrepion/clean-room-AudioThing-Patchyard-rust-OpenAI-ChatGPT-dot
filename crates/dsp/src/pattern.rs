//! Authored clock-driven pattern lanes. No built-in notes or rhythms.
use crate::{control::Edge, sequencer::bounded};
const STEPS: usize = 8;
#[derive(Debug, Clone, Copy)]
struct Step {
    pitch: f64,
    accent: f64,
    duration: f64,
    glide: f64,
    ratchets: u32,
    probability: u8,
    condition: u8,
    delay: f64,
}
impl Default for Step {
    fn default() -> Self {
        Self {
            pitch: 0.,
            accent: 0.,
            duration: 0.05,
            glide: 0.,
            ratchets: 1,
            probability: 100,
            condition: 0,
            delay: 0.,
        }
    }
}
#[derive(Debug, Clone)]
pub(crate) struct PatternSequencer {
    steps: [Step; STEPS],
    bank_b: [Step; STEPS],
    direction: [u8; 2],
    rest_mask: [u8; 2],
    length_b: usize,
    chain: u8,
    repeats: [u8; 2],
    bank: usize,
    cycles_left: u8,
    switch_pending: bool,
    length: usize,
    next: usize,
    clock: Edge,
    reset: Edge,
    pitch: f64,
    accent: f64,
    remaining: u32,
    gate_wait: u32,
    total: u32,
    ratchets: u32,
    pitch_target: f64,
    pitch_delta: f64,
    pitch_remaining: u32,
    pitched: bool,
    cycle: u64,
    seed: u64,
    random: u64,
    pitch_length: usize,
    pitch_next: usize,
    pitch_cycle: u64,
    pitch_div: u8,
    gate_div: u8,
    pitch_count: u8,
    gate_count: u8,
}
impl Default for PatternSequencer {
    fn default() -> Self {
        Self {
            steps: [Step::default(); STEPS],
            bank_b: [Step::default(); STEPS],
            direction: [0; 2],
            rest_mask: [0; 2],
            length_b: STEPS,
            chain: 0,
            repeats: [1, 1],
            bank: 0,
            cycles_left: 1,
            switch_pending: false,
            length: STEPS,
            next: 0,
            clock: Edge::default(),
            reset: Edge::default(),
            pitch: 0.,
            accent: 0.,
            remaining: 0,
            gate_wait: 0,
            total: 0,
            ratchets: 1,
            pitch_target: 0.,
            pitch_delta: 0.,
            pitch_remaining: 0,
            pitched: false,
            cycle: 0,
            seed: 0,
            random: 0,
            pitch_length: 0,
            pitch_next: 0,
            pitch_cycle: 0,
            pitch_div: 1,
            gate_div: 1,
            pitch_count: 0,
            gate_count: 0,
        }
    }
}
impl PatternSequencer {
    fn edit_step(steps: &mut [Step; STEPS], id: u32, value: f64) -> bool {
        match id {
            206..=213 if (-4.0..=4.0).contains(&value) => steps[(id - 206) as usize].pitch = value,
            214..=221 if (0.0..=1.0).contains(&value) => steps[(id - 214) as usize].accent = value,
            222..=229 if (0.001..=2.0).contains(&value) => {
                steps[(id - 222) as usize].duration = value
            }
            230..=237 if (0.0..=2.0).contains(&value) => steps[(id - 230) as usize].glide = value,
            238..=245 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                steps[(id - 238) as usize].ratchets = value as u32
            }
            246..=253 if (0.0..=100.0).contains(&value) && value.fract() == 0. => {
                steps[(id - 246) as usize].probability = value as u8
            }
            254..=261 if (0.0..=4.0).contains(&value) && value.fract() == 0. => {
                steps[(id - 254) as usize].condition = value as u8
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        if (206..=261).contains(&id) {
            return Self::edit_step(&mut self.steps, id, value);
        }
        if (704..=719).contains(&id) {
            if !(0.0..=0.5).contains(&value) {
                return false;
            }
            let steps = if id < 712 {
                &mut self.steps
            } else {
                &mut self.bank_b
            };
            steps[((id - 704) % 8) as usize].delay = value;
            return true;
        }
        if (270..=325).contains(&id) {
            return Self::edit_step(&mut self.bank_b, id - 64, value);
        }
        match id {
            700 | 701 if (0.0..=3.0).contains(&value) && value.fract() == 0. => {
                self.direction[(id - 700) as usize] = value as u8;
                self.restart();
            }
            702 | 703 if (0.0..=255.0).contains(&value) && value.fract() == 0. => {
                self.rest_mask[(id - 702) as usize] = value as u8
            }
            205 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.length = value as usize;
                self.restart();
            }
            262 if (0.0..=65535.0).contains(&value) && value.fract() == 0. => {
                self.seed = value as u64;
                self.restart();
            }
            263 if (0.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.pitch_length = value as usize;
                self.restart();
            }
            264 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.pitch_div = value as u8;
                self.restart();
            }
            265 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.gate_div = value as u8;
                self.restart();
            }
            266 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.length_b = value as usize;
                self.restart();
            }
            267 if (0.0..=3.0).contains(&value) && value.fract() == 0. => {
                self.chain = value as u8;
                self.restart();
            }
            268..=269 if (1.0..=8.0).contains(&value) && value.fract() == 0. => {
                self.repeats[(id - 268) as usize] = value as u8;
                self.restart();
            }
            _ => return false,
        }
        true
    }
    fn active_length(&self) -> usize {
        if self.bank == 0 {
            self.length
        } else {
            self.length_b
        }
    }
    fn traversal_length(&self, length: usize) -> usize {
        if self.direction[self.bank] == 2 && length > 1 {
            2 * (length - 1)
        } else {
            length
        }
    }
    fn traversal_index(&self, ordinal: usize, length: usize, cycle: u64) -> usize {
        match self.direction[self.bank] {
            1 => length - 1 - ordinal,
            2 if ordinal >= length => 2 * (length - 1) - ordinal,
            3 => {
                // Stateless per-cycle Fisher-Yates over at most eight steps.
                // It does not consume the probability lane's PRNG.
                let mut order = std::array::from_fn::<_, STEPS, _>(|i| i);
                let mut state = self.seed
                    ^ cycle.wrapping_mul(0x9e3779b97f4a7c15)
                    ^ (self.bank as u64).wrapping_mul(0xbf58476d1ce4e5b9);
                for i in (1..length).rev() {
                    let j = bounded(&mut state, i + 1);
                    order.swap(i, j);
                }
                order[ordinal]
            }
            _ => ordinal,
        }
    }
    fn active_step(&self, index: usize) -> Step {
        if self.bank == 0 {
            self.steps[index]
        } else {
            self.bank_b[index]
        }
    }
    fn restart(&mut self) {
        self.next = 0;
        self.bank = usize::from(self.chain == 1 || self.chain == 3);
        self.cycles_left = self.repeats[self.bank];
        self.switch_pending = false;
        self.pitch_next = 0;
        self.pitch_cycle = 0;
        self.pitch_count = 0;
        self.gate_count = 0;
        self.pitch = 0.;
        self.accent = 0.;
        self.remaining = 0;
        self.gate_wait = 0;
        self.total = 0;
        self.ratchets = 1;
        self.pitch_remaining = 0;
        self.pitched = false;
        self.cycle = 0;
        self.random = self.seed;
    }
    fn trigger_pitch(&mut self, step: Step, rate: f64) {
        self.pitch_target = step.pitch;
        self.pitch_remaining = if self.pitched {
            (step.glide * rate).round() as u32
        } else {
            0
        };
        if self.pitch_remaining == 0 {
            self.pitch = step.pitch;
        } else {
            self.pitch_delta = (step.pitch - self.pitch) / f64::from(self.pitch_remaining);
        }
        self.pitched = true;
    }
    fn trigger_gate(&mut self, step: Step, rate: f64, rest: bool) {
        let pass_condition = match step.condition {
            0 => true,
            1 => self.cycle.is_multiple_of(2),
            2 => !self.cycle.is_multiple_of(2),
            3 => self.cycle == 0,
            4 => self.cycle.is_multiple_of(4),
            _ => false,
        };
        let accepted = !rest
            && step.accent > 0.
            && pass_condition
            && (step.probability == 100
                || (step.probability != 0
                    && bounded(&mut self.random, 100) < usize::from(step.probability)));
        self.next = (self.next + 1) % self.traversal_length(self.active_length());
        if self.next == 0 {
            self.cycle = self.cycle.wrapping_add(1);
            if self.chain >= 2 {
                self.cycles_left -= 1;
                if self.cycles_left == 0 {
                    self.switch_pending = true;
                }
            }
        }
        self.accent = if accepted {
            0.6 + 0.4 * step.accent
        } else {
            0.
        };
        self.remaining = if accepted {
            (rate * step.duration).round().max(1.) as u32
        } else {
            0
        };
        self.gate_wait = if accepted {
            (step.delay * rate).round() as u32
        } else {
            0
        };
        self.total = self.remaining;
        self.ratchets = step.ratchets.min((self.total / 2).max(1));
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) {
            if self.gate_count == 0 && self.switch_pending {
                self.bank = 1 - self.bank;
                self.cycles_left = self.repeats[self.bank];
                self.switch_pending = false;
                self.pitch_next = 0;
                self.pitch_cycle = self.cycle;
            }
            if self.pitch_count == 0 {
                let length = if self.pitch_length == 0 {
                    self.active_length()
                } else {
                    self.pitch_length
                };
                let step = self.active_step(self.traversal_index(
                    self.pitch_next,
                    length,
                    self.pitch_cycle,
                ));
                self.pitch_next = (self.pitch_next + 1) % self.traversal_length(length);
                if self.pitch_next == 0 {
                    self.pitch_cycle = self.pitch_cycle.wrapping_add(1);
                }
                self.trigger_pitch(step, rate);
            }
            if self.gate_count == 0 {
                let index = self.traversal_index(self.next, self.active_length(), self.cycle);
                let step = self.active_step(index);
                self.trigger_gate(step, rate, self.rest_mask[self.bank] & (1 << index) != 0);
            }
            self.pitch_count = (self.pitch_count + 1) % self.pitch_div;
            self.gate_count = (self.gate_count + 1) % self.gate_div;
        }
        if self.pitch_remaining > 0 {
            self.pitch_remaining -= 1;
            if self.pitch_remaining == 0 {
                self.pitch = self.pitch_target;
            } else {
                self.pitch += self.pitch_delta;
            }
        }
        let gate = if self.gate_wait > 0 {
            self.gate_wait -= 1;
            0.
        } else if self.remaining > 0 {
            let elapsed = self.total - self.remaining;
            self.remaining -= 1;
            if self.ratchets == 1 {
                self.accent
            } else {
                let cell = elapsed * self.ratchets / self.total;
                let start = (cell * self.total).div_ceil(self.ratchets);
                let end = ((cell + 1) * self.total).div_ceil(self.ratchets);
                if elapsed - start < (end - start).div_ceil(2) {
                    self.accent
                } else {
                    0.
                }
            }
        } else {
            0.
        };
        [self.pitch, gate]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_banks_chain_with_repeats_and_reset_start_mode() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 2.),
            (206, 0.25),
            (207, 0.5),
            (214, 1.),
            (215, 0.5),
            (266, 1.),
            (270, -0.75),
            (278, 1.),
            (267, 2.),
            (268, 2.),
            (269, 1.),
        ] {
            assert!(p.control(id, v));
        }
        for expected in [
            [0.25, 1.],
            [0.5, 0.8],
            [0.25, 1.],
            [0.5, 0.8],
            [-0.75, 1.],
            [0.25, 1.],
        ] {
            assert_eq!(p.sample(1., 0., 8000.), expected);
            p.sample(0., 0., 8000.);
        }
        assert!(p.control(267, 3.));
        assert_eq!(p.sample(1., 1., 8000.), [-0.75, 1.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.), [0.25, 1.]);
        assert!(!p.control(266, 0.));
        assert!(!p.control(318, 5.));
        assert!(!p.control(302, 1.5));
    }
    #[test]
    fn polymetric_pitch_and_gate_lanes_have_independent_lengths_and_divisions() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, 0.),
            (207, 1.),
            (208, 2.),
            (214, 1.),
            (216, 0.5),
            (222, 0.001),
            (224, 0.001),
            (263, 2.),
            (264, 3.),
            (265, 2.),
        ] {
            assert!(p.control(id, v));
        }
        for expected in [
            [0., 1.],
            [0., 0.],
            [0., 0.],
            [1., 0.],
            [1., 0.8],
            [1., 0.],
            [0., 1.],
        ] {
            assert_eq!(p.sample(1., 0., 8000.), expected);
            for _ in 0..8 {
                p.sample(0., 0., 8000.);
            }
        }
        assert_eq!(p.sample(1., 1., 8000.), [0., 1.]);
        assert!(!p.control(263, 9.));
        assert!(!p.control(264, 0.));
        assert!(!p.control(265, 1.5));
    }
    #[test]
    fn conditional_cycles_and_seeded_probability_replay() {
        let mut p = PatternSequencer::default();
        for (id, v) in [(205, 1.), (214, 1.), (262, 42.)] {
            assert!(p.control(id, v));
        }
        for (mode, want) in [
            (0, [1., 1., 1., 1., 1.]),
            (1, [1., 0., 1., 0., 1.]),
            (2, [0., 1., 0., 1., 0.]),
            (3, [1., 0., 0., 0., 0.]),
            (4, [1., 0., 0., 0., 1.]),
        ] {
            assert!(p.control(254, f64::from(mode)));
            p.restart();
            for gate in want {
                assert_eq!(p.sample(1., 0., 8000.)[1], gate);
                p.sample(0., 0., 8000.);
            }
        }
        assert!(p.control(254, 0.));
        assert!(p.control(246, 0.));
        p.restart();
        assert_eq!(p.sample(1., 0., 8000.)[1], 0.);
        p.sample(0., 0., 8000.);
        assert!(p.control(246, 50.));
        p.restart();
        let mut twin = p.clone();
        let mut count = 0;
        let mut reference = 42;
        for _ in 0..1000 {
            let a = p.sample(1., 0., 8000.);
            assert_eq!(a, twin.sample(1., 0., 8000.));
            assert_eq!(a[1], f64::from(u8::from(bounded(&mut reference, 100) < 50)));
            count += usize::from(a[1] > 0.);
            p.sample(0., 0., 8000.);
            twin.sample(0., 0., 8000.);
        }
        assert!((400..600).contains(&count));
        assert!(!p.control(246, 101.));
        assert!(!p.control(254, 1.5));
        let mut fresh = PatternSequencer::default();
        for (id, v) in [(205, 1.), (214, 1.), (246, 50.), (262, 42.)] {
            assert!(fresh.control(id, v));
        }
        assert_eq!(p.sample(1., 1., 8000.), fresh.sample(1., 1., 8000.));
    }
    #[test]
    fn ratchets_partition_odd_sample_lengths_and_are_cancelled_by_new_edges() {
        let mut p = PatternSequencer::default();
        for (id, v) in [(205, 2.), (214, 1.), (222, 0.001375), (238, 3.)] {
            assert!(p.control(id, v));
        }
        let events: Vec<_> = (0..12)
            .map(|i| p.sample(if i == 0 { 1. } else { 0. }, 0., 8000.)[1])
            .collect();
        assert_eq!(events, [1., 1., 0., 0., 1., 1., 0., 0., 1., 1., 0., 0.]);
        // Rest interrupts the previous pulse train.
        p.sample(1., 0., 8000.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[1], 1.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[1], 0.);
        for _ in 0..16 {
            assert_eq!(p.sample(0., 0., 8000.)[1], 0.);
        }
        assert!(p.control(222, 0.001));
        assert!(p.control(238, 8.));
        let events: Vec<_> = (0..8)
            .map(|i| p.sample(if i == 0 { 1. } else { 0. }, 0., 8000.)[1])
            .collect();
        assert_eq!(events, [1., 0., 1., 0., 1., 0., 1., 0.]);
        assert!(!p.control(238, 2.5));
    }
    #[test]
    fn glide_starts_from_current_pitch_retargets_and_lands_exactly() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, 0.),
            (207, 1.),
            (208, -1.),
            (231, 0.001),
            (232, 0.001),
        ] {
            assert!(p.control(id, v));
        }
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.125);
        assert_eq!(p.sample(0., 0., 8000.)[0], 0.25);
        assert_eq!(p.sample(1., 0., 8000.)[0], 0.09375);
        for i in 2..=8 {
            assert_eq!(p.sample(0., 0., 8000.)[0], 0.25 - 1.25 * f64::from(i) / 8.);
        }
        assert_eq!(p.sample(1., 1., 8000.)[0], 0.);
        assert!(!p.control(230, 2.1));
    }
    #[test]
    fn variable_duration_accent_and_rest_are_sample_exact() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, -0.5),
            (207, 0.25),
            (208, 1.),
            (214, 0.5),
            (215, 1.),
            (222, 0.001),
            (223, 0.002),
        ] {
            assert!(p.control(id, v));
        }
        assert!(!p.control(205, 2.5));
        assert!(!p.control(214, -0.1));
        assert!(!p.control(222, 0.));
        assert_eq!(p.sample(1., 0., 8000.), [-0.5, 0.8]);
        for _ in 0..7 {
            assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.8]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [-0.5, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [0.25, 1.]);
        for _ in 0..15 {
            assert_eq!(p.sample(0., 0., 8000.), [0.25, 1.]);
        }
        assert_eq!(p.sample(0., 0., 8000.), [0.25, 0.]);
        assert_eq!(p.sample(1., 0., 8000.), [1., 0.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 1., 8000.), [-0.5, 0.8]);
    }
}

#[cfg(test)]
mod direction_tests {
    use super::*;
    #[test]
    fn direction_traverses_each_lane_without_duplicate_ping_pong_endpoints() {
        let mut p = PatternSequencer::default();
        for (id, value) in [
            (205, 3.),
            (206, 0.),
            (207, 0.25),
            (208, 0.5),
            (214, 1.),
            (215, 1.),
            (216, 1.),
        ] {
            assert!(p.control(id, value));
        }
        for (mode, expected) in [
            (0., vec![0., 0.25, 0.5, 0., 0.25, 0.5]),
            (1., vec![0.5, 0.25, 0., 0.5, 0.25, 0.]),
            (2., vec![0., 0.25, 0.5, 0.25, 0., 0.25]),
        ] {
            assert!(p.control(700, mode));
            for value in expected {
                assert_eq!(p.sample(1., 0., 8000.), [value, 1.]);
                p.sample(0., 0., 8000.);
            }
        }
        assert!(p.control(205, 1.));
        for _ in 0..3 {
            assert_eq!(p.sample(1., 0., 8000.), [0., 1.]);
            p.sample(0., 0., 8000.);
        }
        assert!(p.control(205, 2.));
        assert!(p.control(263, 3.));
        for value in [0., 0.25, 0.5, 0.25, 0.] {
            assert_eq!(p.sample(1., 0., 8000.), [value, 1.]);
            p.sample(0., 0., 8000.);
        }
        assert!(p.control(266, 2.));
        assert!(p.control(270, -0.5));
        assert!(p.control(271, -0.25));
        assert!(p.control(278, 1.));
        assert!(p.control(279, 1.));
        assert!(p.control(263, 0.));
        assert!(p.control(701, 1.));
        assert!(p.control(267, 1.));
        assert_eq!(p.sample(1., 0., 8000.), [-0.25, 1.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.), [-0.5, 1.]);
        assert!(!p.control(700, 4.));
        assert!(!p.control(701, 1.5));
    }
}

#[cfg(test)]
mod shuffle_tests {
    use super::*;
    #[test]
    fn shuffle_is_seeded_without_replacement_and_independent_of_probability() {
        let mut a = PatternSequencer::default();
        assert!(a.control(700, 3.));
        assert!(a.control(205, 8.));
        assert!(a.control(262, 777.));
        for i in 0..8 {
            assert!(a.control(206 + i, i as f64 / 8.));
            assert!(a.control(214 + i, 1.));
        }
        let mut b = a.clone();
        for i in 0..8 {
            assert!(b.control(246 + i, 40.));
        }
        let mut sequence = Vec::new();
        for _ in 0..4 {
            let start = sequence.len();
            for _ in 0..8 {
                let x = a.sample(1., 0., 8000.);
                let y = b.sample(1., 0., 8000.);
                assert_eq!(x[0], y[0]);
                sequence.push((x[0] * 8.) as usize);
                a.sample(0., 0., 8000.);
                b.sample(0., 0., 8000.);
            }
            let mut order = sequence[start..].to_vec();
            order.sort_unstable();
            assert_eq!(order, (0..8).collect::<Vec<_>>());
        }
        assert_ne!(&sequence[0..8], &sequence[8..16]);
        assert!(a.control(262, 777.));
        assert_eq!((a.sample(1., 0., 8000.)[0] * 8.) as usize, sequence[0]);
    }
}

#[cfg(test)]
mod rest_mask_tests {
    use super::*;
    #[test]
    fn authored_rest_follows_step_identity_under_reverse_and_preserves_pitch() {
        let mut p = PatternSequencer::default();
        for (id, v) in [
            (205, 3.),
            (206, 0.),
            (207, 0.25),
            (208, 0.5),
            (214, 1.),
            (215, 1.),
            (216, 1.),
            (700, 1.),
            (702, 2.),
        ] {
            assert!(p.control(id, v));
        }
        for expected in [[0.5, 1.], [0.25, 0.], [0., 1.]] {
            assert_eq!(p.sample(1., 0., 8000.), expected);
            p.sample(0., 0., 8000.);
        }
        assert_eq!(p.steps[1].accent, 1.);
        assert!(p.control(702, 0.));
        assert_eq!(p.sample(1., 0., 8000.), [0.5, 1.]);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.), [0.25, 1.]);
        assert!(!p.control(702, 256.));
        assert!(!p.control(703, 1.5));
    }
}

#[cfg(test)]
mod gate_delay_tests {
    use super::*;
    #[test]
    fn positive_step_gate_delay_is_exact_and_new_gate_clock_cancels_pending_onset() {
        let mut p = PatternSequencer::default();
        for (id, v) in [(205, 1.), (214, 1.), (222, 0.001), (704, 0.001)] {
            assert!(p.control(id, v));
        }
        for i in 0..20 {
            let gate = p.sample(if i == 0 { 1. } else { 0. }, 0., 8000.)[1];
            assert_eq!(gate, if (8..16).contains(&i) { 1. } else { 0. });
        }
        assert!(p.control(205, 2.));
        assert!(p.control(215, 1.));
        assert!(p.control(223, 0.001));
        assert!(p.control(705, 0.));
        assert_eq!(p.sample(1., 0., 8000.)[1], 0.);
        p.sample(0., 0., 8000.);
        assert_eq!(p.sample(1., 0., 8000.)[1], 1.); // the second gate cancels pending first
        for i in 0..24 {
            assert_eq!(p.sample(0., 0., 8000.)[1], if i < 7 { 1. } else { 0. });
        }
        assert!(p.control(205, 1.));
        assert_eq!(p.sample(1., 0., 8000.)[1], 0.);
        p.sample(0., 0., 8000.);
        for i in 0..20 {
            assert_eq!(p.sample(0., if i == 0 { 1. } else { 0. }, 8000.)[1], 0.);
        }
        assert!(!p.control(704, -0.1));
        assert!(!p.control(719, 0.501));
    }
}
