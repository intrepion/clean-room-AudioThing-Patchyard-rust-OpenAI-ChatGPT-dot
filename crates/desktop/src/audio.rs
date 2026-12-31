//! Output-only device adapter. Never opens a device until explicitly requested.
use crate::{meter::MeterMailbox, midi::MidiReader};
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
    SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{NodeId, Rack},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct AudioOutput {
    _stream: Stream,
    failed: Arc<AtomicBool>,
    pub description: String,
    meter: Arc<MeterMailbox>,
}
impl AudioOutput {
    pub fn start(rack: &Rack, notify: impl Fn() + Send + Sync + 'static) -> Result<Self> {
        Self::start_routed(rack, None, notify)
    }
    pub fn start_routed(
        rack: &Rack,
        midi: Option<(MidiReader, NodeId)>,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No default audio output")?;
        let default = device.default_output_config().ok();
        let ranges = if default.is_some_and(|c| valid(c) && c.channels() == 2) {
            Vec::new()
        } else {
            device
                .supported_output_configs()
                .map(|r| r.collect())
                .unwrap_or_default()
        };
        let supported = choose_output(default, ranges.into_iter())
            .ok_or("No supported output format or sample rate")?;
        let description = format!(
            "{} Hz, {} ch, {:?}",
            supported.sample_rate(),
            supported.channels(),
            supported.sample_format()
        );
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        if config.channels == 0 {
            return Err("Invalid output channel count".into());
        }
        let mut plan = RenderPlan::compile(rack, config.sample_rate)
            .map_err(|e| format!("Audio graph: {e:?}"))?;
        let budget = plan.graph_budget();
        let description = format!(
            "{description} • {} nodes, {} cables, {:.2} MiB capped DSP storage",
            budget.nodes,
            budget.cables,
            budget.bounded_state_bytes as f64 / 1048576.0
        );
        plan.set_monitor(0.05);
        let failed = Arc::new(AtomicBool::new(false));
        let meter = Arc::new(MeterMailbox::default());
        let stream = match format {
            SampleFormat::F32 => build::<f32>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::F64 => build::<f64>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::I8 => build::<i8>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::I16 => build::<i16>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::I24 => build::<cpal::I24>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::I32 => build::<i32>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::I64 => build::<i64>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::U8 => build::<u8>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::U16 => build::<u16>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::U32 => build::<u32>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            SampleFormat::U64 => build::<u64>(
                &device,
                config,
                plan,
                failed.clone(),
                midi,
                meter.clone(),
                notify,
            ),
            _ => return Err(format!("Unsupported output format {format:?}").into()),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            failed,
            description,
            meter,
        })
    }
    pub fn meter(&self) -> Option<signalweft_dsp::meter::MeterReading> {
        self.meter.read()
    }
    pub fn processor_metrics(&self) -> Option<signalweft_dsp::processor::ProcessorReading> {
        self.meter.read_processor()
    }
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}
fn format_rank(format: SampleFormat) -> Option<u8> {
    Some(match format {
        SampleFormat::F32 => 0,
        SampleFormat::I16 => 1,
        SampleFormat::F64 => 2,
        SampleFormat::I24 => 3,
        SampleFormat::I32 => 4,
        SampleFormat::U16 => 5,
        SampleFormat::I8 => 6,
        SampleFormat::U8 => 7,
        SampleFormat::I64 => 8,
        SampleFormat::U32 => 9,
        SampleFormat::U64 => 10,
        _ => return None,
    })
}
fn valid(config: SupportedStreamConfig) -> bool {
    (1..=32).contains(&config.channels())
        && (8000..=384000).contains(&config.sample_rate())
        && format_rank(config.sample_format()).is_some()
}
/// Keep an already compatible stereo default to avoid resampling; otherwise choose
/// a bounded supported range closest to 48 kHz, preferring stereo and float.
fn choose_output(
    default: Option<SupportedStreamConfig>,
    ranges: impl Iterator<Item = SupportedStreamConfigRange>,
) -> Option<SupportedStreamConfig> {
    if let Some(config) = default.filter(|c| valid(*c) && c.channels() == 2) {
        return Some(config);
    }
    default
        .filter(|c| valid(*c))
        .into_iter()
        .chain(ranges.filter_map(|range| {
            let min = range.min_sample_rate().max(8000);
            let max = range.max_sample_rate().min(384000);
            if min > max {
                return None;
            }
            range
                .try_with_sample_rate(48000.clamp(min, max))
                .filter(|c| valid(*c))
        }))
        .min_by_key(|c| {
            (
                c.channels().abs_diff(2),
                c.sample_rate().abs_diff(48000),
                format_rank(c.sample_format()).unwrap_or(u8::MAX),
            )
        })
}
fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut plan: RenderPlan,
    failed: Arc<AtomicBool>,
    mut midi: Option<(MidiReader, NodeId)>,
    meter: Arc<MeterMailbox>,
    notify: impl Fn() + Send + Sync + 'static,
) -> std::result::Result<Stream, cpal::Error> {
    let channels = config.channels as usize;
    let window = (config.sample_rate / 20).max(1) as usize;
    let mut frames = 0usize;
    let error_flag = failed.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            if failed.load(Ordering::Relaxed) {
                data.fill(T::from_sample(0.0));
                return;
            }
            let started = std::time::Instant::now();
            if let Some((reader, target)) = &mut midi
                && !reader.drain(&mut plan, *target)
            {
                data.fill(T::from_sample(0.0));
                failed.store(true, Ordering::Relaxed);
                return;
            }
            write_frames(data, channels, || plan.sample_stereo());
            let count = data.len() / channels;
            if let Ok(count) = u32::try_from(count) {
                plan.observe_processor_block(
                    count,
                    Some(u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX)),
                );
            }
            frames += count;
            if frames >= window {
                meter.publish(plan.take_meter(), plan.processor_reading());
                frames = 0;
            }
        },
        move |_error| {
            if !error_flag.swap(true, Ordering::Relaxed) {
                notify();
            }
        },
        None,
    )
}
fn write_frames<T: Sample + FromSample<f32>>(
    output: &mut [T],
    channels: usize,
    mut frame: impl FnMut() -> [f32; 2],
) {
    if channels == 0 {
        output.fill(T::from_sample(0.0));
        return;
    }
    let mut chunks = output.chunks_exact_mut(channels);
    for device_frame in &mut chunks {
        let [l, r] = frame();
        if channels == 1 {
            device_frame[0] = T::from_sample((l + r) * 0.5);
        } else {
            device_frame[0] = T::from_sample(l);
            device_frame[1] = T::from_sample(r);
            device_frame[2..].fill(T::from_sample(0.0));
        }
    }
    chunks.into_remainder().fill(T::from_sample(0.0));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_callback_mapping_mono_stereo_and_surround() {
        let mut surround = [1.0_f32; 9];
        let mut frames = 0;
        write_frames(&mut surround, 4, || {
            frames += 1;
            [0.25, -0.5]
        });
        assert_eq!(surround, [0.25, -0.5, 0.0, 0.0, 0.25, -0.5, 0.0, 0.0, 0.0]);
        assert_eq!(frames, 2);
        let mut mono = [0.0_f32; 2];
        write_frames(&mut mono, 1, || [0.25, -0.5]);
        assert_eq!(mono, [-0.125; 2]);
        let mut stereo = [0_i16; 4];
        write_frames(&mut stereo, 2, || [0.25, -0.5]);
        assert_eq!(
            stereo,
            [
                i16::from_sample(0.25_f32),
                i16::from_sample(-0.5_f32),
                i16::from_sample(0.25_f32),
                i16::from_sample(-0.5_f32)
            ]
        );
    }
    #[test]
    fn callback_uses_shared_engine_and_stays_bounded() {
        let mut plan = RenderPlan::compile(&crate::starter_rack(), 48000).unwrap();
        plan.set_monitor(0.05);
        let mut buffer = [0.0_f32; 777 * 2];
        write_frames(&mut buffer, 2, || plan.sample_stereo());
        assert!(buffer.iter().all(|x| x.abs() <= 0.05));
        assert!(buffer.iter().any(|x| x.abs() > 0.01));
        assert!(buffer.as_chunks::<2>().0.iter().all(|x| x[0] == x[1]));
    }
}

