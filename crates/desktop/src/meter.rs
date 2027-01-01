//! Coherent bounded audio-to-UI measurement mailbox. No audio samples, locks,
//! or allocation are passed between threads.
use signalweft_dsp::{meter::MeterReading, processor::ProcessorReading};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
#[derive(Default)]
pub struct MeterMailbox {
    epoch: AtomicU64,
    frames: AtomicU64,
    peak: [AtomicU64; 2],
    rms: [AtomicU64; 2],
    clipped: [AtomicU64; 2],
    processor: [AtomicU64; ProcessorReading::FIELD_COUNT],
}
impl MeterMailbox {
    pub fn publish(&self, m: MeterReading, processor: ProcessorReading) {
        self.epoch.fetch_add(1, SeqCst);
        self.frames.store(m.frames, SeqCst);
        for i in 0..2 {
            self.peak[i].store(m.peak[i].to_bits(), SeqCst);
            self.rms[i].store(m.rms[i].to_bits(), SeqCst);
            self.clipped[i].store(m.clipped[i], SeqCst);
        }
        for (target, value) in self.processor.iter().zip(processor.fields()) {
            target.store(value, SeqCst);
        }
        self.epoch.fetch_add(1, SeqCst);
    }
    pub fn read_processor(&self) -> Option<ProcessorReading> {
        for _ in 0..3 {
            let before = self.epoch.load(SeqCst);
            if !before.is_multiple_of(2) {
                continue;
            }
            let reading = ProcessorReading::from_fields(std::array::from_fn(|i| {
                self.processor[i].load(SeqCst)
            }));
            if before == self.epoch.load(SeqCst) {
                return Some(reading);
            }
        }
        None
    }
    pub fn read(&self) -> Option<MeterReading> {
        for _ in 0..3 {
            let before = self.epoch.load(SeqCst);
            if !before.is_multiple_of(2) {
                continue;
            }
            let reading = MeterReading {
                frames: self.frames.load(SeqCst),
                peak: std::array::from_fn(|i| f64::from_bits(self.peak[i].load(SeqCst))),
                rms: std::array::from_fn(|i| f64::from_bits(self.rms[i].load(SeqCst))),
                clipped: std::array::from_fn(|i| self.clipped[i].load(SeqCst)),
            };
            if before == self.epoch.load(SeqCst) {
                return Some(reading);
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meter_snapshot_is_coherent_and_replaces_previous_window() {
        let meter = MeterMailbox::default();
        assert_eq!(meter.read(), Some(MeterReading::default()));
        let reading = MeterReading {
            frames: 2048,
            peak: [1.2, 0.3],
            rms: [0.7, 0.2],
            clipped: [4, 0],
        };
        let mut processor = ProcessorReading::default();
        processor.record(128, 48000, Some(1000));
        meter.publish(reading, processor);
        assert_eq!(meter.read_processor(), Some(processor));
        assert_eq!(meter.read(), Some(reading));
        meter.publish(MeterReading::default(), ProcessorReading::default());
        assert_eq!(meter.read_processor(), Some(ProcessorReading::default()));
        assert_eq!(meter.read(), Some(MeterReading::default()));
    }
}
