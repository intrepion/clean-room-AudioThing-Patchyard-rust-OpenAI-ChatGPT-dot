//! Aggregate processor telemetry. No sample values, clocks, allocations, or I/O.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProcessorReading {
    pub frames: u64,
    pub blocks: u64,
    pub min_block_frames: u64,
    pub max_block_frames: u64,
    pub timed_blocks: u64,
    pub elapsed_ns: u64,
    pub max_elapsed_ns: u64,
    pub timed_budget_ns: u64,
    pub over_budget_blocks: u64,
}
impl ProcessorReading {
    pub const FIELD_COUNT: usize = 9;
    pub fn fields(self) -> [u64; Self::FIELD_COUNT] {
        [
            self.frames,
            self.blocks,
            self.min_block_frames,
            self.max_block_frames,
            self.timed_blocks,
            self.elapsed_ns,
            self.max_elapsed_ns,
            self.timed_budget_ns,
            self.over_budget_blocks,
        ]
    }
    pub fn from_fields(v: [u64; Self::FIELD_COUNT]) -> Self {
        Self {
            frames: v[0],
            blocks: v[1],
            min_block_frames: v[2],
            max_block_frames: v[3],
            timed_blocks: v[4],
            elapsed_ns: v[5],
            max_elapsed_ns: v[6],
            timed_budget_ns: v[7],
            over_budget_blocks: v[8],
        }
    }
    /// A caller reports a completed block, and optionally a measured duration.
    /// An over-budget block is not necessarily a hardware underrun.
    pub fn record(&mut self, frames: u32, rate: u32, elapsed_ns: Option<u64>) -> bool {
        if frames == 0 || !(8000..=384000).contains(&rate) {
            return false;
        }
        let frames = u64::from(frames);
        self.min_block_frames = if self.blocks == 0 {
            frames
        } else {
            self.min_block_frames.min(frames)
        };
        self.max_block_frames = self.max_block_frames.max(frames);
        self.blocks = self.blocks.saturating_add(1);
        self.frames = self.frames.saturating_add(frames);
        if let Some(ns) = elapsed_ns {
            let budget = frames * 1_000_000_000 / u64::from(rate);
            self.timed_blocks = self.timed_blocks.saturating_add(1);
            self.elapsed_ns = self.elapsed_ns.saturating_add(ns);
            self.max_elapsed_ns = self.max_elapsed_ns.max(ns);
            self.timed_budget_ns = self.timed_budget_ns.saturating_add(budget);
            self.over_budget_blocks = self
                .over_budget_blocks
                .saturating_add(u64::from(ns > budget));
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measured_and_untimed_blocks_are_independent_and_saturating() {
        let mut r = ProcessorReading::default();
        assert!(!r.record(0, 48000, None));
        assert!(!r.record(24, 7999, Some(1)));
        assert!(r.record(128, 48000, None));
        assert!(r.record(64, 48000, Some(1_000_000)));
        assert!(r.record(256, 48000, Some(6_000_000)));
        assert_eq!(
            r.fields(),
            [448, 3, 64, 256, 2, 7_000_000, 6_000_000, 6_666_666, 1]
        );
        assert_eq!(ProcessorReading::from_fields(r.fields()), r);
        r.elapsed_ns = u64::MAX;
        r.record(128, 48000, Some(1));
        assert_eq!(r.elapsed_ns, u64::MAX);
    }
}
