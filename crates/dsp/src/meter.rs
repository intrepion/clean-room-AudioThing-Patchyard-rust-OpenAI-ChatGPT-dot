//! Windowed per-channel statistics without retaining audio samples.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeterReading {
    pub frames: u64,
    pub peak: [f64; 2],
    pub rms: [f64; 2],
    /// Frames in which an individual channel exceeded the pre-monitor ceiling.
    pub clipped: [u64; 2],
}
#[derive(Debug, Clone, Default)]
pub(crate) struct Meter {
    frames: u64,
    peak: [f64; 2],
    energy: [f64; 2],
    clipped: [u64; 2],
}
impl Meter {
    pub(crate) fn observe(&mut self, frame: [f64; 2]) {
        if self.frames == u64::MAX {
            return;
        }
        self.frames += 1;
        for (i, x) in frame.into_iter().enumerate() {
            // Bounded measurement ceiling avoids energy overflow on huge pathological graphs.
            let magnitude = x.abs().min(1e6);
            self.peak[i] = self.peak[i].max(magnitude);
            self.energy[i] += magnitude * magnitude;
            if magnitude > 1.0 {
                self.clipped[i] = self.clipped[i].saturating_add(1);
            }
        }
    }
    pub(crate) fn take(&mut self) -> MeterReading {
        let previous = std::mem::take(self);
        let rms = if previous.frames == 0 {
            [0.0; 2]
        } else {
            previous.energy.map(|v| (v / previous.frames as f64).sqrt())
        };
        MeterReading {
            frames: previous.frames,
            peak: previous.peak,
            rms,
            clipped: previous.clipped,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_peaks_rms_and_clip_counts_reset() {
        let mut m = Meter::default();
        assert_eq!(m.take(), MeterReading::default());
        m.observe([0.5, -2.0]);
        m.observe([-1.0, 0.0]);
        let reading = m.take();
        assert_eq!(reading.frames, 2);
        assert_eq!(reading.peak, [1.0, 2.0]);
        assert_eq!(reading.clipped, [0, 1]);
        assert_eq!(reading.rms, [0.625_f64.sqrt(), 2.0_f64.sqrt()]);
        assert_eq!(m.take(), MeterReading::default());
    }
}
