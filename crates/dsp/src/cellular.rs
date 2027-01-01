//! Original eight-by-eight cellular clock sequencer with an authored seed.
use crate::control::Edge;
const SIDE: i32 = 8;
fn cell(board: u64, x: i32, y: i32, wrap: bool) -> bool {
    let (x, y) = if wrap {
        (x.rem_euclid(SIDE), y.rem_euclid(SIDE))
    } else if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
        return false;
    } else {
        (x, y)
    };
    board & (1u64 << (y * SIDE + x)) != 0
}
fn evolve(board: u64, wrap: bool) -> u64 {
    let mut next = 0;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let mut neighbors = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx != 0 || dy != 0) && cell(board, x + dx, y + dy, wrap) {
                        neighbors += 1;
                    }
                }
            }
            if neighbors == 3 || (neighbors == 2 && cell(board, x, y, wrap)) {
                next |= 1u64 << (y * SIDE + x);
            }
        }
    }
    next
}
#[derive(Debug, Clone)]
pub(crate) struct Cellular {
    seed: u64,
    board: u64,
    row: u8,
    col: u8,
    wrap: bool,
    width: f64,
    remaining: u32,
    pending: bool,
    clock: Edge,
    reset: Edge,
    density: f64,
}
impl Default for Cellular {
    fn default() -> Self {
        Self {
            seed: 0,
            board: 0,
            row: 0,
            col: 0,
            wrap: false,
            width: 0.05,
            remaining: 0,
            pending: false,
            clock: Edge::default(),
            reset: Edge::default(),
            density: 0.,
        }
    }
}
impl Cellular {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            326..=333 if (0.0..=255.0).contains(&value) && value.fract() == 0. => {
                let shift = (id - 326) * 8;
                self.seed = (self.seed & !(0xffu64 << shift)) | ((value as u64) << shift);
                self.restart();
            }
            334 if (0.0..=7.0).contains(&value) && value.fract() == 0. => {
                self.row = value as u8;
                self.restart();
            }
            335 if (0.001..=2.0).contains(&value) => self.width = value,
            336 if value == 0. || value == 1. => {
                self.wrap = value == 1.;
                self.restart();
            }
            _ => return false,
        }
        true
    }
    fn restart(&mut self) {
        self.board = self.seed;
        self.col = 0;
        self.remaining = 0;
        self.pending = false;
        self.density = f64::from(self.board.count_ones()) / 64.;
    }
    pub(crate) fn sample(&mut self, clock: f64, reset: f64, rate: f64) -> [f64; 2] {
        if self.reset.update(reset) {
            self.restart();
        }
        if self.clock.update(clock) {
            if self.pending {
                self.board = evolve(self.board, self.wrap);
                self.density = f64::from(self.board.count_ones()) / 64.;
                self.pending = false;
            }
            self.remaining = if cell(self.board, i32::from(self.col), i32::from(self.row), false) {
                (self.width * rate).round().max(1.) as u32
            } else {
                0
            };
            self.col = (self.col + 1) % 8;
            self.pending = self.col == 0;
        }
        let gate = if self.remaining > 0 {
            self.remaining -= 1;
            1.
        } else {
            0.
        };
        [gate, self.density]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blinker_generation_boundary_scan_and_reset_are_exact() {
        let mut p = Cellular::default();
        for (id, v) in [(328, 8.), (329, 8.), (330, 8.), (334, 3.), (335, 0.001)] {
            assert!(p.control(id, v));
        }
        for expected in [
            [0., 0., 0., 1., 0., 0., 0., 0.],
            [0., 0., 1., 1., 1., 0., 0., 0.],
            [0., 0., 0., 1., 0., 0., 0., 0.],
        ] {
            for gate in expected {
                assert_eq!(p.sample(1., 0., 8000.), [gate, 3. / 64.]);
                for _ in 0..8 {
                    p.sample(0., 0., 8000.);
                }
            }
        }
        assert_eq!(p.sample(1., 1., 8000.), [0., 3. / 64.]);
        assert!(!p.control(326, 256.));
        assert!(!p.control(334, 7.5));
        assert!(!p.control(336, 0.5));
    }
    #[test]
    fn wrapping_and_finite_boundaries_are_distinct() {
        let seed = (0b10000011u64) << (3 * 8);
        assert_eq!(evolve(seed, false), 0);
        assert_eq!(
            evolve(seed, true),
            (1u64 << 16) | (1u64 << 24) | (1u64 << 32)
        );
        assert_eq!(evolve(0, true), 0);
        let mut p = Cellular::default();
        assert!(p.control(329, 131.));
        assert!(p.control(336, 1.));
        assert_eq!(p.density, 3. / 64.);
        for _ in 0..8 {
            p.sample(1., 0., 8000.);
            p.sample(0., 0., 8000.);
        }
        p.sample(1., 0., 8000.);
        assert_eq!(p.board, evolve(seed, true));
    }
}