#[cfg(test)]
mod negotiation_tests {
    use super::*;
    use cpal::SupportedBufferSize;
    fn range(ch: u16, min: u32, max: u32, format: SampleFormat) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(ch, min, max, SupportedBufferSize::Unknown, format)
    }
    #[test]
    fn prefers_compatible_stereo_default_and_selects_safe_fallback() {
        let default =
            SupportedStreamConfig::new(2, 44100, SupportedBufferSize::Unknown, SampleFormat::I16);
        let ranges = [range(2, 48000, 48000, SampleFormat::F32)];
        assert_eq!(
            choose_output(Some(default), ranges.into_iter()),
            Some(default)
        );
        let mono =
            SupportedStreamConfig::new(1, 48000, SupportedBufferSize::Unknown, SampleFormat::F32);
        let chosen = choose_output(
            Some(mono),
            [
                range(0, 48000, 48000, SampleFormat::F32),
                range(2, 44100, 96000, SampleFormat::F32),
                range(2, 2, 3, SampleFormat::F32),
            ]
            .into_iter(),
        )
        .unwrap();
        assert_eq!(chosen.channels(), 2);
        assert_eq!(chosen.sample_rate(), 48000);
        assert!(choose_output(None, [range(2, 1, 2000, SampleFormat::I16)].into_iter()).is_none());
    }
}
