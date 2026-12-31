//! Session-only stereo input bridge. One producer and consumer, bounded storage,
//! no recording, allocation, or locking in either device callback.
use cpal::{
    FromSample, Sample, SampleFormat, Stream, StreamConfig, SupportedStreamConfig,
    SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};

const CAPACITY: usize = 16384;
struct Queue {
    slots: Box<[AtomicU64]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    closed: AtomicBool,
    failed: AtomicBool,
}
struct Writer(Arc<Queue>);
pub struct Reader(Arc<Queue>);
fn queue() -> (Writer, Reader) {
    let shared = Arc::new(Queue {
        slots: (0..CAPACITY).map(|_| AtomicU64::new(0)).collect(),
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
        closed: AtomicBool::new(false),
        failed: AtomicBool::new(false),
    });
    (Writer(shared.clone()), Reader(shared))
}
impl Writer {
    fn push(&mut self, frame: [f32; 2]) -> bool {
        let q = &self.0;
        if q.failed.load(Ordering::Acquire) {
            return false;
        }
        let head = q.head.load(Ordering::Relaxed);
        if head.wrapping_sub(q.tail.load(Ordering::Acquire)) >= CAPACITY {
            q.failed.store(true, Ordering::Release);
            return false;
        }
        let [l, r] = frame.map(|v| if v.is_finite() { v.clamp(-1., 1.) } else { 0. });
        q.slots[head % CAPACITY].store(
            u64::from(l.to_bits()) | (u64::from(r.to_bits()) << 32),
            Ordering::Relaxed,
        );
        q.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.0.closed.store(true, Ordering::Release);
    }
}
impl Reader {
    pub fn healthy(&self) -> bool {
        !self.0.failed.load(Ordering::Acquire) && !self.0.closed.load(Ordering::Acquire)
    }
    pub fn next(&mut self) -> [f32; 2] {
        if !self.healthy() {
            return [0.; 2];
        }
        let q = &self.0;
        let tail = q.tail.load(Ordering::Relaxed);
        if tail == q.head.load(Ordering::Acquire) {
            return [0.; 2];
        }
        let bits = q.slots[tail % CAPACITY].load(Ordering::Relaxed);
        q.tail.store(tail.wrapping_add(1), Ordering::Release);
        [
            f32::from_bits(bits as u32),
            f32::from_bits((bits >> 32) as u32),
        ]
    }
}
fn accept_data<T: Sample>(writer: &mut Writer, data: &[T], channels: usize) -> bool
where
    f32: FromSample<T>,
{
    if channels == 0 {
        return false;
    }
    for frame in data.chunks_exact(channels) {
        let l = f32::from_sample(frame[0]);
        let r = if channels == 1 {
            l
        } else {
            f32::from_sample(frame[1])
        };
        if !writer.push([l, r]) {
            return false;
        }
    }
    true
}
fn negotiate(
    default: Option<SupportedStreamConfig>,
    ranges: impl Iterator<Item = SupportedStreamConfigRange>,
    rate: u32,
) -> Option<SupportedStreamConfig> {
    let valid = |c: &SupportedStreamConfig| c.sample_rate() == rate && crate::audio::valid(*c);
    if let Some(c) = default.filter(|c| valid(c) && c.channels() == 2) {
        return Some(c);
    }
    default
        .filter(valid)
        .into_iter()
        .chain(ranges.filter_map(|r| r.try_with_sample_rate(rate).filter(valid)))
        .min_by_key(|c| {
            (
                c.channels().abs_diff(2),
                crate::audio::format_rank(c.sample_format()).unwrap_or(u8::MAX),
            )
        })
}
pub struct InputLease {
    _stream: Stream,
    pub description: String,
}
impl InputLease {
    /// Only reachable from an explicit user input command. No automatic retries.
    pub fn prepare(
        rate: u32,
        buffer: Option<u32>,
        failed: Arc<AtomicBool>,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(Self, Reader), Box<dyn std::error::Error>> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("No default input device")?;
        let default = device.default_input_config().ok();
        let ranges = device
            .supported_input_configs()
            .map(|r| r.collect::<Vec<_>>())
            .unwrap_or_default();
        let supported = negotiate(default, ranges.into_iter(), rate)
            .ok_or("No input format matching output sample rate; no resampling")?;
        let (buffer_size, buffer_description) =
            crate::audio::negotiate_buffer(buffer, *supported.buffer_size())?;
        let mut config: StreamConfig = supported.into();
        config.buffer_size = buffer_size;
        let format = supported.sample_format();
        let description = format!(
            "{} ch input, {} Hz, {:?}, {buffer_description}",
            config.channels, config.sample_rate, format
        );
        let (writer, reader) = queue();
        let channels = config.channels as usize;
        let error_failed = failed.clone();
        let error_notify = notify.clone();
        macro_rules! stream {
            ($t:ty) => {{
                let mut writer = writer;
                device.build_input_stream(
                    config,
                    move |data: &[$t], _| {
                        if !failed.load(Ordering::Acquire)
                            && !accept_data(&mut writer, data, channels)
                            && !failed.swap(true, Ordering::AcqRel)
                        {
                            notify();
                        }
                    },
                    move |_| {
                        if !error_failed.swap(true, Ordering::AcqRel) {
                            error_notify();
                        }
                    },
                    None,
                )
            }};
        }
        let stream = match format {
            SampleFormat::F32 => stream!(f32),
            SampleFormat::F64 => stream!(f64),
            SampleFormat::I8 => stream!(i8),
            SampleFormat::I16 => stream!(i16),
            SampleFormat::I24 => stream!(cpal::I24),
            SampleFormat::I32 => stream!(i32),
            SampleFormat::I64 => stream!(i64),
            SampleFormat::U8 => stream!(u8),
            SampleFormat::U16 => stream!(u16),
            SampleFormat::U32 => stream!(u32),
            SampleFormat::U64 => stream!(u64),
            _ => return Err("Unsupported input sample format".into()),
        }?;
        Ok((
            Self {
                _stream: stream,
                description,
            },
            reader,
        ))
    }
    pub fn play(&self) -> Result<(), cpal::Error> {
        self._stream.play()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::SupportedBufferSize;
    #[test]
    fn synthetic_input_maps_channels_and_fails_closed_after_overflow_or_close() {
        let (mut w, mut r) = queue();
        assert_eq!(r.next(), [0., 0.]);
        assert!(accept_data(
            &mut w,
            &[0.25_f32, -0.5, 99., 1., 0.5, -0.25, 98.],
            3
        ));
        assert_eq!(r.next(), [0.25, -0.5]);
        assert_eq!(r.next(), [1., 0.5]);
        assert_eq!(r.next(), [0., 0.]);
        assert!(accept_data(&mut w, &[0.125_f32, f32::NAN], 1));
        assert_eq!(r.next(), [0.125; 2]);
        assert_eq!(r.next(), [0.; 2]);
        for _ in 0..CAPACITY {
            assert!(w.push([1., -1.]));
        }
        assert!(!w.push([0., 0.]));
        assert!(!r.healthy());
        assert_eq!(r.next(), [0.; 2]);
        let (mut w, mut r) = queue();
        assert!(w.push([1., 1.]));
        drop(w);
        assert!(!r.healthy());
        assert_eq!(r.next(), [0.; 2]);
    }
    #[test]
    fn matching_rate_required_and_stereo_preferred() {
        let mono =
            SupportedStreamConfig::new(1, 48000, SupportedBufferSize::Unknown, SampleFormat::F32);
        let default =
            SupportedStreamConfig::new(2, 44100, SupportedBufferSize::Unknown, SampleFormat::F32);
        let stereo = SupportedStreamConfigRange::new(
            2,
            44100,
            96000,
            SupportedBufferSize::Unknown,
            SampleFormat::I16,
        );
        let bad = SupportedStreamConfigRange::new(
            2,
            22050,
            32000,
            SupportedBufferSize::Unknown,
            SampleFormat::F32,
        );
        let picked = negotiate(Some(mono), [bad, stereo].into_iter(), 48000).unwrap();
        assert_eq!(picked.channels(), 2);
        assert_eq!(picked.sample_rate(), 48000);
        assert_eq!(negotiate(Some(default), [bad].into_iter(), 48000), None);
        assert_eq!(
            negotiate(Some(default), [stereo].into_iter(), 44100),
            Some(default)
        );
    }
}
