//! Bounded in-memory PCM WAV import and deterministic one-shot playback.
//! File selection and reads belong to the caller, never the render callback.
use std::sync::Arc;

pub const MAX_WAV_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SAMPLE_FRAMES: usize = 262_144;

#[derive(Debug, Clone)]
pub struct SampleBuffer {
    rate: u32,
    frames: Arc<[[f32; 2]]>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveError {
    Size,
    Format,
    Rate,
    Empty,
}
fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
impl SampleBuffer {
    pub fn from_wav(data: &[u8]) -> Result<Self, WaveError> {
        if data.len() > MAX_WAV_BYTES || data.len() < 12 {
            return Err(WaveError::Size);
        }
        if &data[..4] != b"RIFF"
            || &data[8..12] != b"WAVE"
            || u32_at(data, 4)
                .and_then(|n| n.checked_add(8))
                .map(|n| n as usize)
                != Some(data.len())
        {
            return Err(WaveError::Format);
        }
        let mut pos = 12usize;
        let mut format = None;
        let mut samples = None;
        while pos < data.len() {
            let header = data
                .get(pos..pos.checked_add(8).ok_or(WaveError::Format)?)
                .ok_or(WaveError::Format)?;
            let size = u32_at(header, 4).ok_or(WaveError::Format)? as usize;
            let start = pos + 8;
            let end = start.checked_add(size).ok_or(WaveError::Format)?;
            let chunk = data.get(start..end).ok_or(WaveError::Format)?;
            if &header[..4] == b"fmt " {
                if format.is_some()
                    || chunk.len() != 16
                    || u16_at(chunk, 0) != Some(1)
                    || u16_at(chunk, 14) != Some(16)
                {
                    return Err(WaveError::Format);
                }
                let channels = u16_at(chunk, 2).ok_or(WaveError::Format)? as usize;
                let rate = u32_at(chunk, 4).ok_or(WaveError::Format)?;
                if !(8000..=192000).contains(&rate) {
                    return Err(WaveError::Rate);
                }
                if !(1..=2).contains(&channels)
                    || u16_at(chunk, 12) != Some((channels * 2) as u16)
                    || u32_at(chunk, 8) != Some(rate * (channels * 2) as u32)
                {
                    return Err(WaveError::Format);
                }
                format = Some((channels, rate));
            } else if &header[..4] == b"data" && samples.replace(chunk).is_some() {
                return Err(WaveError::Format);
            }
            pos = end.checked_add(size % 2).ok_or(WaveError::Format)?;
            if pos > data.len() {
                return Err(WaveError::Format);
            }
        }
        let (channels, rate) = format.ok_or(WaveError::Format)?;
        let samples = samples.ok_or(WaveError::Format)?;
        let stride = channels * 2;
        if !samples.len().is_multiple_of(stride) {
            return Err(WaveError::Format);
        }
        let frames = samples.len() / stride;
        if frames == 0 {
            return Err(WaveError::Empty);
        }
        if frames > MAX_SAMPLE_FRAMES {
            return Err(WaveError::Size);
        }
        let decoded: Vec<_> = samples
            .chunks_exact(stride)
            .map(|frame| {
                let left = f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32768.0;
                let right = if channels == 2 {
                    f32::from(i16::from_le_bytes([frame[2], frame[3]])) / 32768.0
                } else {
                    left
                };
                [left, right]
            })
            .collect();
        Ok(Self {
            rate,
            frames: decoded.into(),
        })
    }
    pub(crate) fn frame(&self, index: usize) -> Option<[f32; 2]> {
        self.frames.get(index).copied()
    }
    pub fn frames(&self) -> usize {
        self.frames.len()
    }
    pub fn rate(&self) -> u32 {
        self.rate
    }
}

/// Graph-only, explicitly armed in-memory capture. No device, file, or network
/// access; storage is allocated at compilation, not during a render.
#[derive(Debug, Clone)]
pub(crate) struct GraphRecorder {
    frames: Box<[[f32; 2]]>,
    count: usize,
    limit: usize,
    active: bool,
}
impl GraphRecorder {
    fn capacity(rate: u32) -> usize {
        (rate as usize * 5).min(MAX_SAMPLE_FRAMES)
    }
    pub(crate) fn storage_bytes(rate: u32) -> usize {
        Self::capacity(rate) * std::mem::size_of::<[f32; 2]>()
    }
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            frames: vec![[0.; 2]; Self::capacity(rate)].into_boxed_slice(),
            count: 0,
            limit: 0,
            active: false,
        }
    }
    pub(crate) fn arm(&mut self, frames: usize) -> bool {
        if self.active || !(1..=self.frames.len()).contains(&frames) {
            return false;
        }
        self.clear();
        self.limit = frames;
        self.active = true;
        true
    }
    pub(crate) fn stop(&mut self) -> bool {
        let active = self.active;
        self.active = false;
        active
    }
    pub(crate) fn clear(&mut self) {
        self.active = false;
        self.frames[..self.count].fill([0.; 2]);
        self.count = 0;
        self.limit = 0;
    }
    pub(crate) fn count(&self) -> usize {
        if self.active { 0 } else { self.count }
    }
    pub(crate) fn frame(&self, i: usize) -> Option<[f32; 2]> {
        (i < self.count()).then(|| self.frames[i])
    }
    pub(crate) fn sample(&mut self, x: [f64; 2]) -> [f64; 2] {
        if self.active {
            self.frames[self.count] = x.map(|v| v.clamp(-16., 16.) as f32);
            self.count += 1;
            if self.count == self.limit {
                self.active = false;
            }
        }
        x
    }
}
#[cfg(test)]
mod recorder_tests {
    use super::*;
    #[test]
    fn explicit_arm_cap_stop_clear_and_clone_without_allocation() {
        let mut r = GraphRecorder::new(8000);
        assert_eq!(r.frames.len(), 40000);
        assert_eq!(r.sample([0.5, -0.5]), [0.5, -0.5]);
        assert_eq!(r.count(), 0);
        assert!(!r.arm(40001));
        assert!(!r.arm(0));
        assert!(r.arm(3));
        assert!(!r.arm(2));
        assert_eq!(r.frame(0), None);
        let mut clone = r.clone();
        assert_eq!(clone.frames.len(), 40000);
        for i in 0..3 {
            let x = [f64::from(i) * 0.25, -0.5];
            assert_eq!(r.sample(x), clone.sample(x));
        }
        assert_eq!(r.count(), 3);
        assert_eq!(r.frame(1), Some([0.25, -0.5]));
        r.sample([1., 1.]);
        assert_eq!(r.frame(2), Some([0.5, -0.5]));
        assert_eq!(r.frame(3), None);
        assert!(!r.stop());
        assert!(r.arm(10));
        r.sample([0.125, 0.25]);
        assert!(r.stop());
        assert_eq!(r.count(), 1);
        r.clear();
        assert_eq!(r.frame(0), None);
        assert_eq!(r.frames[0], [0.; 2]);
        assert_eq!(GraphRecorder::new(384000).frames.len(), MAX_SAMPLE_FRAMES);
    }
}
#[derive(Debug, Clone, Default)]
pub(crate) struct Player {
    buffer: Option<SampleBuffer>,
    position: u64,
    active: bool,
    held: bool,
    started: bool,
}
impl Player {
    pub(crate) fn load(&mut self, buffer: SampleBuffer) {
        *self = Self {
            buffer: Some(buffer),
            ..Self::default()
        };
    }
    pub(crate) fn frames(&self) -> usize {
        self.buffer.as_ref().map_or(0, SampleBuffer::frames)
    }
    pub(crate) fn sample(&mut self, gate: f64, connected: bool, rate: u32) -> [f64; 2] {
        let Some(buffer) = self.buffer.as_ref() else {
            return [0.0; 2];
        };
        let high = gate.is_finite() && gate >= 0.5;
        if (connected && high && !self.held) || (!connected && !self.started) {
            self.active = true;
            self.position = 0;
            self.started = true;
        }
        self.held = high;
        if !self.active {
            return [0.0; 2];
        }
        let denominator = u64::from(rate);
        let index = (self.position / denominator) as usize;
        if index >= buffer.frames.len() {
            self.active = false;
            return [0.0; 2];
        }
        let fraction = (self.position % denominator) as f64 / f64::from(rate);
        let a = buffer.frames[index];
        let b = buffer.frames.get(index + 1).copied().unwrap_or([0.0; 2]);
        self.position += u64::from(buffer.rate);
        [0, 1].map(|c| f64::from(a[c]) + (f64::from(b[c]) - f64::from(a[c])) * fraction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut out = Vec::new();
        let data_size = (samples.len() * 2) as u32;
        out.extend(b"RIFF");
        out.extend((36 + data_size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(channels) * 2).to_le_bytes());
        out.extend((channels * 2).to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data_size.to_le_bytes());
        for v in samples {
            out.extend(v.to_le_bytes());
        }
        out
    }
    #[test]
    fn strict_pcm_decode_and_bounded_chunks() {
        let data = wave(2, 48000, &[16384, -16384, 0, 32767]);
        let sample = SampleBuffer::from_wav(&data).unwrap();
        assert_eq!(sample.frames(), 2);
        assert_eq!(sample.rate(), 48000);
        assert_eq!(sample.frames[0], [0.5, -0.5]);
        for n in 0..data.len() {
            assert!(SampleBuffer::from_wav(&data[..n]).is_err());
        }
        assert!(SampleBuffer::from_wav(&wave(0, 48000, &[])).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 7999, &[1])).is_err());
        assert!(SampleBuffer::from_wav(&wave(2, 48000, &[1])).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 48000, &[])).is_err());
        let mut corrupt = data.clone();
        corrupt[20] = 3;
        assert!(SampleBuffer::from_wav(&corrupt).is_err());
        assert!(SampleBuffer::from_wav(&wave(1, 48000, &vec![0; MAX_SAMPLE_FRAMES + 1])).is_err());
    }
    #[test]
    fn mono_interpolation_one_shot_and_edge_retrigger() {
        let buffer = SampleBuffer::from_wav(&wave(1, 24000, &[16384, 0, -16384])).unwrap();
        let mut p = Player::default();
        p.load(buffer.clone());
        let expected = [0.5, 0.25, 0.0, -0.25, -0.5, -0.25, 0.0, 0.0];
        for v in expected {
            assert_eq!(p.sample(0.0, false, 48000), [v; 2]);
        }
        p.load(buffer);
        assert_eq!(p.sample(0.0, true, 48000), [0.0; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.5; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.25; 2]);
        assert_eq!(p.sample(0.0, true, 48000), [0.0; 2]);
        assert_eq!(p.sample(1.0, true, 48000), [0.5; 2]);
    }
}
