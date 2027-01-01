//! Explicit output and opt-in input device adapter. Never opens a device until explicitly requested.
use crate::{
    audio_health::{Fault, Health},
    input::{InputLease, Reader},
    meter::MeterMailbox,
    midi::MidiReader,
};
use cpal::{
    BufferSize, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedBufferSize, SupportedStreamConfig, SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{ModuleKind, NodeId, Rack},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct AudioOutput {
    _stream: Stream,
    input: Option<InputLease>,
    monitor: Arc<AtomicBool>,
    health: Arc<Health>,
    pub description: String,
    pub buffer_description: String,
    meter: Arc<MeterMailbox>,
}
impl AudioOutput {
    pub fn start(
        editor: &crate::editor::Editor,
        buffer: Option<u32>,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::start_routed(editor, None, buffer, notify)
    }
    pub fn start_routed(
        editor: &crate::editor::Editor,
        midi: Option<(MidiReader, NodeId)>,
        buffer: Option<u32>,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::start_mode(editor, midi, false, buffer, notify)
    }
    pub fn start_input(
        editor: &crate::editor::Editor,
        buffer: Option<u32>,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        validate_input_rack(&editor.rack)?;
        Self::start_mode(editor, None, true, buffer, notify)
    }
    fn start_mode(
        editor: &crate::editor::Editor,
        midi: Option<(MidiReader, NodeId)>,
        input_enabled: bool,
        buffer: Option<u32>,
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
        let (buffer_size, buffer_description) = negotiate_buffer(buffer, *supported.buffer_size())?;
        let mut config: StreamConfig = supported.into();
        config.buffer_size = buffer_size;
        let description = format!("{description} • {buffer_description}");
        if config.channels == 0 {
            return Err("Invalid output channel count".into());
        }
        let mut plan = editor.compile_plan(config.sample_rate)?;
        let budget = plan.graph_budget();
        let description = format!(
            "{description} • {} nodes, {} cables, {:.2} MiB capped DSP storage",
            budget.nodes,
            budget.cables,
            budget.bounded_state_bytes as f64 / 1048576.0
        );
        let monitor = Arc::new(AtomicBool::new(!input_enabled));
        plan.set_monitor(if input_enabled { 0. } else { 0.05 });
        let health = Arc::new(Health::new(notify));
        let meter = Arc::new(MeterMailbox::default());
        let (input, reader) = if input_enabled {
            let (lease, reader) = InputLease::prepare(config.sample_rate, buffer, health.clone())?;
            (Some(lease), Some(reader))
        } else {
            (None, None)
        };
        let description = if let Some(lease) = &input {
            format!(
                "{description} • {} • input monitor muted",
                lease.description
            )
        } else {
            description
        };
        macro_rules! output {
            ($t:ty) => {
                build::<$t>(
                    &device,
                    config,
                    plan,
                    health.clone(),
                    midi,
                    reader,
                    monitor.clone(),
                    meter.clone(),
                )
            };
        }
        let stream = match format {
            SampleFormat::F32 => output!(f32),
            SampleFormat::F64 => output!(f64),
            SampleFormat::I8 => output!(i8),
            SampleFormat::I16 => output!(i16),
            SampleFormat::I24 => output!(cpal::I24),
            SampleFormat::I32 => output!(i32),
            SampleFormat::I64 => output!(i64),
            SampleFormat::U8 => output!(u8),
            SampleFormat::U16 => output!(u16),
            SampleFormat::U32 => output!(u32),
            SampleFormat::U64 => output!(u64),
            _ => return Err(format!("Unsupported output format {format:?}").into()),
        }?;
        stream.play()?;
        if let Some(lease) = &input {
            lease.play()?;
        }
        Ok(Self {
            _stream: stream,
            input,
            monitor,
            health,
            description,
            buffer_description,
            meter,
        })
    }
    pub fn input_enabled(&self) -> bool {
        self.input.is_some()
    }
    pub fn input_monitor(&self) -> bool {
        self.monitor.load(Ordering::Acquire)
    }
    pub fn toggle_input_monitor(&self) -> Option<bool> {
        self.input_enabled()
            .then(|| !self.monitor.fetch_xor(true, Ordering::AcqRel))
    }
    pub fn meter(&self) -> Option<signalweft_dsp::meter::MeterReading> {
        self.meter.read()
    }
    pub fn processor_metrics(&self) -> Option<signalweft_dsp::processor::ProcessorReading> {
        self.meter.read_processor()
    }
    pub fn fault(&self) -> Option<Fault> {
        self.health.fault()
    }
}
/// An advertised range only describes what can be requested. Actual callback
/// sizes are measured separately, and unknown capability uses host defaults.
pub(crate) fn negotiate_buffer(
    request: Option<u32>,
    supported: SupportedBufferSize,
) -> Result<(BufferSize, String)> {
    let Some(request) = request else {
        return Ok((BufferSize::Default, "host buffer default".into()));
    };
    if !(32..=8192).contains(&request) {
        return Err("Audio buffer request must be 32–8192 frames".into());
    }
    match supported {
        SupportedBufferSize::Range { min, max } if min.max(32) <= max.min(8192) => {
            let selected = request.clamp(min.max(32), max.min(8192));
            Ok((
                BufferSize::Fixed(selected),
                format!("buffer request {request} → {selected} frames"),
            ))
        }
        _ => Ok((
            BufferSize::Default,
            format!("buffer request {request}; host default (no compatible advertised range)"),
        )),
    }
}
fn validate_input_rack(rack: &Rack) -> Result<()> {
    if !rack.nodes().any(|(_, k)| k == ModuleKind::StereoInput) {
        return Err("Add a Stereo audio input module first".into());
    }
    if rack.nodes().any(|(_, k)| k == ModuleKind::GraphRecorder) {
        return Err("Remove the graph recorder before enabling native input".into());
    }
    Ok(())
}
fn render_input_frame(plan: &mut RenderPlan, input: [f32; 2], audible: bool) -> [f32; 2] {
    let frame = plan.sample_stereo_input(input);
    if audible { frame } else { [0.; 2] }
}
pub(crate) fn format_rank(format: SampleFormat) -> Option<u8> {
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
pub(crate) fn valid(config: SupportedStreamConfig) -> bool {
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
#[allow(clippy::too_many_arguments)]
fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut plan: RenderPlan,
    health: Arc<Health>,
    mut midi: Option<(MidiReader, NodeId)>,
    mut input: Option<Reader>,
    monitor: Arc<AtomicBool>,
    meter: Arc<MeterMailbox>,
) -> std::result::Result<Stream, cpal::Error> {
    let channels = config.channels as usize;
    let window = (config.sample_rate / 20).max(1) as usize;
    let mut frames = 0usize;
    let error_health = health.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            if !health.healthy() {
                data.fill(T::from_sample(0.0));
                return;
            }
            let started = std::time::Instant::now();
            if let Some((reader, target)) = &mut midi
                && !reader.drain(&mut plan, *target)
            {
                data.fill(T::from_sample(0.0));
                health.fail(Fault::MidiQueue);
                return;
            }
            let audible = monitor.load(Ordering::Acquire);
            plan.set_monitor(if audible { 0.05 } else { 0. });
            write_frames(data, channels, || {
                if let Some(reader) = &mut input {
                    render_input_frame(&mut plan, reader.next(), audible)
                } else {
                    plan.sample_stereo()
                }
            });
            if !health.healthy() || input.as_ref().is_some_and(|r| !r.healthy()) {
                data.fill(T::from_sample(0.0));
                health.fail(Fault::InputQueue);
                return;
            }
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
        move |error| error_health.fail(Fault::from_kind(error.kind())),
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
    fn input_policy_rejects_missing_input_and_recorder_before_any_device() {
        let mut editor = crate::editor::Editor::default();
        assert!(AudioOutput::start_input(&editor, None, || {}).is_err());
        editor.rack.add(ModuleKind::StereoInput).unwrap();
        assert!(validate_input_rack(&editor.rack).is_ok());
        editor.rack.add(ModuleKind::GraphRecorder).unwrap();
        assert!(AudioOutput::start_input(&editor, None, || {}).is_err());
    }
    #[test]
    fn input_monitor_mutes_the_output_but_keeps_aggregate_measurement() {
        use signalweft_dsp::rack::{Cable, Port};
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::StereoInput).unwrap();
        let output = rack.add(ModuleKind::StereoOutput).unwrap();
        for index in 0..2 {
            rack.connect(Cable {
                source: Port {
                    node: source,
                    index,
                },
                destination: Port {
                    node: output,
                    index,
                },
            })
            .unwrap();
        }
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.05);
        for _ in 0..4096 {
            assert_eq!(render_input_frame(&mut plan, [0.25, -0.5], false), [0.; 2]);
        }
        let meter = plan.take_meter();
        assert_eq!(meter.peak, [0.25, 0.5]);
        let [l, r] = render_input_frame(&mut plan, [0.25, -0.5], true);
        assert!((l - 0.0125).abs() < 1e-6 && (r + 0.025).abs() < 1e-6);
        assert_eq!(render_input_frame(&mut plan, [0.25, -0.5], false), [0.; 2]);
    }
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
    fn buffer_negotiation_respects_app_and_device_ranges_without_claiming_callback_size() {
        for (req, supported, expected) in [
            (
                None,
                SupportedBufferSize::Range { min: 64, max: 512 },
                BufferSize::Default,
            ),
            (
                Some(128),
                SupportedBufferSize::Range { min: 64, max: 512 },
                BufferSize::Fixed(128),
            ),
            (
                Some(32),
                SupportedBufferSize::Range { min: 64, max: 512 },
                BufferSize::Fixed(64),
            ),
            (
                Some(8192),
                SupportedBufferSize::Range { min: 64, max: 512 },
                BufferSize::Fixed(512),
            ),
            (Some(128), SupportedBufferSize::Unknown, BufferSize::Default),
            (
                Some(128),
                SupportedBufferSize::Range { min: 0, max: 0 },
                BufferSize::Default,
            ),
            (
                Some(128),
                SupportedBufferSize::Range {
                    min: 9000,
                    max: 10000,
                },
                BufferSize::Default,
            ),
            (
                Some(128),
                SupportedBufferSize::Range { min: 512, max: 64 },
                BufferSize::Default,
            ),
        ] {
            assert_eq!(negotiate_buffer(req, supported).unwrap().0, expected);
        }
        assert!(negotiate_buffer(Some(31), SupportedBufferSize::Unknown).is_err());
        assert!(negotiate_buffer(Some(8193), SupportedBufferSize::Unknown).is_err());
        assert!(
            negotiate_buffer(Some(64), SupportedBufferSize::Range { min: 128, max: 512 })
                .unwrap()
                .1
                .contains("64 → 128")
        );
    }
    #[test]
    fn explicit_retry_builds_fresh_plan_for_new_default_rate() {
        use crate::audio_health::{Fault, Health};
        let rack = crate::starter_rack();
        let first =
            SupportedStreamConfig::new(2, 44100, SupportedBufferSize::Unknown, SampleFormat::F32);
        let new =
            SupportedStreamConfig::new(2, 96000, SupportedBufferSize::Unknown, SampleFormat::F32);
        let mut old = RenderPlan::compile(
            &rack,
            choose_output(Some(first), [].into_iter())
                .unwrap()
                .sample_rate(),
        )
        .unwrap();
        for _ in 0..100 {
            old.sample_stereo();
        }
        let prior = Health::new(|| {});
        prior.fail(Fault::Format);
        assert!(!prior.healthy());
        // A fresh explicit start, not an update of the old plan or latch.
        let fresh = Health::new(|| {});
        let mut plan = RenderPlan::compile(
            &rack,
            choose_output(Some(new), [].into_iter())
                .unwrap()
                .sample_rate(),
        )
        .unwrap();
        assert!(fresh.healthy());
        assert_eq!(plan.graph_budget().sample_rate, 96000);
        assert_eq!(plan.take_meter().frames, 0);
        assert_eq!(plan.sample_stereo(), [0.; 2]);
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
