//! Compile rack into an allocation-free, sample-clock execution plan.
use crate::cellular::Cellular;
use crate::control::{
    Adsr, AdsrSettings, Affine, AhrEnvelope, AsymmetricSlew, BipolarLogic, ClockMultiplier,
    DualSampleHold, Edge, Follower, PulseMeasurement, Quantizer, SampleHold, SequentialSwitch,
    Slew, Trigger, TriggerBurst, TriggerDelay, VoltageSelector,
};
use crate::convolution::{Convolver, MAX_PLAN_IR_TAPS};
use crate::delay::{
    CoupledStrings, CrossFeedbackDelay, Delay, DelayLine, DrivenWaveguide, DuckingStereoDelay,
    MAX_DELAY_SECONDS, MultiTap, PRECEDENCE_SECONDS, PluckedString, ReverseEcho, STRING_SECONDS,
    StereoDiffusion, StereoPrecedence, TunedComb,
};
use crate::detector::{LevelDetector, StereoPeakRms, SubharmonicDivider, TransientDetector};
use crate::dynamics::{
    Compressor, CompressorSettings, DynamicEq, Limiter, Multiband, MultibandLimiter, NoiseGate,
    StereoAgc, StereoCompressor, StereoDeEsser, StereoExpander, StereoRmsGate,
    StereoTransientShaper, TransientShaper,
};
use crate::envelope::SegmentEnvelope;
use crate::filter::{
    Cabinet, Crossover, Eq3, Filter, FilterMode, Formant, FrequencyWidth, Ladder, ResonatorBank,
    ResonatorPair, StereoBandNotch, StereoDualShelf, StereoFilterMorph, StereoPeakingEq,
    StereoTiltEq,
};
use crate::freeze::SpectralFreeze;
use crate::granular::Granular;
use crate::lfo::Lfo;
use crate::meter::{Meter, MeterReading};
use crate::midi::{
    MidiCc, MidiClock, MidiEvent, MidiMono, MidiRealtime, MidiRoute, MpeZone, NoteId, PolySynth,
    VoiceModulation,
};
use crate::mixer::Mixer;
use crate::modal::ModalPercussion;
use crate::modulation::{
    CHORUS_SECONDS, Chorus, FLANGER_SECONDS, Flanger, FrequencyShift, PITCH_SECONDS, Phaser,
    PitchShift, ROTARY_SECONDS, RingMod, Rotary, StereoChorus, StereoFlanger, StereoPhaser,
    StereoTremoloPan, WOW_FLUTTER_SECONDS, WowFlutter,
};
use crate::noise::{Noise, PinkNoise, RandomScaleStep, RandomTrigger, RandomVoltage, RandomWalk};
use crate::nonlinear::{Amp, Crusher, ShapeMode, Shaper, StereoExciter, StereoWaveshaper, Tape};
use crate::oscillator::{AnalyticMorph, Oscillator, QuadratureOscillator, Waveform};
use crate::pattern::PatternSequencer;
use crate::probe::{Impulse, Sweep};
use crate::rack::{Cable, ModuleKind, NodeId, Rack, RackError};
use crate::ramp::Ramp;
use crate::reverb::Reverb;
use crate::sample::{
    GraphRecorder, MAX_SAMPLE_FRAMES, Player, PolySample, SampleBuffer, SampleCloud, SampleScrub,
};
use crate::sequencer::EuclideanGate;
use crate::sequencer::{ArpMode, Arpeggiator, Sequence, StepOrder, euclidean_mask};
use crate::spectral::{
    SpectralFlux, StereoLatencyAlign, StereoSpectralBand, StereoSpectralDelay, StereoSpectralGate,
    StereoSpectralHold, StereoSpectralMorph, StereoSpectralShift, StereoVocoder,
};
use crate::spring::Spring;
use crate::transport::BarCounter;
use crate::transport::{Division, Transport, TransportPosition};
use crate::tuning::Tuning;
use crate::utility::{
    Comparator, DcBlock, MathMode, Rectifier, StereoBalance, StereoCrossfade, StereoDcRemoval,
    StereoMatrix, WindowComparator,
};
use std::collections::BTreeMap;

// Large spectral constructors use their own stack frame. In debug builds, a
// single match with all their return-value temporaries can exceed a 1 MiB
// Windows thread stack. Construction and all nested buffer allocations
// remain off the render path, with explicit bounded storage accounting.
#[inline(never)]
fn boxed_spectral_state<T>(make: impl FnOnce() -> T) -> Box<T> {
    Box::new(make())
}

#[derive(Debug, Clone)]
enum State {
    Oscillator(Oscillator),
    Noise(Noise),
    PinkNoise(PinkNoise),
    RandomVoltage(RandomVoltage),
    RandomTrigger(RandomTrigger),
    SegmentEnvelope(SegmentEnvelope),
    TransientDetector(TransientDetector),
    LevelDetector(LevelDetector),
    Rectifier(Rectifier),
    Comparator(Comparator),
    Impulse(Impulse),
    Sweep(Sweep),
    Constant(Ramp),
    Lfo(Lfo),
    Adsr(Adsr),
    DualAdsr([Adsr; 2]),
    Gate(Edge),
    Trigger(Trigger),
    Follower(Follower),
    SampleHold(SampleHold),
    Slew(Slew),
    Affine(Affine),
    Quantizer(Quantizer),
    Vca {
        level: Ramp,
    },
    Filter(Filter),
    Ladder(Ladder),
    ResonatorPair(ResonatorPair),
    ResonatorBank(Box<ResonatorBank>),
    Formant(Box<Formant>),
    Crossover(Crossover),
    Multiband(Box<Multiband>),
    TransientShaper(TransientShaper),
    Through,
    Gain {
        current: f64,
        target: f64,
        muted: bool,
    },
    UnitDelay {
        memory: f64,
    },
    Output,
    StereoOutput,
    StereoInput,
    StereoWidth(Ramp),
    StereoMatrix(StereoMatrix),
    StereoBalance(StereoBalance),
    GraphRecorder(GraphRecorder),
    SamplePlayer(Player),
    SampleScrub(SampleScrub),
    SampleCloud(Box<SampleCloud>),
    PolySample(Box<PolySample>),
    Mixer(Mixer),
    MonoSplit,
    MonoMerge,
    MidSideEncode,
    MidSideDecode,
    Delay(Delay),
    StereoDelay([Delay; 2]),
    Chorus(Chorus),
    Flanger(Flanger),
    Phaser(Phaser),
    Shaper(Shaper),
    Tape(Tape),
    Amp(Box<Amp>),
    Convolver(Convolver),
    Cabinet(Box<Cabinet>),
    Rotary(Rotary),
    MultiTap(MultiTap),
    ReverseEcho(ReverseEcho),
    WowFlutter(WowFlutter),
    SpectralFreeze(Box<SpectralFreeze>),
    StereoSpectralBand(Box<StereoSpectralBand>),
    StereoSpectralGate(Box<StereoSpectralGate>),
    StereoSpectralMorph(Box<StereoSpectralMorph>),
    StereoVocoder(Box<StereoVocoder>),
    StereoSpectralHold(Box<StereoSpectralHold>),
    StereoSpectralShift(Box<StereoSpectralShift>),
    StereoSpectralDelay(Box<StereoSpectralDelay>),
    SpectralFlux(Box<SpectralFlux>),
    StereoLatencyAlign(Box<StereoLatencyAlign>),
    PitchShift(PitchShift),
    FrequencyShift(Box<FrequencyShift>),
    Crusher(Crusher),
    RingMod(RingMod),
    DcBlock(DcBlock),
    Math(MathMode),
    Compressor(Compressor),
    StereoCompressor(StereoCompressor),
    StereoExpander(StereoExpander),
    StereoDeEsser(Box<StereoDeEsser>),
    DynamicEq(Box<DynamicEq>),
    StereoDiffusion(Box<StereoDiffusion>),
    PluckedString(Box<PluckedString>),
    DrivenWaveguide(Box<DrivenWaveguide>),
    CoupledStrings(Box<CoupledStrings>),
    ModalPercussion(Box<ModalPercussion>),
    StereoExciter(Box<StereoExciter>),
    SubharmonicDivider(SubharmonicDivider),
    QuadratureOscillator(QuadratureOscillator),
    AnalyticMorph(AnalyticMorph),
    DuckingStereoDelay(Box<DuckingStereoDelay>),
    CrossFeedbackDelay(Box<CrossFeedbackDelay>),
    StereoChorus(Box<StereoChorus>),
    StereoTremoloPan(StereoTremoloPan),
    TunedComb(Box<TunedComb>),
    StereoPhaser(Box<StereoPhaser>),
    StereoFilterMorph(Box<StereoFilterMorph>),
    StereoTiltEq(StereoTiltEq),
    StereoTransientShaper(StereoTransientShaper),
    StereoRmsGate(StereoRmsGate),
    WindowComparator(WindowComparator),
    AsymmetricSlew(AsymmetricSlew),
    StereoCrossfade(StereoCrossfade),
    DualSampleHold(DualSampleHold),
    RandomScaleStep(RandomScaleStep),
    ClockMultiplier(ClockMultiplier),
    BipolarLogic(BipolarLogic),
    StereoPeakRms(StereoPeakRms),
    TriggerBurst(TriggerBurst),
    TriggerDelay(TriggerDelay),
    PulseMeasurement(PulseMeasurement),
    VoltageSelector(VoltageSelector),
    SequentialSwitch(SequentialSwitch),
    AhrEnvelope(AhrEnvelope),
    RandomWalk(RandomWalk),
    StereoPrecedence(StereoPrecedence),
    StereoFlanger(StereoFlanger),
    StereoBandNotch(StereoBandNotch),
    StereoPeakingEq(StereoPeakingEq),
    StereoDualShelf(StereoDualShelf),
    StereoWaveshaper(Box<StereoWaveshaper>),
    StereoDcRemoval(StereoDcRemoval),
    FrequencyWidth(FrequencyWidth),
    StereoAgc(StereoAgc),
    Limiter(Limiter),
    MultibandLimiter(Box<MultibandLimiter>),
    NoiseGate(NoiseGate),
    Equalizer(Eq3),
    Reverb(Box<Reverb>),
    Spring(Box<Spring>),
    Granular(Box<Granular>),
    Transport,
    Division(Division),
    BarCounter(BarCounter),
    EuclideanGate(EuclideanGate),
    StepGate(Box<Sequence>),
    PitchSequence(Box<Sequence>),
    PatternSequencer(Box<PatternSequencer>),
    Cellular(Cellular),
    Arpeggiator(Arpeggiator),
    MidiMono(Box<MidiMono>),
    MidiClock(MidiClock),
    MidiCc(MidiCc),
    MidiOutput(Box<crate::midi_output::MidiOutput>),
    Calibration(crate::calibration::Calibration),
    PolySynth(Box<PolySynth>),
}

#[derive(Debug, Clone)]
struct Step {
    kind: ModuleKind,
    state: State,
    sources: Vec<(usize, usize, usize, f64)>,
    amplitude_connected: bool,
    bypass_channels: u8,
    bypassed: bool,
    midi_route: MidiRoute,
}

/// Conservative topology-only buffering range across supported audio paths.
/// Unknown explicitly means uncharacterized, variable-delay, or feedback paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredPathLatency {
    Disconnected,
    Unknown,
    Known { earliest: u32, latest: u32 },
}
impl DeclaredPathLatency {
    /// Shared C/WASM diagnostic representation. Nonnegative encodes the
    /// earliest/latest 32-bit frame fields; -1 unknown, -2 disconnected.
    pub fn packed(self) -> i64 {
        match self {
            Self::Known { earliest, latest } => (i64::from(earliest) << 32) | i64::from(latest),
            Self::Unknown => -1,
            Self::Disconnected => -2,
        }
    }
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Disconnected, p) | (p, Self::Disconnected) => p,
            (
                Self::Known {
                    earliest: a,
                    latest: b,
                },
                Self::Known {
                    earliest: c,
                    latest: d,
                },
            ) => Self::Known {
                earliest: a.min(c),
                latest: b.max(d),
            },
        }
    }
    fn add(self, frames: u32) -> Self {
        match self {
            Self::Known { earliest, latest } => Self::Known {
                earliest: earliest.saturating_add(frames),
                latest: latest.saturating_add(frames),
            },
            other => other,
        }
    }
}
pub const MAX_BOUNDED_STATE_BYTES: usize = 32 * 1024 * 1024;
/// Logical resource caps, not total allocator or process RSS. The byte count
/// is exactly the bounded storage category used by compilation's resource gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphBudget {
    pub nodes: usize,
    pub cables: usize,
    pub bounded_state_bytes: usize,
    pub sample_frames: usize,
    pub ir_taps: usize,
    pub bypassed_nodes: usize,
    pub sample_rate: u32,
}
impl GraphBudget {
    pub fn fields(self) -> [usize; 11] {
        [
            self.nodes,
            crate::rack::MAX_NODES,
            self.cables,
            crate::rack::MAX_CABLES,
            self.bounded_state_bytes,
            MAX_BOUNDED_STATE_BYTES,
            self.sample_frames,
            MAX_SAMPLE_FRAMES,
            self.ir_taps,
            MAX_PLAN_IR_TAPS,
            self.bypassed_nodes,
        ]
    }
}
pub const MAX_MIDI_EVENTS: usize = 128;
#[derive(Debug, Clone, Copy)]
struct TimedMidi {
    frame: u64,
    id: NodeId,
    event: MidiEvent,
}
#[derive(Debug, Clone)]
pub struct RenderPlan {
    steps: Vec<Step>,
    index: BTreeMap<NodeId, usize>,
    values: Vec<f64>,
    secondary: Vec<f64>,
    rate: f64,
    transport: Transport,
    midi_events: [Option<TimedMidi>; MAX_MIDI_EVENTS],
    midi_count: usize,
    automation: Box<[TimedControl]>,
    automation_cursor: usize,
    monitor: f64,
    target: f64,
    meter: Meter,
    processor: crate::processor::ProcessorReading,
    bounded_state_bytes: usize,
}

/// Explicit bounded authored smoothing event, prepared outside rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedControl {
    pub frame: u64,
    pub id: NodeId,
    pub parameter: u32,
    pub value: f64,
}
pub const MAX_AUTHORED_AUTOMATION_EVENTS: usize = 8192;
impl RenderPlan {
    pub fn prepare_authored_automation(&mut self, events: Vec<TimedControl>) -> bool {
        if events.len() > MAX_AUTHORED_AUTOMATION_EVENTS
            || self.transport.position().rendered_frames != 0
            || events.windows(2).any(|w| w[0].frame > w[1].frame)
        {
            return false;
        }
        let old_bytes = std::mem::size_of_val(self.automation.as_ref());
        let new_bytes = events.len() * std::mem::size_of::<TimedControl>();
        let Some(total) = self
            .bounded_state_bytes
            .checked_sub(old_bytes)
            .and_then(|base| base.checked_add(new_bytes))
        else {
            return false;
        };
        if total > MAX_BOUNDED_STATE_BYTES {
            return false;
        }
        // Probe every exact live-control target while stopped; no partial edits
        // to the real plan if any event is invalid.
        if !events.is_empty() {
            let mut probe = self.clone();
            for e in &events {
                if e.frame > 600 * self.rate as u64
                    || !probe.smooth_control(e.id, e.parameter, e.value)
                {
                    return false;
                }
            }
        }
        self.automation = events.into_boxed_slice();
        self.automation_cursor = 0;
        self.bounded_state_bytes = total;
        true
    }
    fn apply_authored_automation(&mut self) {
        let frame = self.transport.position().rendered_frames;
        while let Some(e) = self.automation.get(self.automation_cursor).copied() {
            if e.frame != frame {
                break;
            }
            let _ = self.smooth_control(e.id, e.parameter, e.value);
            self.automation_cursor += 1;
        }
    }

    /// Explicit, non-render diagnostic. This does not alter the graph, align
    /// cables, or describe phase delay, envelopes, or physical propagation.
    /// A known range includes declared buffering across supported audio paths.
    pub fn declared_path_latency(&self, id: NodeId) -> Option<DeclaredPathLatency> {
        let &target = self.index.get(&id)?;
        self.declared_path_ranges(target + 1).get(target).copied()
    }
    /// One bounded traversal for all explicit diagnostic queries. Stable node
    /// IDs, not execution order, determine the returned entry ordering.
    pub fn declared_latency_snapshot(&self) -> Vec<(NodeId, DeclaredPathLatency)> {
        let paths = self.declared_path_ranges(self.steps.len());
        self.index
            .iter()
            .map(|(&id, &index)| (id, paths[index]))
            .collect()
    }
    fn declared_path_ranges(&self, limit: usize) -> Vec<DeclaredPathLatency> {
        use DeclaredPathLatency::{Disconnected, Known, Unknown};
        use ModuleKind::*;
        let mut paths = Vec::with_capacity(limit);
        for (i, step) in self.steps.iter().enumerate().take(limit) {
            let (audio_ports, latency) = if step.bypassed {
                (usize::from(step.bypass_channels), 0)
            } else {
                match step.kind {
                    Sine | Saw | Triangle | Pulse | Noise | PinkNoise | Constant | Lfo
                    | TestImpulse | LinearSweep | StereoInput => {
                        paths.push(Known {
                            earliest: 0,
                            latest: 0,
                        });
                        continue;
                    }
                    Through | Gain | Vca | Output | MonoSplit => (1, 0),
                    StereoOutput | MonoMerge | MidSideEncode | MidSideDecode => (2, 0),
                    Mixer => (4, 0),
                    Limiter | MultibandLimiter => (
                        1,
                        step.kind
                            .declared_latency_frames(self.rate as u32)
                            .unwrap_or(0),
                    ),
                    StereoSpectralBand | StereoSpectralGate | StereoSpectralShift
                    | StereoSpectralHold => (2, step.kind.fixed_latency_frames()),
                    StereoSpectralMorph => (4, step.kind.fixed_latency_frames()),
                    StereoLatencyAlign => match &step.state {
                        State::StereoLatencyAlign(s) => (2, s.delay_frames()),
                        _ => {
                            paths.push(Unknown);
                            continue;
                        }
                    },
                    _ => {
                        paths.push(Unknown);
                        continue;
                    }
                }
            };
            let mut range = Disconnected;
            for &(port, source, _, gain) in &step.sources {
                if port >= audio_ports || gain == 0. {
                    continue;
                }
                let upstream = if source < i { paths[source] } else { Unknown };
                range = range.merge(upstream);
            }
            paths.push(range.add(latency));
        }
        paths
    }
    pub fn compile(rack: &Rack, sample_rate: u32) -> Result<Self, RackError> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(RackError::InvalidSampleRate);
        }
        let delay_bytes = rack
            .nodes()
            .map(|(_, kind)| match kind {
                ModuleKind::CoupledStrings => 2 * DelayLine::capacity(sample_rate, STRING_SECONDS),
                ModuleKind::PluckedString | ModuleKind::DrivenWaveguide | ModuleKind::TunedComb => {
                    DelayLine::capacity(sample_rate, STRING_SECONDS)
                }
                ModuleKind::Delay | ModuleKind::MultiTap => {
                    DelayLine::capacity(sample_rate, MAX_DELAY_SECONDS)
                }
                ModuleKind::ReverseEcho => 2 * DelayLine::capacity(sample_rate, MAX_DELAY_SECONDS),
                ModuleKind::StereoDelay | ModuleKind::DuckingStereoDelay => {
                    2 * DelayLine::capacity(sample_rate, MAX_DELAY_SECONDS)
                }
                ModuleKind::StereoPrecedence => {
                    2 * DelayLine::capacity(sample_rate, PRECEDENCE_SECONDS)
                }
                ModuleKind::StereoChorus => 2 * DelayLine::capacity(sample_rate, CHORUS_SECONDS),
                ModuleKind::Chorus => DelayLine::capacity(sample_rate, CHORUS_SECONDS),
                ModuleKind::Flanger => DelayLine::capacity(sample_rate, FLANGER_SECONDS),
                ModuleKind::StereoFlanger => 2 * DelayLine::capacity(sample_rate, FLANGER_SECONDS),
                ModuleKind::PitchShift => 2 * DelayLine::capacity(sample_rate, PITCH_SECONDS),
                ModuleKind::WowFlutter => DelayLine::capacity(sample_rate, WOW_FLUTTER_SECONDS),
                ModuleKind::Rotary => DelayLine::capacity(sample_rate, ROTARY_SECONDS),
                _ => 0,
            })
            .sum::<usize>()
            * std::mem::size_of::<f32>();
        let cross_delay_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::CrossFeedbackDelay)
            .count()
            * CrossFeedbackDelay::storage_bytes(sample_rate);
        let diffusion_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoDiffusion)
            .count()
            * StereoDiffusion::storage_bytes(sample_rate);
        let limiter_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::Limiter)
            .count()
            * Limiter::storage_bytes(sample_rate);
        let reverb_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::Reverb)
            .count()
            * Reverb::storage_bytes(sample_rate);
        let granular_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::Granular)
            .count()
            * Granular::storage_bytes(sample_rate);
        let freeze_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::SpectralFreeze)
            .count()
            * std::mem::size_of::<SpectralFreeze>();
        let frequency_shift_bytes = rack
            .nodes()
            .filter(|(_, k)| *k == ModuleKind::FrequencyShift)
            .count()
            * std::mem::size_of::<FrequencyShift>();
        let spring_bytes = rack
            .nodes()
            .filter(|(_, k)| *k == ModuleKind::Spring)
            .count()
            * Spring::storage_bytes(sample_rate);
        let multiband_limiter_bytes = rack
            .nodes()
            .filter(|(_, k)| *k == ModuleKind::MultibandLimiter)
            .count()
            * MultibandLimiter::storage_bytes(sample_rate);
        let recorder_bytes = rack
            .nodes()
            .filter(|(_, k)| *k == ModuleKind::GraphRecorder)
            .count()
            * GraphRecorder::storage_bytes(sample_rate);
        let waveshaper_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoWaveshaper)
            .count()
            * std::mem::size_of::<StereoWaveshaper>();
        let spectral_band_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralBand)
            .count()
            * StereoSpectralBand::storage_bytes();
        let spectral_gate_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralGate)
            .count()
            * StereoSpectralGate::storage_bytes();
        let spectral_morph_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralMorph)
            .count()
            * StereoSpectralMorph::storage_bytes();
        let vocoder_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoVocoder)
            .count()
            * std::mem::size_of::<StereoVocoder>();
        let spectral_hold_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralHold)
            .count()
            * StereoSpectralHold::storage_bytes();
        let spectral_shift_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralShift)
            .count()
            * StereoSpectralShift::storage_bytes();
        let spectral_delay_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoSpectralDelay)
            .count()
            * StereoSpectralDelay::storage_bytes();
        let spectral_flux_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::SpectralFlux)
            .count()
            * std::mem::size_of::<SpectralFlux>();
        let latency_align_bytes = rack
            .nodes()
            .filter(|(_, kind)| *kind == ModuleKind::StereoLatencyAlign)
            .count()
            * StereoLatencyAlign::storage_bytes();
        let bounded_state_bytes = delay_bytes
            + latency_align_bytes
            + spectral_flux_bytes
            + spectral_delay_bytes
            + spectral_shift_bytes
            + spectral_hold_bytes
            + vocoder_bytes
            + spectral_morph_bytes
            + spectral_band_bytes
            + spectral_gate_bytes
            + waveshaper_bytes
            + diffusion_bytes
            + cross_delay_bytes
            + limiter_bytes
            + reverb_bytes
            + granular_bytes
            + freeze_bytes
            + frequency_shift_bytes
            + spring_bytes
            + multiband_limiter_bytes
            + recorder_bytes;
        if bounded_state_bytes > MAX_BOUNDED_STATE_BYTES {
            return Err(RackError::ResourceLimit);
        }
        let order = rack.order()?;
        let index: BTreeMap<NodeId, usize> =
            order.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let steps = order
            .iter()
            .map(|&id| {
                let kind = rack.kind(id).ok_or(RackError::UnknownNode)?;
                let state = match kind {
                    ModuleKind::Unison => State::Oscillator(Oscillator::new(Waveform::Unison)),
                    ModuleKind::Sub => State::Oscillator(Oscillator::new(Waveform::Sub)),
                    ModuleKind::Additive => State::Oscillator(Oscillator::new(Waveform::Additive)),
                    ModuleKind::PhaseModulation => {
                        State::Oscillator(Oscillator::new(Waveform::PhaseModulation))
                    }
                    ModuleKind::FrequencyModulation => {
                        State::Oscillator(Oscillator::new(Waveform::FrequencyModulation))
                    }
                    ModuleKind::HardSync => State::Oscillator(Oscillator::new(Waveform::HardSync)),
                    ModuleKind::Wavetable => {
                        State::Oscillator(Oscillator::new(Waveform::Wavetable))
                    }
                    ModuleKind::Sine => State::Oscillator(Oscillator::new(Waveform::Sine)),
                    ModuleKind::Saw => State::Oscillator(Oscillator::new(Waveform::Saw)),
                    ModuleKind::Triangle => State::Oscillator(Oscillator::new(Waveform::Triangle)),
                    ModuleKind::Pulse => State::Oscillator(Oscillator::new(Waveform::Pulse)),
                    ModuleKind::Rectifier => State::Rectifier(Rectifier::default()),
                    ModuleKind::Comparator => State::Comparator(Comparator::default()),
                    ModuleKind::LevelDetector => {
                        State::LevelDetector(LevelDetector::new(f64::from(sample_rate)))
                    }
                    ModuleKind::TransientDetector => {
                        State::TransientDetector(TransientDetector::new(f64::from(sample_rate)))
                    }
                    ModuleKind::SegmentEnvelope => {
                        State::SegmentEnvelope(SegmentEnvelope::default())
                    }
                    ModuleKind::RandomTrigger => State::RandomTrigger(RandomTrigger::default()),
                    ModuleKind::RandomSmooth => State::RandomVoltage(RandomVoltage::smooth()),
                    ModuleKind::RandomStep => State::RandomVoltage(RandomVoltage::default()),
                    ModuleKind::PinkNoise => State::PinkNoise(PinkNoise::new(
                        u64::from(id.get()).wrapping_mul(0x9e3779b97f4a7c15),
                    )),
                    ModuleKind::Noise => State::Noise(Noise::new(
                        u64::from(id.get()).wrapping_mul(0x9e3779b97f4a7c15),
                    )),
                    ModuleKind::TestImpulse => State::Impulse(Impulse::default()),
                    ModuleKind::LinearSweep => State::Sweep(Sweep::default()),
                    ModuleKind::Constant => State::Constant(Ramp::new(0.0)),
                    ModuleKind::Lfo => State::Lfo(Lfo::default()),
                    ModuleKind::DualEnvelope => {
                        State::DualAdsr(std::array::from_fn(|_| Adsr::default()))
                    }
                    ModuleKind::Adsr => State::Adsr(Adsr::default()),
                    ModuleKind::Gate => State::Gate(Edge::default()),
                    ModuleKind::Trigger => State::Trigger(Trigger::default()),
                    ModuleKind::Follower => State::Follower(Follower::new(f64::from(sample_rate))),
                    ModuleKind::SampleHold => State::SampleHold(SampleHold::default()),
                    ModuleKind::Slew => State::Slew(Slew::default()),
                    ModuleKind::Attenuverter => State::Affine(Affine::default()),
                    ModuleKind::Quantizer => State::Quantizer(Quantizer::default()),
                    ModuleKind::Vca => State::Vca {
                        level: Ramp::new(1.0),
                    },
                    ModuleKind::TransientShaper => {
                        State::TransientShaper(TransientShaper::new(f64::from(sample_rate)))
                    }
                    ModuleKind::Multiband => {
                        State::Multiband(Box::new(Multiband::new(sample_rate)))
                    }
                    ModuleKind::Crossover => {
                        State::Crossover(Crossover::new(f64::from(sample_rate), 1000.0))
                    }
                    ModuleKind::Formant => {
                        State::Formant(Box::new(Formant::new(f64::from(sample_rate))))
                    }
                    ModuleKind::ResonatorBank => {
                        State::ResonatorBank(Box::new(ResonatorBank::new(f64::from(sample_rate))))
                    }
                    ModuleKind::ResonatorPair => {
                        State::ResonatorPair(ResonatorPair::new(f64::from(sample_rate)))
                    }
                    ModuleKind::Ladder => State::Ladder(Ladder::new(f64::from(sample_rate))),
                    ModuleKind::Notch => {
                        State::Filter(Filter::new(f64::from(sample_rate), FilterMode::Notch))
                    }
                    ModuleKind::AllPass => {
                        State::Filter(Filter::new(f64::from(sample_rate), FilterMode::AllPass))
                    }
                    ModuleKind::LowPass => {
                        State::Filter(Filter::new(f64::from(sample_rate), FilterMode::Low))
                    }
                    ModuleKind::HighPass => {
                        State::Filter(Filter::new(f64::from(sample_rate), FilterMode::High))
                    }
                    ModuleKind::BandPass => {
                        State::Filter(Filter::new(f64::from(sample_rate), FilterMode::Band))
                    }
                    ModuleKind::Through => State::Through,
                    ModuleKind::Gain => State::Gain {
                        current: 1.0,
                        target: 1.0,
                        muted: false,
                    },
                    ModuleKind::UnitDelay => State::UnitDelay { memory: 0.0 },
                    ModuleKind::Output => State::Output,
                    ModuleKind::StereoOutput => State::StereoOutput,
                    ModuleKind::StereoInput => State::StereoInput,
                    ModuleKind::GraphRecorder => {
                        State::GraphRecorder(GraphRecorder::new(sample_rate))
                    }
                    ModuleKind::StereoBalance => {
                        State::StereoBalance(StereoBalance::new(sample_rate))
                    }
                    ModuleKind::StereoMatrix => State::StereoMatrix(StereoMatrix::default()),
                    ModuleKind::StereoWidth => State::StereoWidth(Ramp::new(1.0)),
                    ModuleKind::PolySample => {
                        State::PolySample(Box::new(PolySample::new(sample_rate)))
                    }
                    ModuleKind::SampleCloud => {
                        State::SampleCloud(Box::new(SampleCloud::new(sample_rate)))
                    }
                    ModuleKind::SampleScrub => State::SampleScrub(SampleScrub::new(sample_rate)),
                    ModuleKind::SamplePlayer => State::SamplePlayer(Player::default()),
                    ModuleKind::Chorus => State::Chorus(Chorus::new(sample_rate)),
                    ModuleKind::Flanger => State::Flanger(Flanger::new(sample_rate)),
                    ModuleKind::Phaser => State::Phaser(Phaser::new(sample_rate)),
                    ModuleKind::FrequencyShift => {
                        State::FrequencyShift(Box::new(FrequencyShift::new(f64::from(sample_rate))))
                    }
                    ModuleKind::PitchShift => State::PitchShift(PitchShift::new(sample_rate)),
                    ModuleKind::StereoLatencyAlign => {
                        State::StereoLatencyAlign(Box::new(StereoLatencyAlign::new()))
                    }
                    ModuleKind::SpectralFlux => State::SpectralFlux(boxed_spectral_state(|| {
                        SpectralFlux::new(f64::from(sample_rate))
                    })),
                    ModuleKind::StereoSpectralDelay => {
                        State::StereoSpectralDelay(boxed_spectral_state(|| {
                            StereoSpectralDelay::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::StereoSpectralShift => {
                        State::StereoSpectralShift(boxed_spectral_state(|| {
                            StereoSpectralShift::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::StereoSpectralHold => {
                        State::StereoSpectralHold(boxed_spectral_state(|| {
                            StereoSpectralHold::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::StereoVocoder => State::StereoVocoder(boxed_spectral_state(|| {
                        StereoVocoder::new(f64::from(sample_rate))
                    })),
                    ModuleKind::StereoSpectralMorph => {
                        State::StereoSpectralMorph(boxed_spectral_state(|| {
                            StereoSpectralMorph::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::StereoSpectralGate => {
                        State::StereoSpectralGate(boxed_spectral_state(|| {
                            StereoSpectralGate::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::StereoSpectralBand => {
                        State::StereoSpectralBand(boxed_spectral_state(|| {
                            StereoSpectralBand::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::SpectralFreeze => {
                        State::SpectralFreeze(boxed_spectral_state(|| {
                            SpectralFreeze::new(f64::from(sample_rate))
                        }))
                    }
                    ModuleKind::WowFlutter => State::WowFlutter(WowFlutter::new(sample_rate)),
                    ModuleKind::ReverseEcho => State::ReverseEcho(ReverseEcho::new(sample_rate)),
                    ModuleKind::MultiTap => State::MultiTap(MultiTap::new(sample_rate)),
                    ModuleKind::Rotary => State::Rotary(Rotary::new(sample_rate)),
                    ModuleKind::Cabinet => {
                        State::Cabinet(Box::new(Cabinet::new(f64::from(sample_rate))))
                    }
                    ModuleKind::Convolver => State::Convolver(Convolver::default()),
                    ModuleKind::Amp => State::Amp(Box::new(Amp::new(f64::from(sample_rate)))),
                    ModuleKind::Tape => State::Tape(Tape::new(f64::from(sample_rate))),
                    ModuleKind::DiodeShaper => State::Shaper(Shaper::new(ShapeMode::Diode(0.5))),
                    ModuleKind::Waveshape => State::Shaper(Shaper::new(ShapeMode::Soft)),
                    ModuleKind::Wavefold => State::Shaper(Shaper::new(ShapeMode::Fold)),
                    ModuleKind::Crusher => State::Crusher(Crusher::default()),
                    ModuleKind::RingMod => State::RingMod(RingMod::default()),
                    ModuleKind::DcBlock => State::DcBlock(DcBlock::new(sample_rate)),
                    ModuleKind::Math => State::Math(MathMode::default()),
                    ModuleKind::StereoAgc => State::StereoAgc(StereoAgc::new(sample_rate)),
                    ModuleKind::FrequencyWidth => {
                        State::FrequencyWidth(FrequencyWidth::new(sample_rate))
                    }
                    ModuleKind::StereoDcRemoval => {
                        State::StereoDcRemoval(StereoDcRemoval::new(sample_rate))
                    }
                    ModuleKind::StereoWaveshaper => {
                        State::StereoWaveshaper(Box::new(StereoWaveshaper::new(sample_rate)))
                    }
                    ModuleKind::StereoDualShelf => {
                        State::StereoDualShelf(StereoDualShelf::new(sample_rate))
                    }
                    ModuleKind::StereoPeakingEq => {
                        State::StereoPeakingEq(StereoPeakingEq::new(sample_rate))
                    }
                    ModuleKind::StereoBandNotch => {
                        State::StereoBandNotch(StereoBandNotch::new(sample_rate))
                    }
                    ModuleKind::StereoFlanger => {
                        State::StereoFlanger(StereoFlanger::new(sample_rate))
                    }
                    ModuleKind::StereoPrecedence => {
                        State::StereoPrecedence(StereoPrecedence::new(sample_rate))
                    }
                    ModuleKind::RandomWalk => State::RandomWalk(RandomWalk::new(sample_rate)),
                    ModuleKind::AhrEnvelope => State::AhrEnvelope(AhrEnvelope::new(sample_rate)),
                    ModuleKind::SequentialSwitch => {
                        State::SequentialSwitch(SequentialSwitch::new(sample_rate))
                    }
                    ModuleKind::VoltageSelector => {
                        State::VoltageSelector(VoltageSelector::new(sample_rate))
                    }
                    ModuleKind::PulseMeasurement => {
                        State::PulseMeasurement(PulseMeasurement::new(sample_rate))
                    }
                    ModuleKind::TriggerDelay => State::TriggerDelay(TriggerDelay::new(sample_rate)),
                    ModuleKind::TriggerBurst => State::TriggerBurst(TriggerBurst::new(sample_rate)),
                    ModuleKind::StereoPeakRms => {
                        State::StereoPeakRms(StereoPeakRms::new(sample_rate))
                    }
                    ModuleKind::BipolarLogic => State::BipolarLogic(BipolarLogic::default()),
                    ModuleKind::ClockMultiplier => {
                        State::ClockMultiplier(ClockMultiplier::new(sample_rate))
                    }
                    ModuleKind::RandomScaleStep => {
                        State::RandomScaleStep(RandomScaleStep::default())
                    }
                    ModuleKind::DualSampleHold => State::DualSampleHold(DualSampleHold::default()),
                    ModuleKind::StereoCrossfade => {
                        State::StereoCrossfade(StereoCrossfade::new(sample_rate))
                    }
                    ModuleKind::AsymmetricSlew => {
                        State::AsymmetricSlew(AsymmetricSlew::new(sample_rate))
                    }
                    ModuleKind::WindowComparator => {
                        State::WindowComparator(WindowComparator::default())
                    }
                    ModuleKind::StereoRmsGate => {
                        State::StereoRmsGate(StereoRmsGate::new(sample_rate))
                    }
                    ModuleKind::StereoTransientShaper => {
                        State::StereoTransientShaper(StereoTransientShaper::new(sample_rate))
                    }
                    ModuleKind::StereoTiltEq => State::StereoTiltEq(StereoTiltEq::new(sample_rate)),
                    ModuleKind::StereoFilterMorph => {
                        State::StereoFilterMorph(Box::new(StereoFilterMorph::new(sample_rate)))
                    }
                    ModuleKind::StereoPhaser => {
                        State::StereoPhaser(Box::new(StereoPhaser::new(sample_rate)))
                    }
                    ModuleKind::TunedComb => {
                        State::TunedComb(Box::new(TunedComb::new(sample_rate)))
                    }
                    ModuleKind::StereoTremoloPan => {
                        State::StereoTremoloPan(StereoTremoloPan::new(sample_rate))
                    }
                    ModuleKind::StereoChorus => {
                        State::StereoChorus(Box::new(StereoChorus::new(sample_rate)))
                    }
                    ModuleKind::CrossFeedbackDelay => {
                        State::CrossFeedbackDelay(Box::new(CrossFeedbackDelay::new(sample_rate)))
                    }
                    ModuleKind::DuckingStereoDelay => {
                        State::DuckingStereoDelay(Box::new(DuckingStereoDelay::new(sample_rate)))
                    }
                    ModuleKind::AnalyticMorph => {
                        State::AnalyticMorph(AnalyticMorph::new(sample_rate))
                    }
                    ModuleKind::QuadratureOscillator => {
                        State::QuadratureOscillator(QuadratureOscillator::new(sample_rate))
                    }
                    ModuleKind::SubharmonicDivider => {
                        State::SubharmonicDivider(SubharmonicDivider::new(sample_rate))
                    }
                    ModuleKind::StereoExciter => {
                        State::StereoExciter(Box::new(StereoExciter::new(sample_rate)))
                    }
                    ModuleKind::ModalPercussion => {
                        State::ModalPercussion(Box::new(ModalPercussion::new(sample_rate)))
                    }
                    ModuleKind::CoupledStrings => {
                        State::CoupledStrings(Box::new(CoupledStrings::new(sample_rate)))
                    }
                    ModuleKind::DrivenWaveguide => {
                        State::DrivenWaveguide(Box::new(DrivenWaveguide::new(sample_rate)))
                    }
                    ModuleKind::PluckedString => {
                        State::PluckedString(Box::new(PluckedString::new(sample_rate)))
                    }
                    ModuleKind::StereoDiffusion => {
                        State::StereoDiffusion(Box::new(StereoDiffusion::new(sample_rate)))
                    }
                    ModuleKind::DynamicEq => {
                        State::DynamicEq(Box::new(DynamicEq::new(sample_rate)))
                    }
                    ModuleKind::StereoDeEsser => {
                        State::StereoDeEsser(Box::new(StereoDeEsser::new(sample_rate)))
                    }
                    ModuleKind::StereoExpander => {
                        State::StereoExpander(StereoExpander::new(sample_rate))
                    }
                    ModuleKind::StereoCompressor => {
                        State::StereoCompressor(StereoCompressor::new(sample_rate))
                    }
                    ModuleKind::Compressor => State::Compressor(Compressor::new(sample_rate)),
                    ModuleKind::NoiseGate => State::NoiseGate(NoiseGate::new(sample_rate)),
                    ModuleKind::MultibandLimiter => {
                        State::MultibandLimiter(Box::new(MultibandLimiter::new(sample_rate)))
                    }
                    ModuleKind::Limiter => State::Limiter(Limiter::new(sample_rate)),
                    ModuleKind::Equalizer => State::Equalizer(Eq3::new(sample_rate)),
                    ModuleKind::Spring => State::Spring(Box::new(Spring::new(sample_rate))),
                    ModuleKind::Reverb => State::Reverb(Box::new(Reverb::new(sample_rate))),
                    ModuleKind::Granular => State::Granular(Box::new(Granular::new(sample_rate))),
                    ModuleKind::Transport => State::Transport,
                    ModuleKind::ClockDivision => State::Division(Division::default()),
                    ModuleKind::TransportBar => State::BarCounter(BarCounter::default()),
                    ModuleKind::EuclideanGate => State::EuclideanGate(EuclideanGate::default()),
                    ModuleKind::StepGate => State::StepGate(Box::default()),
                    ModuleKind::Cellular => State::Cellular(Cellular::default()),
                    ModuleKind::PatternSequencer => State::PatternSequencer(Box::default()),
                    ModuleKind::PitchSequence => State::PitchSequence(Box::default()),
                    ModuleKind::Arpeggiator => State::Arpeggiator(Arpeggiator::default()),
                    ModuleKind::MidiOutput => State::MidiOutput(Box::default()),
                    ModuleKind::Calibration => State::Calibration(Default::default()),
                    ModuleKind::MidiCc => State::MidiCc(MidiCc::default()),
                    ModuleKind::MidiClock => State::MidiClock(MidiClock::default()),
                    ModuleKind::MidiMono => State::MidiMono(Box::default()),
                    ModuleKind::PolySynth => {
                        State::PolySynth(Box::new(PolySynth::new(sample_rate)))
                    }
                    ModuleKind::Mixer => State::Mixer(Mixer::default()),
                    ModuleKind::MonoSplit => State::MonoSplit,
                    ModuleKind::MonoMerge => State::MonoMerge,
                    ModuleKind::MidSideEncode => State::MidSideEncode,
                    ModuleKind::MidSideDecode => State::MidSideDecode,
                    ModuleKind::Delay => State::Delay(Delay::new(sample_rate)),
                    ModuleKind::StereoDelay => {
                        State::StereoDelay([Delay::new(sample_rate), Delay::new(sample_rate)])
                    }
                };
                let sources = rack
                    .cables()
                    .filter(|c| c.destination.node == id)
                    .map(|c| {
                        (
                            usize::from(c.destination.index),
                            index[&c.source.node],
                            usize::from(c.source.index),
                            rack.cable_gain(c).unwrap_or(1.0),
                        )
                    })
                    .collect::<Vec<_>>();
                let amplitude_connected = sources.iter().any(|&(port, _, _, _)| port == 1);
                Ok(Step {
                    kind,
                    state,
                    sources,
                    amplitude_connected,
                    bypass_channels: kind.bypass_channels(),
                    bypassed: false,
                    midi_route: MidiRoute::default(),
                })
            })
            .collect::<Result<Vec<_>, RackError>>()?;
        Ok(Self {
            values: vec![0.0; steps.len()],
            secondary: vec![0.0; steps.len()],
            steps,
            index,
            rate: f64::from(sample_rate),
            transport: Transport::new(sample_rate),
            midi_events: [None; MAX_MIDI_EVENTS],
            midi_count: 0,
            automation: Box::new([]),
            automation_cursor: 0,
            monitor: 0.0,
            target: 0.0,
            meter: Meter::default(),
            processor: crate::processor::ProcessorReading::default(),
            bounded_state_bytes,
        })
    }

    /// Prepare only the fixed stereo host effect at a wider, fractional rate.
    /// No arbitrary rack can bypass the general engine's integer rate limits.
    /// This graph has no rate-dependent module storage; only the monitor
    /// smoother and internal phase clock need the actual host rate.
    pub fn compile_host_stereo(rate: f64) -> Result<Self, RackError> {
        if !rate.is_finite() || !(1_000.0..=768_000.0).contains(&rate) {
            return Err(RackError::InvalidSampleRate);
        }
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::StereoInput)?;
        let destination = rack.add(ModuleKind::StereoOutput)?;
        for index in 0..2 {
            rack.connect(Cable {
                source: crate::rack::Port {
                    node: source,
                    index,
                },
                destination: crate::rack::Port {
                    node: destination,
                    index,
                },
            })?;
        }
        let mut plan = Self::compile(&rack, 48_000)?;
        plan.rate = rate;
        plan.transport = Transport::for_host_rate(rate);
        Ok(plan)
    }

    /// Reset a pure I/O routing graph without allocating or disturbing its gain target.
    /// Stateful modules require their own reset semantics; reject them atomically.
    pub fn reset_io_state(&mut self) -> bool {
        if self
            .steps
            .iter()
            .any(|step| !matches!(step.state, State::StereoInput | State::StereoOutput))
        {
            return false;
        }
        self.values.fill(0.0);
        self.secondary.fill(0.0);
        self.transport = Transport::for_host_rate(self.rate);
        self.midi_count = 0;
        self.monitor = 0.0;
        self.meter = Meter::default();
        self.processor = crate::processor::ProcessorReading::default();
        true
    }

    /// Explicit opt-in and conservative output ceiling.
    pub fn set_monitor(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=0.2).contains(&value) {
            return false;
        }
        self.target = value;
        true
    }

    /// Linear gain from silence through +6 dB, no allocation.
    pub fn set_gain(&mut self, id: NodeId, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=2.0).contains(&value) {
            return false;
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Gain { target, .. } = &mut self.steps[i].state else {
            return false;
        };
        *target = value;
        true
    }

    /// Stable, bounded authored scalar control dispatch shared by WASM and native
    /// preparation. This is not the live smoothing policy.
    pub fn set_authored_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        match parameter {
            0 => self.set_frequency(id, value),
            1 => self.set_pulse_width(id, value),
            2 => self.set_gain(id, value),
            3 if value == 0.0 || value == 1.0 => self.set_muted(id, value == 1.0),
            4 => self.set_constant(id, value),
            5 => self.set_vca_level(id, value),
            6 => self.set_filter_cutoff(id, value),
            7 => self.set_filter_resonance(id, value),
            8..=10 => self.set_sweep_control(id, parameter, value),
            11 => self.set_stereo_width(id, value),
            12 => self.set_wave_morph(id, value),
            13 => self.set_fm_depth(id, value),
            14..=15 => self.set_phase_control(id, parameter, value),
            16 => self.set_partials(id, value),
            17..=19 | 98..=99 => self.set_shaper_control(id, parameter, value),
            20 => self.set_sub_octaves(id, value),
            21 => self.set_reset_phase(id, value),
            22..=23 => self.set_unison_control(id, parameter, value),
            24..=27 => self.set_stereo_matrix(id, parameter, value),
            28..=31 => self.set_random_control(id, parameter, value),
            32..=42 => self.set_segment_envelope(id, parameter, value),
            43..=58 => self.set_adsr_control(id, parameter, value),
            59..=63 => self.set_detector_control(id, parameter, value),
            64..=66 => self.set_cv_control(id, parameter, value),
            67..=69 => self.set_ladder_control(id, parameter, value),
            70..=82 => self.set_resonator_control(id, parameter, value),
            83 => self.set_crossover(id, value),
            84..=94 => self.set_multiband_control(id, parameter, value),
            95..=97 => self.set_transient_shaper(id, parameter, value),
            100..=104 => self.set_tape_control(id, parameter, value),
            105..=110 => self.set_amp_control(id, parameter, value),
            111 => self.set_convolution_mix(id, value),
            112..=116 => self.set_cabinet_control(id, parameter, value),
            117..=119 => self.set_rotary_control(id, parameter, value),
            120..=134 => self.set_multi_tap_control(id, parameter, value),
            135..=138 => self.set_reverse_control(id, parameter, value),
            139..=144 => self.set_wow_control(id, parameter, value),
            145..=146 => self.set_freeze_control(id, parameter, value),
            147..=149 => self.set_pitch_shift_control(id, parameter, value),
            341..=343 | 346..=347 => self.set_midi_route_control(id, parameter, value),
            344..=345 | 736..=737 => self.set_midi_tuning_control(id, parameter, value),
            348..=349 => self.set_midi_output_control(id, parameter, value),
            646..=653 => self.set_coupled_strings_control(id, parameter, value),
            641 => self.set_latency_align_control(id, parameter, value),
            639..=640 => self.set_spectral_flux_control(id, parameter, value),
            630..=638 => self.set_spectral_delay_control(id, parameter, value),
            628..=629 => self.set_spectral_shift_control(id, parameter, value),
            624..=627 => self.set_spectral_hold_control(id, parameter, value),
            617..=623 => self.set_vocoder_control(id, parameter, value),
            614..=616 => self.set_spectral_morph_control(id, parameter, value),
            609..=613 => self.set_spectral_gate_control(id, parameter, value),
            604..=608 => self.set_spectral_band_control(id, parameter, value),
            597..=603 => self.set_sample_cloud_control(id, parameter, value),
            586..=591 => self.set_sample_scrub_control(id, parameter, value),
            572..=579 => self.set_stereo_agc_control(id, parameter, value),
            568..=571 => self.set_frequency_width_control(id, parameter, value),
            564..=567 => self.set_stereo_dc_removal_control(id, parameter, value),
            559..=563 => self.set_stereo_waveshaper_control(id, parameter, value),
            554..=558 => self.set_stereo_dual_shelf_control(id, parameter, value),
            550..=553 => self.set_stereo_peaking_eq_control(id, parameter, value),
            546..=549 => self.set_stereo_band_notch_control(id, parameter, value),
            539..=545 => self.set_stereo_flanger_control(id, parameter, value),
            536..=538 => self.set_stereo_precedence_control(id, parameter, value),
            532..=535 => self.set_random_walk_control(id, parameter, value),
            526..=531 => self.set_ahr_envelope_control(id, parameter, value),
            523..=525 => self.set_sequential_switch_control(id, parameter, value),
            521..=522 => self.set_voltage_selector_control(id, parameter, value),
            519..=520 => self.set_pulse_measurement_control(id, parameter, value),
            518 => self.set_trigger_delay_control(id, parameter, value),
            515..=517 => self.set_trigger_burst_control(id, parameter, value),
            511..=514 => self.set_stereo_peak_rms_control(id, parameter, value),
            508..=510 => self.set_bipolar_logic_control(id, parameter, value),
            506..=507 => self.set_clock_multiplier_control(id, parameter, value),
            502..=505 => self.set_random_scale_step_control(id, parameter, value),
            499..=501 => self.set_dual_sample_hold_control(id, parameter, value),
            497..=498 => self.set_stereo_crossfade_control(id, parameter, value),
            494..=496 => self.set_asymmetric_slew_control(id, parameter, value),
            491..=493 => self.set_window_comparator_control(id, parameter, value),
            483..=490 => self.set_stereo_rms_gate_control(id, parameter, value),
            477..=482 => self.set_stereo_transient_shaper_control(id, parameter, value),
            474..=476 => self.set_stereo_tilt_eq_control(id, parameter, value),
            469..=473 => self.set_stereo_filter_morph_control(id, parameter, value),
            463..=468 => self.set_stereo_phaser_control(id, parameter, value),
            458..=462 => self.set_tuned_comb_control(id, parameter, value),
            452..=457 => self.set_stereo_tremolo_pan_control(id, parameter, value),
            446..=451 => self.set_stereo_chorus_control(id, parameter, value),
            438..=445 => self.set_cross_feedback_delay_control(id, parameter, value),
            428..=437 => self.set_ducking_stereo_delay_control(id, parameter, value),
            423..=427 => self.set_analytic_morph_control(id, parameter, value),
            422 => self.set_fm_offset(id, value),
            419..=421 => self.set_quadrature_control(id, parameter, value),
            415..=418 => self.set_subharmonic_divider_control(id, parameter, value),
            409..=414 => self.set_crusher_control(id, parameter, value),
            403..=408 => self.set_stereo_exciter_control(id, parameter, value),
            389..=402 => self.set_modal_percussion_control(id, parameter, value),
            383..=388 | 645 => self.set_driven_waveguide_control(id, parameter, value),
            378..=382 | 642..=644 => self.set_plucked_string_control(id, parameter, value),
            374..=377 => self.set_stereo_diffusion_control(id, parameter, value),
            367..=373 => self.set_dynamic_eq_control(id, parameter, value),
            361..=366 => self.set_stereo_deesser_control(id, parameter, value),
            354..=360 => self.set_stereo_expander_control(id, parameter, value),
            350..=353 => self.set_calibration_control(id, parameter, value),
            337..=340 => self.set_midi_cc_control(id, parameter, value),
            326..=336 => self.set_cellular_control(id, parameter, value),
            205..=325 | 700..=719 => self.set_pattern_control(id, parameter, value),
            720..=723 => self.set_clock_division_control(id, parameter, value),
            724 => self.set_bar_control(id, parameter, value),
            725..=730 => self.set_euclidean_gate_control(id, parameter, value),
            731 => self.set_mono_priority(id, value),
            732..=734 => self.set_poly_allocation_control(id, parameter, value),
            735 => self.set_mono_glide(id, value),
            581 | 592..=596 | 200..=204 => self.set_poly_sample_control(id, parameter, value),
            580 | 582..=585 | 194..=199 => self.set_sample_player_control(id, parameter, value),
            191..=193 => self.set_stereo_balance_control(id, parameter, value),
            185..=190 => self.set_noise_gate_control(id, parameter, value),
            177..=184 => self.set_multiband_limiter_control(id, parameter, value),
            171..=176 => self.set_stereo_compressor_control(id, parameter, value),
            166..=169 => self.set_spring_control(id, parameter, value),
            157..=165 | 170 => self.set_reverb_control(id, parameter, value),
            152..=156 => self.set_granular_control(id, parameter, value),
            150..=151 => self.set_frequency_shift_control(id, parameter, value),
            _ => false,
        }
    }
    pub fn set_frequency(&mut self, id: NodeId, hz: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_frequency(hz, self.rate)
    }

    pub fn set_constant(&mut self, id: NodeId, value: f64) -> bool {
        if !value.is_finite() || !(-10.0..=10.0).contains(&value) {
            return false;
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Constant(constant) = &mut self.steps[i].state else {
            return false;
        };
        constant.set_now(value);
        true
    }

    // Capture is a host action, never a serializable patch parameter or macro.
    pub fn arm_graph_recorder(&mut self, id: NodeId, frames: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::GraphRecorder(r) = &mut self.steps[i].state else {
            return false;
        };
        r.arm(frames)
    }
    pub fn stop_graph_recorder(&mut self, id: NodeId) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::GraphRecorder(r) = &mut self.steps[i].state else {
            return false;
        };
        r.stop()
    }
    pub fn clear_graph_recorder(&mut self, id: NodeId) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::GraphRecorder(r) = &mut self.steps[i].state else {
            return false;
        };
        r.clear();
        true
    }
    pub fn recorded_frames(&self, id: NodeId) -> usize {
        let Some(&i) = self.index.get(&id) else {
            return 0;
        };
        let State::GraphRecorder(r) = &self.steps[i].state else {
            return 0;
        };
        r.count()
    }
    pub fn recorded_frame(&self, id: NodeId, frame: usize) -> Option<[f32; 2]> {
        let &i = self.index.get(&id)?;
        let State::GraphRecorder(r) = &self.steps[i].state else {
            return None;
        };
        r.frame(frame)
    }

    /// Install a caller-selected buffer while rendering is stopped. The shared
    /// per-plan sample budget includes all player nodes, and rejection is atomic.
    pub fn set_sample_buffer(&mut self, id: NodeId, buffer: SampleBuffer) -> bool {
        let Some(&index) = self.index.get(&id) else {
            return false;
        };
        if matches!(self.steps[index].state, State::Convolver(_)) {
            let other = self
                .steps
                .iter()
                .enumerate()
                .filter_map(|(i, step)| match &step.state {
                    State::Convolver(c) if i != index => Some(c.taps()),
                    _ => None,
                })
                .sum::<usize>();
            let State::Convolver(c) = &mut self.steps[index].state else {
                unreachable!()
            };
            return c.load(
                &buffer,
                self.rate as u32,
                MAX_PLAN_IR_TAPS.saturating_sub(other),
            );
        }
        let other: usize = self
            .steps
            .iter()
            .enumerate()
            .filter_map(|(i, step)| match &step.state {
                State::SamplePlayer(p) if i != index => Some(p.frames()),
                State::PolySample(p) if i != index => Some(p.frames()),
                State::SampleScrub(p) if i != index => Some(p.frames()),
                State::SampleCloud(p) if i != index => Some(p.frames()),
                State::Oscillator(o) if i != index => {
                    Some(o.user_table_cycles() * crate::wavetable::LENGTH)
                }
                _ => None,
            })
            .sum();
        if other + buffer.frames() > MAX_SAMPLE_FRAMES {
            return false;
        }
        if let State::Oscillator(o) = &self.steps[index].state {
            if !o.is_wavetable() || !buffer.frames().is_multiple_of(crate::wavetable::LENGTH) {
                return false;
            }
            let other_cycles = self
                .steps
                .iter()
                .enumerate()
                .filter_map(|(i, s)| match &s.state {
                    State::Oscillator(o) if i != index => Some(o.user_table_cycles()),
                    _ => None,
                })
                .sum::<usize>();
            let cycles = buffer.frames() / crate::wavetable::LENGTH;
            let total = other_cycles + cycles;
            if cycles == 0
                || cycles > crate::wavetable::MAX_USER_CYCLES
                || total > crate::wavetable::MAX_PLAN_USER_CYCLES
                || self.bounded_state_bytes + total * crate::wavetable::BANK_BYTES
                    > MAX_BOUNDED_STATE_BYTES
            {
                return false;
            }
            let State::Oscillator(o) = &mut self.steps[index].state else {
                unreachable!()
            };
            return o.load_user_table(&buffer);
        }
        match &mut self.steps[index].state {
            State::SampleCloud(player) => {
                player.load(buffer);
                true
            }
            State::SampleScrub(player) => {
                player.load(buffer);
                true
            }
            State::SamplePlayer(player) => {
                player.load(buffer);
                true
            }
            State::PolySample(player) => {
                player.load(buffer);
                true
            }
            _ => false,
        }
    }

    /// Mid/side width: 0 mono, 1 original stereo, 2 widened.
    pub fn set_stereo_width(&mut self, id: NodeId, value: f64) -> bool {
        if !(0.0..=2.0).contains(&value) {
            return false;
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoWidth(width) = &mut self.steps[i].state else {
            return false;
        };
        width.set_now(value);
        true
    }

    pub fn set_wave_morph(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_morph(value, None)
    }

    pub fn set_fm_offset(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_fm_offset(value, None)
    }
    pub fn set_fm_depth(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_fm_depth(value, None)
    }

    pub fn set_phase_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_phase_control(parameter, value, None)
    }

    pub fn set_partials(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_partials(value, None)
    }

    pub fn set_sub_octaves(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_sub_octaves(value, None)
    }

    pub fn set_reset_phase(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_reset_phase(value)
    }

    pub fn set_unison_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_unison(parameter, value, None)
    }

    pub fn set_stereo_matrix(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoMatrix(matrix) = &mut self.steps[i].state else {
            return false;
        };
        matrix.control(parameter, value, None)
    }

    pub fn set_random_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::RandomVoltage(voltage) => voltage.control(parameter, value, None),
            State::RandomTrigger(trigger) => trigger.control(parameter, value, None),
            _ => false,
        }
    }

    pub fn set_segment_envelope(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SegmentEnvelope(envelope) = &mut self.steps[i].state else {
            return false;
        };
        envelope.control(parameter, value)
    }

    pub fn set_adsr_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::Adsr(envelope) => envelope.control(parameter, value),
            State::SegmentEnvelope(envelope) if (55..=56).contains(&parameter) => {
                envelope.control(parameter, value)
            }
            State::DualAdsr(envelopes) => match parameter {
                43..=48 | 55..=56 => envelopes[0].control(parameter, value),
                49..=54 => envelopes[1].control(parameter - 6, value),
                57..=58 => envelopes[1].control(parameter - 2, value),
                _ => false,
            },
            _ => false,
        }
    }

    pub fn set_detector_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::TransientDetector(detector) => detector.control(parameter, value),
            State::LevelDetector(detector) => detector.control(parameter, value),
            _ => false,
        }
    }

    pub fn set_cv_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::Rectifier(rectifier) if parameter == 64 => rectifier.control(value),
            State::Comparator(comparator) => comparator.control(parameter, value),
            _ => false,
        }
    }

    pub fn set_ladder_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Ladder(filter) = &mut self.steps[i].state else {
            return false;
        };
        filter.control(parameter, value, false)
    }

    pub fn set_resonator_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::ResonatorPair(pair) => pair.control(parameter, value, false),
            State::ResonatorBank(bank) => bank.control(parameter, value, false),
            State::Formant(filter) => filter.control(parameter, value, false),
            _ => false,
        }
    }

    pub fn set_crossover(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Crossover(crossover) = &mut self.steps[i].state else {
            return false;
        };
        crossover.control(value, false)
    }

    pub fn set_multiband_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Multiband(dynamics) = &mut self.steps[i].state else {
            return false;
        };
        dynamics.control(parameter, value, false)
    }

    pub fn set_transient_shaper(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::TransientShaper(shaper) = &mut self.steps[i].state else {
            return false;
        };
        shaper.control(parameter, value, false)
    }

    pub fn set_tape_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Tape(tape) = &mut self.steps[i].state else {
            return false;
        };
        tape.control(parameter, value, false)
    }

    pub fn set_amp_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Amp(amp) = &mut self.steps[i].state else {
            return false;
        };
        amp.control(parameter, value, false)
    }

    pub fn set_convolution_mix(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Convolver(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(value, None)
    }

    pub fn set_cabinet_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Cabinet(cabinet) = &mut self.steps[i].state else {
            return false;
        };
        cabinet.control(parameter, value, false)
    }

    pub fn set_rotary_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Rotary(rotary) = &mut self.steps[i].state else {
            return false;
        };
        rotary.control(parameter, value, false)
    }

    pub fn set_multi_tap_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MultiTap(delay) = &mut self.steps[i].state else {
            return false;
        };
        delay.control(parameter, value, false)
    }

    pub fn set_reverse_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::ReverseEcho(delay) = &mut self.steps[i].state else {
            return false;
        };
        delay.control(parameter, value, false)
    }

    pub fn set_wow_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::WowFlutter(delay) = &mut self.steps[i].state else {
            return false;
        };
        delay.control(parameter, value, false)
    }

    pub fn set_latency_align_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoLatencyAlign(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value)
    }
    pub fn set_spectral_flux_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SpectralFlux(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value)
    }
    pub fn set_spectral_delay_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralDelay(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_spectral_shift_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralShift(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_spectral_hold_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralHold(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_vocoder_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoVocoder(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_spectral_morph_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralMorph(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_spectral_gate_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralGate(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_spectral_band_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoSpectralBand(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_freeze_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SpectralFreeze(freeze) = &mut self.steps[i].state else {
            return false;
        };
        freeze.control(parameter, value, false)
    }

    pub fn set_pitch_shift_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PitchShift(pitch) = &mut self.steps[i].state else {
            return false;
        };
        pitch.control(parameter, value, false)
    }

    pub fn set_frequency_shift_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::FrequencyShift(shifter) = &mut self.steps[i].state else {
            return false;
        };
        shifter.control(parameter, value, false)
    }

    pub fn set_granular_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Granular(granular) = &mut self.steps[i].state else {
            return false;
        };
        granular.control(parameter, value, false)
    }

    pub fn set_reverb_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Reverb(reverb) = &mut self.steps[i].state else {
            return false;
        };
        reverb.control(parameter, value, false)
    }

    pub fn set_spring_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Spring(spring) = &mut self.steps[i].state else {
            return false;
        };
        spring.control(parameter, value, false)
    }
    pub fn set_stereo_agc_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoAgc(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_frequency_width_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::FrequencyWidth(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_dc_removal_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoDcRemoval(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_waveshaper_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoWaveshaper(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_dual_shelf_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoDualShelf(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_peaking_eq_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoPeakingEq(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_band_notch_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoBandNotch(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_flanger_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoFlanger(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_precedence_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoPrecedence(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_random_walk_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::RandomWalk(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_ahr_envelope_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::AhrEnvelope(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_sequential_switch_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SequentialSwitch(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_voltage_selector_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::VoltageSelector(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_pulse_measurement_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PulseMeasurement(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_trigger_delay_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::TriggerDelay(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_trigger_burst_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::TriggerBurst(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_stereo_peak_rms_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoPeakRms(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_bipolar_logic_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::BipolarLogic(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_clock_multiplier_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::ClockMultiplier(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_random_scale_step_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::RandomScaleStep(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_dual_sample_hold_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::DualSampleHold(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_stereo_crossfade_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoCrossfade(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_asymmetric_slew_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::AsymmetricSlew(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_window_comparator_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::WindowComparator(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_stereo_rms_gate_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoRmsGate(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_transient_shaper_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoTransientShaper(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_tilt_eq_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoTiltEq(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_filter_morph_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoFilterMorph(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_phaser_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoPhaser(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_tuned_comb_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::TunedComb(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_tremolo_pan_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoTremoloPan(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_stereo_chorus_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoChorus(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value, false)
    }
    pub fn set_cross_feedback_delay_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::CrossFeedbackDelay(d) = &mut self.steps[i].state else {
            return false;
        };
        d.control(parameter, value, false)
    }
    pub fn set_ducking_stereo_delay_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::DuckingStereoDelay(d) = &mut self.steps[i].state else {
            return false;
        };
        d.control(parameter, value)
    }
    pub fn set_analytic_morph_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::AnalyticMorph(m) = &mut self.steps[i].state else {
            return false;
        };
        m.control(parameter, value, false)
    }
    pub fn set_quadrature_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::QuadratureOscillator(q) = &mut self.steps[i].state else {
            return false;
        };
        q.control(parameter, value)
    }
    pub fn set_subharmonic_divider_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SubharmonicDivider(d) = &mut self.steps[i].state else {
            return false;
        };
        d.control(parameter, value)
    }
    pub fn set_stereo_exciter_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoExciter(e) = &mut self.steps[i].state else {
            return false;
        };
        e.control(parameter, value)
    }
    pub fn set_modal_percussion_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::ModalPercussion(m) = &mut self.steps[i].state else {
            return false;
        };
        m.control(parameter, value)
    }
    pub fn set_coupled_strings_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::CoupledStrings(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value)
    }
    pub fn set_driven_waveguide_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::DrivenWaveguide(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value)
    }
    pub fn set_plucked_string_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PluckedString(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value)
    }
    pub fn set_stereo_diffusion_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoDiffusion(d) = &mut self.steps[i].state else {
            return false;
        };
        d.control(parameter, value)
    }
    pub fn set_dynamic_eq_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::DynamicEq(eq) = &mut self.steps[i].state else {
            return false;
        };
        eq.control(parameter, value)
    }
    pub fn set_stereo_deesser_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoDeEsser(deesser) = &mut self.steps[i].state else {
            return false;
        };
        deesser.control(parameter, value)
    }
    /// Latest linked attenuation magnitude in dB, not a raw audio recording.
    pub fn deesser_reduction_db(&self, id: NodeId) -> Option<f64> {
        let step = self.steps.get(*self.index.get(&id)?)?;
        let State::StereoDeEsser(deesser) = &step.state else {
            return None;
        };
        Some(if step.bypassed {
            0.
        } else {
            deesser.reduction_db()
        })
    }
    pub fn set_stereo_expander_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoExpander(expander) = &mut self.steps[i].state else {
            return false;
        };
        expander.control(parameter, value)
    }
    pub fn set_stereo_compressor_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoCompressor(compressor) = &mut self.steps[i].state else {
            return false;
        };
        compressor.control(parameter, value, false)
    }
    pub fn set_multiband_limiter_control(
        &mut self,
        id: NodeId,
        parameter: u32,
        value: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MultibandLimiter(limiter) = &mut self.steps[i].state else {
            return false;
        };
        limiter.control(parameter, value, false)
    }
    pub fn set_noise_gate_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::NoiseGate(gate) = &mut self.steps[i].state else {
            return false;
        };
        gate.control(parameter, value, false)
    }
    pub fn set_stereo_balance_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoBalance(balance) = &mut self.steps[i].state else {
            return false;
        };
        balance.control(parameter, value, false)
    }
    pub fn set_sample_cloud_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SampleCloud(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_sample_scrub_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SampleScrub(s) = &mut self.steps[i].state else {
            return false;
        };
        s.control(parameter, value, false)
    }
    pub fn set_sample_player_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::SamplePlayer(player) = &mut self.steps[i].state else {
            return false;
        };
        player.control(parameter, value)
    }
    pub fn set_poly_sample_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySample(p) = &mut self.steps[i].state else {
            return false;
        };
        p.control(parameter, value, false)
    }
    pub fn set_pattern_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PatternSequencer(p) = &mut self.steps[i].state else {
            return false;
        };
        p.control(parameter, value)
    }
    pub fn set_cellular_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Cellular(p) = &mut self.steps[i].state else {
            return false;
        };
        p.control(parameter, value)
    }
    pub fn set_midi_cc_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiCc(cc) = &mut self.steps[i].state else {
            return false;
        };
        cc.control(parameter, value)
    }
    pub fn arm_midi_cc_learn(&mut self, id: NodeId, armed: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiCc(cc) = &mut self.steps[i].state else {
            return false;
        };
        cc.arm(armed);
        true
    }
    pub fn midi_cc_assignment(&self, id: NodeId) -> Option<[u8; 2]> {
        let &i = self.index.get(&id)?;
        let State::MidiCc(cc) = &self.steps[i].state else {
            return None;
        };
        Some(cc.assignment())
    }
    /// Live automation ramps continuous controls for 5 ms. Initial patch setup can
    /// still use the immediate setters. Gain and mute already smooth the output.
    pub fn smooth_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        if parameter == 2 {
            return self.set_gain(id, value);
        }
        if parameter == 3 {
            return (value == 0.0 || value == 1.0) && self.set_muted(id, value == 1.0);
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match (&mut self.steps[i].state, parameter) {
            (State::Oscillator(o), 0) => o.smooth_frequency(value, self.rate),
            (State::Oscillator(o), 1) => o.smooth_width(value, self.rate),
            (State::Oscillator(o), 12) => o.set_morph(value, Some(self.rate)),
            (State::StereoAgc(c), 572..=579) => c.control(parameter, value, true),
            (State::FrequencyWidth(c), 568..=571) => c.control(parameter, value, true),
            (State::StereoDcRemoval(c), 564..=567) => c.control(parameter, value, true),
            (State::StereoWaveshaper(c), 559..=563) => c.control(parameter, value, true),
            (State::StereoDualShelf(c), 554..=558) => c.control(parameter, value, true),
            (State::StereoPeakingEq(c), 550..=553) => c.control(parameter, value, true),
            (State::StereoBandNotch(c), 546..=549) => c.control(parameter, value, true),
            (State::StereoFlanger(c), 539..=545) => c.control(parameter, value, true),
            (State::StereoPrecedence(c), 536..=538) => c.control(parameter, value, true),
            (State::RandomWalk(c), 532..=535) => c.control(parameter, value, true),
            (State::VoltageSelector(c), 521..=522) => c.control(parameter, value, true),
            (State::StereoPeakRms(c), 511..=514) => c.control(parameter, value, true),
            (State::BipolarLogic(c), 508..=510) => c.control(parameter, value, true),
            (State::StereoCrossfade(c), 497..=498) => c.control(parameter, value, true),
            (State::AsymmetricSlew(c), 494..=496) => c.control(parameter, value, true),
            (State::WindowComparator(c), 491..=493) => c.control(parameter, value),
            (State::StereoRmsGate(c), 483..=490) => c.control(parameter, value, true),
            (State::StereoTransientShaper(c), 477..=482) => c.control(parameter, value, true),
            (State::StereoTiltEq(c), 474..=476) => c.control(parameter, value, true),
            (State::StereoFilterMorph(c), 469..=473) => c.control(parameter, value, true),
            (State::StereoPhaser(c), 463..=468) => c.control(parameter, value, true),
            (State::TunedComb(c), 458..=462) => c.control(parameter, value, true),
            (State::StereoTremoloPan(c), 452..=457) => c.control(parameter, value, true),
            (State::StereoChorus(c), 446..=451) => c.control(parameter, value, true),
            (State::CrossFeedbackDelay(d), 445) => d.control(parameter, value, true),
            (State::AnalyticMorph(m), 423..=427) => m.control(parameter, value, true),
            (State::Oscillator(o), 422) => o.set_fm_offset(value, Some(self.rate)),
            (State::Oscillator(o), 13) => o.set_fm_depth(value, Some(self.rate)),
            (State::Oscillator(o), 14..=15) => {
                o.set_phase_control(parameter, value, Some(self.rate))
            }
            (State::Oscillator(o), 16) => o.set_partials(value, Some(self.rate)),
            (State::Oscillator(o), 20) => o.set_sub_octaves(value, Some(self.rate)),
            (State::Oscillator(o), 21) => o.set_reset_phase(value),
            (State::Oscillator(o), 22..=23) => o.set_unison(parameter, value, Some(self.rate)),
            (State::SampleCloud(s), 597..=603) => s.control(parameter, value, true),
            (State::SampleScrub(s), 586..=591) => s.control(parameter, value, true),
            (State::PolySample(p), 201 | 203 | 204) => p.control(parameter, value, true),
            (State::StereoBalance(balance), 191..=193) => balance.control(parameter, value, true),
            (State::StereoMatrix(matrix), 24..=27) => {
                matrix.control(parameter, value, Some(self.rate))
            }
            (State::RandomVoltage(voltage), 28) => {
                voltage.control(parameter, value, Some(self.rate))
            }
            (State::RandomTrigger(trigger), 28 | 30 | 31) => {
                trigger.control(parameter, value, Some(self.rate))
            }
            (State::TransientDetector(detector), 59..=61) => detector.control(parameter, value),
            (State::LevelDetector(detector), 62..=63) => detector.control(parameter, value),
            (State::Comparator(comparator), 65..=66) => comparator.control(parameter, value),
            (State::Ladder(filter), 67..=68) => filter.control(parameter, value, true),
            (State::ResonatorPair(pair), 70..=73) => pair.control(parameter, value, true),
            (State::ResonatorBank(bank), 74..=79) => bank.control(parameter, value, true),
            (State::Formant(filter), 81..=82) => filter.control(parameter, value, true),
            (State::Crossover(crossover), 83) => crossover.control(value, true),
            (State::NoiseGate(gate), 185 | 186 | 190) => gate.control(parameter, value, true),
            (State::MultibandLimiter(limiter), 177..=178) => {
                limiter.control(parameter, value, true)
            }
            (State::Multiband(dynamics), 84 | 85 | 92) => dynamics.control(parameter, value, true),
            (State::TransientShaper(shaper), 95..=97) => shaper.control(parameter, value, true),
            (State::Tape(tape), 100..=104) => tape.control(parameter, value, true),
            (State::Amp(amp), 105..=110) => amp.control(parameter, value, true),
            (State::Convolver(c), 111) => c.control(value, Some(self.rate)),
            (State::Cabinet(cabinet), 112..=116) => cabinet.control(parameter, value, true),
            (State::Rotary(rotary), 117..=119) => rotary.control(parameter, value, true),
            (State::MultiTap(delay), 120..=129) => delay.control(parameter, value, true),
            (State::ReverseEcho(delay), 137..=138) => delay.control(parameter, value, true),
            (State::WowFlutter(delay), 139..=144) => delay.control(parameter, value, true),
            (State::StereoSpectralDelay(s), 630..=638) => s.control(parameter, value, true),
            (State::StereoSpectralShift(s), 628..=629) => s.control(parameter, value, true),
            (State::StereoSpectralHold(s), 624..=627) => s.control(parameter, value, true),
            (State::StereoVocoder(s), 617..=623) => s.control(parameter, value, true),
            (State::StereoSpectralMorph(s), 614..=616) => s.control(parameter, value, true),
            (State::StereoSpectralGate(s), 609..=613) => s.control(parameter, value, true),
            (State::StereoSpectralBand(s), 604..=608) => s.control(parameter, value, true),
            (State::SpectralFreeze(freeze), 145..=146) => freeze.control(parameter, value, true),
            (State::PitchShift(pitch), 147 | 149) => pitch.control(parameter, value, true),
            (State::Spring(spring), 166..=169) => spring.control(parameter, value, true),
            (State::Reverb(reverb), 158 | 159 | 162..=165 | 170) => {
                reverb.control(parameter, value, true)
            }
            (State::Granular(granular), 153 | 154 | 156) => {
                granular.control(parameter, value, true)
            }
            (State::FrequencyShift(shifter), 150..=151) => shifter.control(parameter, value, true),
            (State::Constant(r), 4) if (-10.0..=10.0).contains(&value) => {
                r.target(value, self.rate);
                true
            }
            (State::Vca { level }, 5) if (0.0..=2.0).contains(&value) => {
                level.target(value, self.rate);
                true
            }
            (State::Filter(f), 6) => f.smooth_cutoff(value),
            (State::Filter(f), 7) => f.smooth_resonance(value),
            (State::StereoWidth(width), 11) if (0.0..=2.0).contains(&value) => {
                width.target(value, self.rate);
                true
            }
            _ => false,
        }
    }

    /// Configure a sweep before its first frame; changes never restart a live signal.
    pub fn set_sweep_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Sweep(sweep) = &mut self.steps[i].state else {
            return false;
        };
        sweep.set(parameter, value, self.rate)
    }
    pub fn set_tempo(&mut self, bpm: f64) -> bool {
        self.transport.set_tempo(bpm)
    }
    pub fn schedule_tempo_change(&mut self, frame: u64, bpm: f64) -> bool {
        self.transport.schedule(frame, bpm)
    }
    pub fn clear_tempo_changes(&mut self) {
        self.transport.clear_scheduled();
    }
    pub fn transport_tempo(&self) -> f64 {
        self.transport.tempo()
    }
    pub fn transport_position(&self) -> TransportPosition {
        self.transport.position()
    }
    pub fn play_transport(&mut self, playing: bool) {
        self.transport.play(playing);
    }
    pub fn sync_host_beat_q31(&mut self, beat: i64) -> bool {
        self.transport.sync_q31(beat)
    }

    pub fn reset_transport(&mut self) {
        self.transport.reset();
    }

    pub fn sync_lfo(&mut self, id: NodeId, numerator: u8, denominator: u8) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Lfo(lfo) = &mut self.steps[i].state else {
            return false;
        };
        lfo.sync(numerator, denominator)
    }

    pub fn set_lfo(&mut self, id: NodeId, hz: f64, depth: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Lfo(lfo) = &mut self.steps[i].state else {
            return false;
        };
        lfo.configure(hz, depth)
    }

    pub fn set_adsr(&mut self, id: NodeId, settings: AdsrSettings) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Adsr(env) = &mut self.steps[i].state else {
            return false;
        };
        env.configure(settings)
    }

    pub fn set_trigger_duration(&mut self, id: NodeId, seconds: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Trigger(trigger) = &mut self.steps[i].state else {
            return false;
        };
        trigger.set_duration(seconds)
    }

    pub fn set_follower(&mut self, id: NodeId, attack: f64, release: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Follower(follower) = &mut self.steps[i].state else {
            return false;
        };
        follower.configure(attack, release, self.rate)
    }

    pub fn set_slew(&mut self, id: NodeId, rise: f64, fall: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Slew(slew) = &mut self.steps[i].state else {
            return false;
        };
        slew.configure(rise, fall)
    }

    pub fn set_attenuverter(&mut self, id: NodeId, scale: f64, offset: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Affine(affine) = &mut self.steps[i].state else {
            return false;
        };
        affine.configure(scale, offset)
    }

    pub fn set_quantizer(&mut self, id: NodeId, divisions: u8, root: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Quantizer(quantizer) = &mut self.steps[i].state else {
            return false;
        };
        quantizer.configure(divisions, root)
    }

    pub fn set_vca_level(&mut self, id: NodeId, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=2.0).contains(&value) {
            return false;
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Vca { level } = &mut self.steps[i].state else {
            return false;
        };
        level.set_now(value);
        true
    }

    pub fn set_filter_cutoff(&mut self, id: NodeId, hz: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Filter(filter) = &mut self.steps[i].state else {
            return false;
        };
        filter.set_cutoff(hz)
    }

    pub fn set_filter_resonance(&mut self, id: NodeId, q: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Filter(filter) = &mut self.steps[i].state else {
            return false;
        };
        filter.set_resonance(q)
    }

    pub fn set_mixer_channel(&mut self, id: NodeId, channel: usize, level: f64, pan: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Mixer(mixer) = &mut self.steps[i].state else {
            return false;
        };
        mixer.configure(channel, level, pan)
    }

    pub fn set_delay(&mut self, id: NodeId, seconds: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Delay(delay) = &mut self.steps[i].state else {
            return false;
        };
        delay.configure(seconds, mix)
    }

    pub fn set_stereo_delay(&mut self, id: NodeId, channel: usize, seconds: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StereoDelay(delays) = &mut self.steps[i].state else {
            return false;
        };
        delays
            .get_mut(channel)
            .is_some_and(|delay| delay.configure(seconds, mix))
    }

    /// Select channel zero for a mono delay, or zero/one for a stereo delay.
    pub fn set_delay_feedback(
        &mut self,
        id: NodeId,
        channel: usize,
        feedback: f64,
        damping: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::Delay(delay) if channel == 0 => delay.set_feedback(feedback, damping),
            State::StereoDelay(delays) => delays
                .get_mut(channel)
                .is_some_and(|d| d.set_feedback(feedback, damping)),
            _ => false,
        }
    }

    pub fn set_chorus(&mut self, id: NodeId, speed: f64, depth: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Chorus(chorus) = &mut self.steps[i].state else {
            return false;
        };
        chorus.configure(speed, depth, mix)
    }

    pub fn set_flanger(
        &mut self,
        id: NodeId,
        speed: f64,
        depth: f64,
        feedback: f64,
        mix: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Flanger(flanger) = &mut self.steps[i].state else {
            return false;
        };
        flanger.configure(speed, depth, feedback, mix)
    }

    pub fn set_phaser(&mut self, id: NodeId, speed: f64, depth: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Phaser(phaser) = &mut self.steps[i].state else {
            return false;
        };
        phaser.configure(speed, depth, mix)
    }

    /// Restart-only nonlinear quality/drive/mix controls; allocation is confined
    /// to patch preparation, and never called from smooth_control.
    pub fn set_shaper_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Shaper(shaper) = &mut self.steps[i].state else {
            return false;
        };
        shaper.control(parameter, value, self.rate)
    }

    pub fn set_shaper(&mut self, id: NodeId, drive: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Shaper(shaper) = &mut self.steps[i].state else {
            return false;
        };
        shaper.configure(drive, mix)
    }

    pub fn set_crusher_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Crusher(c) = &mut self.steps[i].state else {
            return false;
        };
        c.control(parameter, value)
    }
    pub fn set_crusher(&mut self, id: NodeId, bits: u8, period: u16, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Crusher(crusher) = &mut self.steps[i].state else {
            return false;
        };
        crusher.configure(bits, period, mix)
    }

    pub fn set_ring_mod(&mut self, id: NodeId, mix: f64, am: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::RingMod(ring) = &mut self.steps[i].state else {
            return false;
        };
        ring.configure(mix, am)
    }

    pub fn set_dc_cutoff(&mut self, id: NodeId, hz: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::DcBlock(filter) = &mut self.steps[i].state else {
            return false;
        };
        filter.configure(hz)
    }
    pub fn set_math(&mut self, id: NodeId, mode: MathMode) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Math(current) = &mut self.steps[i].state else {
            return false;
        };
        *current = mode;
        true
    }

    pub fn set_compressor(&mut self, id: NodeId, settings: CompressorSettings) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Compressor(c) = &mut self.steps[i].state else {
            return false;
        };
        c.configure(settings)
    }

    pub fn set_limiter(&mut self, id: NodeId, ceiling: f64, release: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Limiter(limiter) = &mut self.steps[i].state else {
            return false;
        };
        limiter.configure(ceiling, release)
    }

    pub fn set_equalizer(
        &mut self,
        id: NodeId,
        low_hz: f64,
        high_hz: f64,
        gains: [f64; 3],
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Equalizer(eq) = &mut self.steps[i].state else {
            return false;
        };
        eq.configure(low_hz, high_hz, gains)
    }

    pub fn set_reverb(&mut self, id: NodeId, decay: f64, damping: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Reverb(reverb) = &mut self.steps[i].state else {
            return false;
        };
        reverb.configure(decay, damping, mix)
    }

    pub fn set_reverb_diffusion(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Reverb(reverb) = &mut self.steps[i].state else {
            return false;
        };
        reverb.set_diffusion(value)
    }
    pub fn freeze_reverb(&mut self, id: NodeId, frozen: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Reverb(reverb) = &mut self.steps[i].state else {
            return false;
        };
        reverb.set_frozen(frozen);
        true
    }

    pub fn set_granular(&mut self, id: NodeId, seconds: f64, ratio: f64, mix: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Granular(granular) = &mut self.steps[i].state else {
            return false;
        };
        granular.configure(seconds, ratio, mix)
    }
    pub fn freeze_granular(&mut self, id: NodeId, frozen: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Granular(granular) = &mut self.steps[i].state else {
            return false;
        };
        granular.set_frozen(frozen);
        true
    }
    pub fn set_euclidean_gate_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::EuclideanGate(m) = &mut self.steps[i].state else {
            return false;
        };
        m.control(parameter, value)
    }
    pub fn set_bar_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::BarCounter(b) = &mut self.steps[i].state else {
            return false;
        };
        b.control(parameter, value)
    }
    pub fn set_clock_division_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Division(d) = &mut self.steps[i].state else {
            return false;
        };
        d.control(parameter, value)
    }
    pub fn set_clock_division(&mut self, id: NodeId, numerator: u8, denominator: u8) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Division(div) = &mut self.steps[i].state else {
            return false;
        };
        div.configure(numerator, denominator)
    }

    pub fn set_gate_pattern(&mut self, id: NodeId, length: usize, mask: u64, width: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::StepGate(sequence) = &mut self.steps[i].state else {
            return false;
        };
        sequence.configure(length, mask, width)
    }

    pub fn set_pitch_pattern(
        &mut self,
        id: NodeId,
        pitches: &[f64],
        mask: u64,
        width: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PitchSequence(sequence) = &mut self.steps[i].state else {
            return false;
        };
        sequence.configure_pitch(pitches, mask, width)
    }

    pub fn set_step_probability(&mut self, id: NodeId, step: usize, percent: u8) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => s.set_probability(step, percent),
            _ => false,
        }
    }
    pub fn set_step_order(&mut self, id: NodeId, order: StepOrder, seed: u64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => {
                s.set_order(order, seed);
                true
            }
            _ => false,
        }
    }

    pub fn set_euclidean(
        &mut self,
        id: NodeId,
        steps: usize,
        pulses: usize,
        rotation: usize,
        width: f64,
    ) -> bool {
        let Some(mask) = euclidean_mask(steps, pulses, rotation) else {
            return false;
        };
        if !self.set_gate_pattern(id, steps, mask, width) {
            return false;
        }
        self.set_step_order(id, StepOrder::Forward, 0)
    }

    pub fn set_arpeggiator(
        &mut self,
        id: NodeId,
        notes: &[f64],
        octaves: usize,
        mode: ArpMode,
        width: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Arpeggiator(arp) = &mut self.steps[i].state else {
            return false;
        };
        arp.configure(notes, octaves, mode, width)
    }

    pub fn save_pattern(&mut self, id: NodeId, slot: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => s.save(slot),
            _ => false,
        }
    }
    pub fn recall_pattern(&mut self, id: NodeId, slot: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => s.recall(slot),
            _ => false,
        }
    }
    pub fn clear_pattern(&mut self, id: NodeId, slot: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => s.clear(slot),
            _ => false,
        }
    }
    pub fn pattern_occupied(&self, id: NodeId, slot: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &self.steps[i].state {
            State::StepGate(s) | State::PitchSequence(s) => s.occupied(slot),
            _ => false,
        }
    }

    pub fn set_mono_glide(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiMono(m) = &mut self.steps[i].state else {
            return false;
        };
        m.set_glide(value)
    }
    pub fn set_mono_priority(&mut self, id: NodeId, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiMono(m) = &mut self.steps[i].state else {
            return false;
        };
        m.set_priority(value)
    }
    pub fn set_midi_channel(&mut self, id: NodeId, channel: u8) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiMono(midi) = &mut self.steps[i].state else {
            return false;
        };
        midi.set_channel(channel)
    }
    pub fn set_midi_route_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        if parameter == 343 {
            if !(0.0..=15.0).contains(&value) || value.fract() != 0. {
                return false;
            }
            return self.set_midi_channel(id, value as u8);
        }
        let step = &mut self.steps[i];
        if !matches!(
            step.state,
            State::MidiMono(_) | State::PolySynth(_) | State::MidiCc(_)
        ) {
            return false;
        }
        if matches!(parameter, 346 | 347)
            && !matches!(step.state, State::MidiMono(_) | State::PolySynth(_))
        {
            return false;
        }
        if !step.midi_route.control(parameter, value) {
            return false;
        }
        // A route change cannot leave notes held under the old destination.
        match &mut step.state {
            State::MidiMono(m) => {
                for c in 0..16 {
                    m.silence_channel(c);
                }
            }
            State::PolySynth(p) => {
                for c in 0..16 {
                    p.silence_channel(c);
                }
            }
            State::MidiCc(cc) => cc.silence(),
            _ => unreachable!(),
        }
        true
    }
    /// Stable same-frame event order; bounded and allocation-free render dispatch.
    pub fn schedule_midi_event(&mut self, id: NodeId, frame: u64, event: MidiEvent) -> bool {
        let Some(&index) = self.index.get(&id) else {
            return false;
        };
        if !event.valid()
            || frame < self.transport.position().rendered_frames
            || self.midi_count == MAX_MIDI_EVENTS
            || !matches!(
                self.steps[index].state,
                State::MidiMono(_) | State::PolySynth(_) | State::MidiCc(_)
            )
        {
            return false;
        }
        let position = self.midi_events[..self.midi_count]
            .partition_point(|e| e.is_some_and(|e| e.frame <= frame));
        self.midi_events
            .copy_within(position..self.midi_count, position + 1);
        self.midi_events[position] = Some(TimedMidi { frame, id, event });
        self.midi_count += 1;
        true
    }
    fn apply_scheduled_midi(&mut self) {
        let frame = self.transport.position().rendered_frames;
        let mut consumed = 0;
        while consumed < self.midi_count {
            let Some(event) = self.midi_events[consumed] else {
                break;
            };
            if event.frame != frame {
                break;
            }
            self.midi_event(event.id, event.event);
            consumed += 1;
        }
        if consumed > 0 {
            self.midi_events.copy_within(consumed..self.midi_count, 0);
            self.midi_count -= consumed;
        }
    }
    pub fn set_calibration_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Calibration(p) = &mut self.steps[i].state else {
            return false;
        };
        p.control(parameter, value)
    }
    pub fn set_midi_output_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiOutput(o) = &mut self.steps[i].state else {
            return false;
        };
        o.control(parameter, value)
    }
    pub fn peek_midi_output(&self, id: NodeId) -> Option<crate::midi_output::MidiOutputPacket> {
        let &i = self.index.get(&id)?;
        let State::MidiOutput(o) = &self.steps[i].state else {
            return None;
        };
        o.peek()
    }
    pub fn pop_midi_output(&mut self, id: NodeId) -> Option<crate::midi_output::MidiOutputPacket> {
        let &i = self.index.get(&id)?;
        let State::MidiOutput(o) = &mut self.steps[i].state else {
            return None;
        };
        o.pop()
    }
    pub fn midi_realtime_event(&mut self, id: NodeId, event: MidiRealtime) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::MidiClock(clock) = &mut self.steps[i].state else {
            return false;
        };
        clock.event(event);
        true
    }
    pub fn midi_event(&mut self, id: NodeId, event: MidiEvent) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        Self::dispatch_midi(&mut self.steps[i], event)
    }

    /// Explicitly route one source event to every compatible input, allowing layered ranges.
    pub fn broadcast_midi_event(&mut self, event: MidiEvent) -> usize {
        self.steps
            .iter_mut()
            .map(|step| usize::from(Self::dispatch_midi(step, event)))
            .sum()
    }
    fn dispatch_midi(step: &mut Step, event: MidiEvent) -> bool {
        let Some(event) = step.midi_route.map(event) else {
            return false;
        };
        match &mut step.state {
            State::MidiCc(cc) => cc.event(event),
            State::MidiMono(midi) => midi.event(event),
            State::PolySynth(poly) => poly.event(event),
            _ => false,
        }
    }
    /// Disconnect/failure recovery: discard pending input events for only this target,
    /// clear transient expression, and keep the authored settings for a fresh source.
    pub fn recover_midi_target(&mut self, id: NodeId) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => m.recover(),
            State::PolySynth(p) => p.recover(),
            State::MidiCc(cc) => cc.silence(),
            State::MidiClock(c) => *c = MidiClock::default(),
            State::MidiOutput(o) => o.fail_closed(self.transport.position().rendered_frames),
            _ => return false,
        }
        let mut kept = 0;
        for j in 0..self.midi_count {
            if self.midi_events[j].is_some_and(|e| e.id != id) {
                self.midi_events[kept] = self.midi_events[j];
                kept += 1;
            }
        }
        self.midi_events[kept..self.midi_count].fill(None);
        self.midi_count = kept;
        true
    }

    /// Immediate channel-specific MIDI silence for external all-notes-off/panic.
    pub fn silence_midi_channel(&mut self, id: NodeId, channel: u8) -> bool {
        if channel >= 16 {
            return false;
        }
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let Some(channel) = self.steps[i].midi_route.channel(channel) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => m.silence_channel(channel),
            State::PolySynth(p) => p.silence_channel(channel),
            _ => return false,
        }
        true
    }

    pub fn set_poly_allocation_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(p) = &mut self.steps[i].state else {
            return false;
        };
        p.allocation_control(parameter, value)
    }
    pub fn set_poly_voices(&mut self, id: NodeId, count: usize) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(poly) = &mut self.steps[i].state else {
            return false;
        };
        poly.set_count(count)
    }
    pub fn active_voices(&self, id: NodeId) -> Option<usize> {
        let &i = self.index.get(&id)?;
        let State::PolySynth(poly) = &self.steps[i].state else {
            return None;
        };
        Some(poly.active())
    }

    pub fn set_voice_modulation(
        &mut self,
        id: NodeId,
        key: NoteId,
        modulation: VoiceModulation,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(poly) = &mut self.steps[i].state else {
            return false;
        };
        poly.set_voice_modulation(key, modulation)
    }

    pub fn set_poly_behavior(
        &mut self,
        id: NodeId,
        attack: f64,
        release: f64,
        steal: bool,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(poly) = &mut self.steps[i].state else {
            return false;
        };
        poly.configure_behavior(attack, release, steal)
    }

    pub fn set_poly_expression(
        &mut self,
        id: NodeId,
        velocity_sensitivity: f64,
        pressure_depth: f64,
    ) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(poly) = &mut self.steps[i].state else {
            return false;
        };
        poly.configure_expression(velocity_sensitivity, pressure_depth)
    }

    pub fn set_midi_bend_range(&mut self, id: NodeId, channel: u8, semitones: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => m.set_bend_range(channel, semitones),
            State::PolySynth(p) => p.set_bend_range(channel, semitones),
            _ => false,
        }
    }

    pub fn set_mpe_zone(&mut self, id: NodeId, zone: MpeZone) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::PolySynth(poly) = &mut self.steps[i].state else {
            return false;
        };
        poly.set_mpe_zone(zone)
    }

    pub fn set_midi_tuning_control(&mut self, id: NodeId, parameter: u32, value: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => m.tuning_control(parameter, value),
            State::PolySynth(p) => p.tuning_control(parameter, value),
            _ => false,
        }
    }

    pub fn set_midi_key_map(&mut self, id: NodeId, text: &str) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => m.set_key_map(text),
            State::PolySynth(p) => p.set_key_map(text),
            _ => false,
        }
    }
    pub fn set_midi_tuning(&mut self, id: NodeId, tuning: Tuning) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        match &mut self.steps[i].state {
            State::MidiMono(m) => {
                m.set_tuning(tuning);
                true
            }
            State::PolySynth(p) => {
                p.set_tuning(tuning);
                true
            }
            _ => false,
        }
    }

    /// Configure a dry path before playback. Bypassed processor state is
    /// frozen; no feedback-breaking unit delay may be bypassed.
    pub fn set_bypass(&mut self, id: NodeId, bypassed: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let step = &mut self.steps[i];
        if step.bypass_channels == 0 {
            return false;
        }
        step.bypassed = bypassed;
        true
    }

    pub fn set_cable_gain(&mut self, cable: Cable, gain: f64) -> bool {
        if !gain.is_finite() || !(-2.0..=2.0).contains(&gain) {
            return false;
        }
        let (Some(&source), Some(&dest)) = (
            self.index.get(&cable.source.node),
            self.index.get(&cable.destination.node),
        ) else {
            return false;
        };
        let Some(entry) = self.steps[dest]
            .sources
            .iter_mut()
            .find(|(port, i, src, _)| {
                *port == usize::from(cable.destination.index)
                    && *i == source
                    && *src == usize::from(cable.source.index)
            })
        else {
            return false;
        };
        entry.3 = gain;
        true
    }

    pub fn set_noise_seed(&mut self, id: NodeId, seed: u64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Noise(noise) = &mut self.steps[i].state else {
            return false;
        };
        *noise = Noise::new(seed);
        true
    }

    pub fn set_pulse_width(&mut self, id: NodeId, width: f64) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Oscillator(osc) = &mut self.steps[i].state else {
            return false;
        };
        osc.set_width(width)
    }

    pub fn set_muted(&mut self, id: NodeId, value: bool) -> bool {
        let Some(&i) = self.index.get(&id) else {
            return false;
        };
        let State::Gain { muted, .. } = &mut self.steps[i].state else {
            return false;
        };
        *muted = value;
        true
    }

    /// One frame advances the graph exactly once, with independent left/right buses.
    pub fn sample_stereo(&mut self) -> [f32; 2] {
        self.sample_stereo_input([0.0; 2])
    }

    /// Advance one frame using explicitly supplied device or synthetic input.
    /// Missing/nonfinite input is silent, and each input channel is bounded.
    pub fn sample_stereo_input(&mut self, external: [f32; 2]) -> [f32; 2] {
        let external = external.map(|v| {
            if v.is_finite() {
                f64::from(v.clamp(-1.0, 1.0))
            } else {
                0.0
            }
        });
        let mut output = [0.0; 2];
        self.apply_authored_automation();
        self.apply_scheduled_midi();
        let frame = self.transport.position().rendered_frames;
        let clock = self.transport.tick();
        let bpm = self.transport.tempo();
        for (index, step) in self.steps.iter_mut().enumerate() {
            let mut inputs = [0.0; 4];
            for &(port, i, source_port, gain) in &step.sources {
                inputs[port] += gain
                    * if source_port == 0 {
                        self.values[i]
                    } else {
                        self.secondary[i]
                    };
            }
            self.secondary[index] = 0.0;
            let input = inputs[0];
            if step.bypassed {
                self.values[index] = input;
                if step.bypass_channels == 2 {
                    self.secondary[index] = inputs[1];
                }
                continue;
            }
            self.values[index] = match &mut step.state {
                State::Oscillator(osc) => {
                    let amplitude = if step.amplitude_connected {
                        inputs[1].clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    osc.set_aux(inputs[2]);
                    osc.set_fm_reset(inputs[3]);
                    osc.sample(self.rate, input) * amplitude
                }
                State::Constant(value) => value.tick(),
                State::Lfo(lfo) => lfo.sample(self.rate, bpm),
                State::PolySynth(poly) => poly.sample(),
                State::Calibration(p) => {
                    let [l, r] = p.sample(self.rate);
                    self.secondary[index] = r;
                    l
                }
                State::MidiOutput(out) => {
                    out.sample(frame, input, inputs[1]);
                    0.
                }
                State::MidiCc(cc) => {
                    let [cv, pulse] = cc.sample();
                    self.secondary[index] = pulse;
                    cv
                }
                State::MidiClock(clock) => {
                    let [pulse, phase] = clock.sample();
                    self.secondary[index] = phase;
                    pulse
                }
                State::MidiMono(midi) => {
                    let [pitch, gate] = midi.sample_glide(self.rate);
                    self.secondary[index] = gate;
                    pitch
                }
                State::Arpeggiator(arp) => {
                    let [pitch, gate] = arp.sample(input, inputs[1], self.rate);
                    self.secondary[index] = gate;
                    pitch
                }
                State::Cellular(p) => {
                    let [gate, density] = p.sample(input, inputs[1], self.rate);
                    self.secondary[index] = density;
                    gate
                }
                State::PatternSequencer(p) => {
                    let [pitch, gate] = p.sample(input, inputs[1], self.rate);
                    self.secondary[index] = gate;
                    pitch
                }
                State::PitchSequence(sequence) => {
                    let [pitch, gate] = sequence.sample_pitch(input, inputs[1], self.rate);
                    self.secondary[index] = gate;
                    pitch
                }
                State::StepGate(sequence) => {
                    let [gate, step] = sequence.sample(input, inputs[1], self.rate);
                    self.secondary[index] = step;
                    gate
                }
                State::EuclideanGate(m) => {
                    let [gate, accent] = m.sample_accent(input, inputs[1], self.rate);
                    self.secondary[index] = accent;
                    gate
                }
                State::BarCounter(b) => {
                    let [beat, bar] = b.sample(clock);
                    self.secondary[index] = bar;
                    beat
                }
                State::Division(div) => {
                    let [pulse, phase] = div.sample(clock);
                    self.secondary[index] = phase;
                    pulse
                }
                State::Transport => {
                    self.secondary[index] = f64::from(clock.position.playing);
                    f64::from(clock.beat_pulse)
                }
                State::Adsr(adsr) => adsr.sample(input, self.rate),
                State::DualAdsr(envelopes) => {
                    self.secondary[index] = envelopes[1].sample(inputs[1], self.rate);
                    envelopes[0].sample(input, self.rate)
                }
                State::Gate(edge) => {
                    edge.update(input);
                    f64::from(edge.high())
                }
                State::Trigger(trigger) => trigger.sample(input, self.rate),
                State::Follower(follower) => follower.sample(input),
                State::SampleHold(hold) => hold.sample(input, inputs[1]),
                State::Slew(slew) => slew.sample(input, self.rate),
                State::Affine(affine) => affine.sample(input),
                State::Quantizer(quantizer) => quantizer.sample(input),
                State::Vca { level } => {
                    let cv = if step.amplitude_connected {
                        inputs[1].clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    (input * cv * level.tick()).clamp(-16.0, 16.0)
                }
                State::Noise(noise) => noise.sample(),
                State::PinkNoise(noise) => noise.sample(),
                State::RandomVoltage(voltage) => voltage.sample(self.rate),
                State::RandomTrigger(trigger) => trigger.sample(self.rate),
                State::SegmentEnvelope(envelope) => envelope.sample(input, self.rate),
                State::Rectifier(rectifier) => rectifier.sample(input),
                State::Comparator(comparator) => {
                    let [high, low] = comparator.sample(input, inputs[1]);
                    self.secondary[index] = low;
                    high
                }
                State::LevelDetector(detector) => {
                    let [peak, rms] = detector.sample(input);
                    self.secondary[index] = rms;
                    peak
                }
                State::TransientDetector(detector) => {
                    let [trigger, novelty] = detector.sample(input);
                    self.secondary[index] = novelty;
                    trigger
                }
                State::Impulse(impulse) => impulse.sample(self.rate),
                State::Sweep(sweep) => sweep.sample(self.rate),
                State::Filter(filter) => filter.sample(input, inputs[1]),
                State::Ladder(filter) => filter.sample(input, inputs[1]),
                State::ResonatorBank(bank) => bank.sample(input, inputs[1]),
                State::Formant(filter) => filter.sample(input, inputs[1]),
                State::Multiband(dynamics) => dynamics.sample(input),
                State::TransientShaper(shaper) => shaper.sample(input),
                State::Crossover(crossover) => {
                    let [low, high] = crossover.sample(input, inputs[1]);
                    self.secondary[index] = high;
                    low
                }
                State::ResonatorPair(pair) => {
                    let [a, b] = pair.sample(input, inputs[1]);
                    self.secondary[index] = b;
                    a
                }
                State::Through => input,
                State::Gain {
                    current,
                    target,
                    muted,
                } => {
                    let goal = if *muted { 0.0 } else { *target };
                    *current += (goal - *current) / (self.rate * 0.005);
                    (input * *current).clamp(-16.0, 16.0)
                }
                State::UnitDelay { memory } => *memory,
                State::Mixer(mixer) => {
                    let [l, r] = mixer.sample(inputs);
                    self.secondary[index] = r;
                    l
                }
                State::Flanger(flanger) => flanger.sample(input),
                State::Phaser(phaser) => phaser.sample(input),
                State::Shaper(shaper) => shaper.sample(input),
                State::Tape(tape) => tape.sample(input),
                State::Amp(amp) => amp.sample(input),
                State::MultiTap(delay) => delay.sample(input, bpm),
                State::ReverseEcho(delay) => delay.sample(input),
                State::WowFlutter(delay) => delay.sample(input),
                State::StereoLatencyAlign(s) => {
                    let [l, r] = s.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::SpectralFlux(s) => {
                    let [flux, pulse] = s.sample(input);
                    self.secondary[index] = pulse;
                    flux
                }
                State::StereoSpectralDelay(s) => {
                    let [l, r] = s.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoSpectralShift(s) => {
                    let [l, r] = s.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoSpectralHold(s) => {
                    let [l, r] = s.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoVocoder(s) => {
                    let [l, r] = s.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoSpectralMorph(s) => {
                    let [l, r] = s.sample([input, inputs[1]], [inputs[2], inputs[3]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoSpectralGate(s) => {
                    let [l, r] = s.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoSpectralBand(s) => {
                    let [l, r] = s.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::SpectralFreeze(freeze) => freeze.sample(input, inputs[1]),
                State::FrequencyShift(shifter) => shifter.sample(input),
                State::PitchShift(pitch) => {
                    let [l, r] = pitch.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::Rotary(rotary) => {
                    let [l, r] = rotary.sample(input);
                    self.secondary[index] = r;
                    l
                }
                State::Cabinet(cabinet) => {
                    let [l, r] = cabinet.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::Convolver(convolver) => {
                    let [l, r] = convolver.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::Crusher(crusher) => crusher.sample(input),
                State::RingMod(ring) => ring.sample(input, inputs[1]),
                State::DcBlock(f) => f.sample(input),
                State::Math(mode) => mode.sample(input, inputs[1]),
                State::NoiseGate(gate) => gate.sample(input),
                State::MultibandLimiter(limiter) => limiter.sample(input),
                State::Limiter(limiter) => limiter.sample(input),
                State::Equalizer(eq) => eq.sample(input),
                State::Granular(granular) => granular.sample(input),
                State::Spring(spring) => {
                    let [l, r] = spring.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::Reverb(reverb) => {
                    let [l, r] = reverb.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoAgc(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::FrequencyWidth(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoDcRemoval(c) => {
                    let [l, r] = c.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoWaveshaper(c) => {
                    let [l, r] = c.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoDualShelf(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoPeakingEq(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoBandNotch(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoFlanger(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoPrecedence(c) => {
                    let [l, r] = c.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::RandomWalk(c) => {
                    let [value, target] = c.sample(input, inputs[1]);
                    self.secondary[index] = target;
                    value
                }
                State::AhrEnvelope(c) => {
                    let [level, active] = c.sample(input, inputs[1]);
                    self.secondary[index] = active;
                    level
                }
                State::SequentialSwitch(c) => {
                    let [signal, address] = c.sample(inputs);
                    self.secondary[index] = address;
                    signal
                }
                State::VoltageSelector(c) => {
                    let [signal, address] = c.sample(inputs);
                    self.secondary[index] = address;
                    signal
                }
                State::PulseMeasurement(c) => {
                    let [width, period] = c.sample(input, inputs[1]);
                    self.secondary[index] = period;
                    width
                }
                State::TriggerDelay(c) => {
                    let [pulse, overflow] = c.sample(input, inputs[1]);
                    self.secondary[index] = overflow;
                    pulse
                }
                State::TriggerBurst(c) => {
                    let [pulse, active] = c.sample(input, inputs[1]);
                    self.secondary[index] = active;
                    pulse
                }
                State::StereoPeakRms(c) => {
                    let [peak, rms] = c.sample(input, inputs[1]);
                    self.secondary[index] = rms;
                    peak
                }
                State::BipolarLogic(c) => {
                    let [yes, no] = c.sample(input, inputs[1]);
                    self.secondary[index] = no;
                    yes
                }
                State::ClockMultiplier(c) => {
                    let [pulse, locked] = c.sample(input, inputs[1]);
                    self.secondary[index] = locked;
                    pulse
                }
                State::RandomScaleStep(c) => {
                    let [pitch, pulse] = c.sample(input, inputs[1]);
                    self.secondary[index] = pulse;
                    pitch
                }
                State::DualSampleHold(c) => {
                    let [a, b] = c.sample(inputs);
                    self.secondary[index] = b;
                    a
                }
                State::StereoCrossfade(c) => {
                    let [l, r] = c.sample(inputs);
                    self.secondary[index] = r;
                    l
                }
                State::AsymmetricSlew(c) => c.sample(input, inputs[1]),
                State::WindowComparator(c) => {
                    let [inside, outside] = c.sample(input, inputs[1]);
                    self.secondary[index] = outside;
                    inside
                }
                State::StereoRmsGate(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoTransientShaper(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoTiltEq(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoFilterMorph(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoPhaser(c) => {
                    let [l, r] = c.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::TunedComb(c) => c.sample(input, inputs[1]),
                State::StereoTremoloPan(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2], bpm);
                    self.secondary[index] = r;
                    l
                }
                State::StereoChorus(c) => {
                    let [l, r] = c.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::CrossFeedbackDelay(d) => {
                    let [l, r] = d.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::DuckingStereoDelay(d) => {
                    let [l, r] = d.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::AnalyticMorph(m) => m.sample(input, inputs[1], inputs[2]),
                State::QuadratureOscillator(q) => {
                    let [s, c] = q.sample(input, inputs[1]);
                    self.secondary[index] = c;
                    s
                }
                State::SubharmonicDivider(d) => d.sample(input),
                State::StereoExciter(e) => {
                    let [l, r] = e.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::ModalPercussion(m) => {
                    let velocity = if step.sources.iter().any(|(port, _, _, _)| *port == 3) {
                        inputs[3]
                    } else {
                        1.
                    };
                    m.sample_velocity(input, inputs[1], inputs[2], velocity)
                }
                State::CoupledStrings(s) => {
                    let [l, r] = s.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::DrivenWaveguide(s) => s.sample(input, inputs[1], inputs[2]),
                State::PluckedString(s) => s.sample(input, inputs[1], inputs[2]),
                State::StereoDiffusion(e) => {
                    let [l, r] = e.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::DynamicEq(e) => {
                    let [l, r] = e.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoDeEsser(e) => {
                    let [l, r] = e.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoExpander(e) => {
                    let [l, r] = e.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoCompressor(c) => {
                    let [l, r] = c.sample([input, inputs[1]], inputs[2]);
                    self.secondary[index] = r;
                    l
                }
                State::Compressor(c) => c.sample(
                    input,
                    if step.amplitude_connected {
                        inputs[1]
                    } else {
                        input
                    },
                ),
                State::Chorus(chorus) => {
                    let [l, r] = chorus.sample(input);
                    self.secondary[index] = r;
                    l
                }
                State::Delay(delay) => delay.sample(input),
                State::StereoDelay(delays) => {
                    self.secondary[index] = delays[1].sample(inputs[1]);
                    delays[0].sample(input)
                }
                State::MonoSplit => {
                    self.secondary[index] = input;
                    input
                }
                State::MonoMerge => (inputs[0] + inputs[1]) * 0.5,
                State::MidSideEncode => {
                    self.secondary[index] = (inputs[0] - inputs[1]) * 0.5;
                    (inputs[0] + inputs[1]) * 0.5
                }
                State::MidSideDecode => {
                    self.secondary[index] = inputs[0] - inputs[1];
                    inputs[0] + inputs[1]
                }
                State::PolySample(p) => {
                    let velocity = if step.sources.iter().any(|(port, _, _, _)| *port == 3) {
                        inputs[3]
                    } else {
                        1.
                    };
                    let [l, r] = p.sample_with_velocity(
                        [input, inputs[1], inputs[2]],
                        step.sources.iter().any(|(port, _, _, _)| *port == 0),
                        self.rate as u32,
                        velocity,
                    );
                    self.secondary[index] = r;
                    l
                }
                State::SampleCloud(s) => {
                    let [l, r] = s.sample(
                        input,
                        inputs[1],
                        step.sources.iter().any(|(port, _, _, _)| *port == 1),
                    );
                    self.secondary[index] = r;
                    l
                }
                State::SampleScrub(s) => {
                    let [l, r] = s.sample(
                        input,
                        inputs[1],
                        step.sources.iter().any(|(port, _, _, _)| *port == 1),
                    );
                    self.secondary[index] = r;
                    l
                }
                State::SamplePlayer(player) => {
                    let [l, r] = player.sample(input, !step.sources.is_empty(), self.rate as u32);
                    self.secondary[index] = r;
                    l
                }
                State::GraphRecorder(recorder) => {
                    let [l, r] = recorder.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoBalance(balance) => {
                    let [l, r] = balance.sample([input, inputs[1]]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoMatrix(matrix) => {
                    let [l, r] = matrix.sample(input, inputs[1]);
                    self.secondary[index] = r;
                    l
                }
                State::StereoWidth(width) => {
                    let mid = (inputs[0] + inputs[1]) * 0.5;
                    let side = (inputs[0] - inputs[1]) * 0.5 * width.tick();
                    self.secondary[index] = (mid - side).clamp(-16.0, 16.0);
                    (mid + side).clamp(-16.0, 16.0)
                }
                State::StereoInput => {
                    self.secondary[index] = external[1];
                    external[0]
                }
                State::StereoOutput => {
                    output[0] += inputs[0];
                    output[1] += inputs[1];
                    0.0
                }
                State::Output => {
                    output[0] += input;
                    output[1] += input;
                    0.0
                }
            };
        }
        // Delayed inputs are captured only after all current-sample nodes run.
        for step in &mut self.steps {
            if let State::UnitDelay { memory } = &mut step.state {
                *memory = step
                    .sources
                    .iter()
                    .map(|&(_, i, port, gain)| {
                        gain * {
                            if port == 0 {
                                self.values[i]
                            } else {
                                self.secondary[i]
                            }
                        }
                    })
                    .sum::<f64>()
                    .clamp(-1.0, 1.0)
                    * 0.5;
            }
        }
        self.monitor += (self.target - self.monitor) / (self.rate * 0.005);
        self.meter.observe(output);
        output.map(|x| (x.clamp(-1.0, 1.0) * self.monitor) as f32)
    }

    /// Mono compatibility: downmix a single stereo frame, not two time samples.
    pub fn sample(&mut self) -> f32 {
        let [l, r] = self.sample_stereo();
        (l + r) * 0.5
    }

    /// Read and reset pre-monitor statistics; this never reads or stores a recording.
    pub fn take_meter(&mut self) -> MeterReading {
        self.meter.take()
    }

    pub fn graph_budget(&self) -> GraphBudget {
        let mut budget = GraphBudget {
            nodes: self.steps.len(),
            cables: 0,
            bounded_state_bytes: self.bounded_state_bytes,
            sample_frames: 0,
            ir_taps: 0,
            bypassed_nodes: 0,
            sample_rate: self.rate as u32,
        };
        for step in &self.steps {
            budget.cables += step.sources.len();
            budget.bypassed_nodes += usize::from(step.bypassed);
            match &step.state {
                State::SamplePlayer(p) => budget.sample_frames += p.frames(),
                State::PolySample(p) => budget.sample_frames += p.frames(),
                State::SampleScrub(p) => budget.sample_frames += p.frames(),
                State::SampleCloud(p) => budget.sample_frames += p.frames(),
                State::Convolver(c) => budget.ir_taps += c.taps(),
                State::Oscillator(o) => {
                    let cycles = o.user_table_cycles();
                    budget.sample_frames += cycles * crate::wavetable::LENGTH;
                    budget.bounded_state_bytes += cycles * crate::wavetable::BANK_BYTES;
                }
                _ => {}
            }
        }
        budget
    }
    pub fn processor_reading(&self) -> crate::processor::ProcessorReading {
        self.processor
    }
    /// Host block reports are bounded by the actual samples advanced by this plan.
    pub fn observe_processor_block(&mut self, frames: u32, elapsed_ns: Option<u64>) -> bool {
        let available = self
            .transport
            .position()
            .rendered_frames
            .saturating_sub(self.processor.frames);
        if u64::from(frames) > available {
            return false;
        }
        self.processor.record(frames, self.rate as u32, elapsed_ns)
    }
    /// Render a caller-owned stereo input block with sample-clock semantics.
    /// An invalid block silences its entire destination before touching the plan.
    pub fn render_stereo_input(&mut self, input: &[[f32; 2]], output: &mut [[f32; 2]]) -> bool {
        let Ok(frames) = u32::try_from(input.len()) else {
            output.fill([0.; 2]);
            return false;
        };
        if frames == 0 || input.len() != output.len() {
            output.fill([0.; 2]);
            return false;
        }
        for (frame, destination) in input.iter().zip(output) {
            *destination = self.sample_stereo_input(*frame);
        }
        self.observe_processor_block(frames, None);
        true
    }

    pub fn render_stereo(&mut self, output: &mut [[f32; 2]]) {
        output
            .iter_mut()
            .for_each(|frame| *frame = self.sample_stereo());
        if let Ok(frames) = u32::try_from(output.len()) {
            self.observe_processor_block(frames, None);
        }
    }

    pub fn render(&mut self, output: &mut [f32]) {
        output.iter_mut().for_each(|v| *v = self.sample());
        if let Ok(frames) = u32::try_from(output.len()) {
            self.observe_processor_block(frames, None);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wider_fractional_host_rates_are_fixed_route_only() {
        for rate in [f64::NAN, f64::INFINITY, 999.99, 768_001.0] {
            assert!(matches!(
                RenderPlan::compile_host_stereo(rate),
                Err(RackError::InvalidSampleRate)
            ));
        }
        assert!(matches!(
            RenderPlan::compile(&Rack::default(), 768_000),
            Err(RackError::InvalidSampleRate)
        ));
        for rate in [1_000.0, 1234.5678, 48_000.0, 768_000.0] {
            let mut plan = RenderPlan::compile_host_stereo(rate).unwrap();
            assert!(plan.set_monitor(0.2));
            plan.play_transport(true);
            let expected = (0.2 / (rate * 0.005)) as f32;
            assert_eq!(plan.sample_stereo_input([1.0, -1.0]), [expected, -expected]);
            let clock = plan.transport_position();
            assert_eq!(
                clock.phase_denominator,
                (rate * 60_000_000.0).round() as u64
            );
            assert_eq!(clock.phase_numerator, 120_000_000);
            assert!(plan.reset_io_state());
            assert_eq!(
                plan.transport_position().phase_denominator,
                clock.phase_denominator
            );
            assert_eq!(plan.sample_stereo_input([1.0, -1.0]), [expected, -expected]);
            assert_eq!(
                plan.sample_stereo_input([f32::NAN, f32::INFINITY]),
                [0.0; 2]
            );
        }
    }

    use super::*;
    use crate::rack::Port;
    use std::f64::consts::TAU;

    fn connect(rack: &mut Rack, a: NodeId, b: NodeId) {
        rack.connect(Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: 0 },
        })
        .unwrap();
    }

    #[test]
    fn executes_in_signal_order_not_insert_order() {
        let mut rack = Rack::default();
        let out = rack.add(ModuleKind::Output).unwrap();
        let pass = rack.add(ModuleKind::Through).unwrap();
        let sine = rack.add(ModuleKind::Sine).unwrap();
        connect(&mut rack, sine, pass);
        connect(&mut rack, pass, out);
        assert!(matches!(
            RenderPlan::compile(&rack, 0),
            Err(RackError::InvalidSampleRate)
        ));
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert_eq!(plan.sample(), 0.0);
        assert!(!plan.set_monitor(f64::NAN));
        assert!(plan.set_monitor(0.2));
        let mut twin = plan.clone();
        let mut a = [0.0; 1024];
        let mut b = [0.0; 1024];
        plan.render(&mut a);
        for block in b.chunks_mut(99) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!((a[0] - ((220.0 / 48000.0 * TAU).sin() * 0.2 / 240.0) as f32).abs() < 1e-8);
        assert!(a.iter().any(|v| v.abs() > 0.15));
        assert!(a.iter().all(|v| v.abs() <= 0.2 && v.is_finite()));
    }

    #[test]
    fn sources_sum_before_monitor_and_clip_only_at_output() {
        let mut rack = Rack::default();
        let first = rack.add(ModuleKind::Sine).unwrap();
        let second = rack.add(ModuleKind::Sine).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, first, out);
        connect(&mut rack, second, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.1);
        assert_eq!(plan.sample(), 0.0);
        let expected =
            2.0 * (220.0 / 48000.0 * TAU).sin() * (0.1 / 240.0 + (0.1 - 0.1 / 240.0) / 240.0);
        assert!((f64::from(plan.sample()) - expected).abs() < 1e-9);
        assert!((0..2048).all(|_| plan.sample().abs() <= 0.1));
    }

    #[test]
    fn gain_muting_is_smoothed_and_preserves_control() {
        let mut rack = Rack::default();
        let sine = rack.add(ModuleKind::Sine).unwrap();
        let gain = rack.add(ModuleKind::Gain).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, sine, gain);
        connect(&mut rack, gain, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.2);
        assert!(!plan.set_gain(gain, f64::INFINITY));
        assert!(!plan.set_gain(gain, 2.1));
        assert!(!plan.set_gain(out, 0.5));
        assert!(!plan.set_muted(out, true));
        assert!(plan.set_gain(gain, 0.25));
        let mut buf = [0.0; 4096];
        plan.render(&mut buf);
        let peak = buf[3800..].iter().map(|v| v.abs()).fold(0.0, f32::max);
        assert!((peak - 0.05).abs() < 0.0001);
        assert!(plan.set_muted(gain, true));
        plan.render(&mut buf);
        assert!(buf[3800..].iter().all(|v| v.abs() < 0.0001));
        assert!(plan.set_muted(gain, false));
        plan.render(&mut buf);
        let peak = buf[3800..].iter().map(|v| v.abs()).fold(0.0, f32::max);
        assert!((peak - 0.05).abs() < 0.0001);
    }

    #[test]
    fn explicit_feedback_delay_has_real_sample_latency_and_bounded_memory() {
        let mut rack = Rack::default();
        let out = rack.add(ModuleKind::Output).unwrap();
        let d = rack.add(ModuleKind::UnitDelay).unwrap();
        let source = rack.add(ModuleKind::Sine).unwrap();
        connect(&mut rack, source, d);
        connect(&mut rack, d, d);
        connect(&mut rack, d, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.2);
        assert_eq!(plan.sample(), 0.0); // first oscillator sample is zero
        assert_eq!(plan.sample(), 0.0); // delay memory still zero
        let expected =
            (220.0 / 48000.0 * TAU).sin() * 0.5 * 0.2 * (1.0 - (1.0 - 1.0 / 240.0_f64).powi(3));
        assert!((f64::from(plan.sample()) - expected).abs() < 1e-9);
        let mut twin = plan.clone();
        let mut a = [0.0; 4096];
        let mut b = [0.0; 4096];
        plan.render(&mut a);
        for block in b.chunks_mut(71) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().all(|v| v.is_finite() && v.abs() <= 0.1));
        assert!(a.iter().any(|v| v.abs() > 0.01));
    }

    #[test]
    fn saw_can_be_routed_to_monitor() {
        let mut rack = Rack::default();
        let src = rack.add(ModuleKind::Saw).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, src, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.2);
        let mut buf = [0.0; 2048];
        plan.render(&mut buf);
        assert!(buf.iter().any(|v| *v > 0.15));
        assert!(buf.iter().any(|v| *v < -0.15));
        assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 0.2));
    }

    #[test]
    fn noise_matches_after_same_seed_and_sample_partition() {
        let mut rack = Rack::default();
        let n = rack.add(ModuleKind::Noise).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, n, out);
        let mut a = RenderPlan::compile(&rack, 48000).unwrap();
        let mut b = a.clone();
        a.set_monitor(0.1);
        b.set_monitor(0.1);
        assert!(a.set_noise_seed(n, 42));
        assert!(b.set_noise_seed(n, 42));
        assert!(!a.set_noise_seed(out, 5));
        let mut x = [0.0; 1024];
        let mut y = [0.0; 1024];
        a.render(&mut x);
        for block in y.chunks_mut(91) {
            b.render(block);
        }
        assert_eq!(x, y);
        assert!(x.iter().any(|&v| v.abs() > 0.08));
        assert!(x.iter().all(|&v| v.is_finite() && v.abs() <= 0.1));
    }

    #[test]
    fn frequency_cv_is_exponential_and_bounded() {
        let mut rack = Rack::default();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, cv, osc);
        connect(&mut rack, osc, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_frequency(osc, 440.0));
        assert!(!plan.set_frequency(osc, 22000.0));
        assert!(!plan.set_frequency(cv, 440.0));
        assert!(!plan.set_constant(cv, 11.0));
        assert!(plan.set_constant(cv, 1.0));
        plan.set_monitor(0.2);
        assert_eq!(plan.sample(), 0.0);
        plan.sample();
        assert!((plan.values[plan.index[&osc]] - (880.0 / 48000.0 * TAU).sin()).abs() < 1e-12);
        assert!(plan.set_constant(cv, 10.0));
        assert!((0..2000).all(|_| plan.sample().is_finite()));
    }

    #[test]
    fn amplitude_cv_is_separate_from_pitch_and_unconnected_is_unity() {
        let mut rack = Rack::default();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, osc, out);
        let dry = rack.clone();
        rack.connect(Cable {
            source: Port { node: cv, index: 0 },
            destination: Port {
                node: osc,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let mut reference = RenderPlan::compile(&dry, 48000).unwrap();
        plan.set_constant(cv, 0.25);
        plan.set_monitor(0.2);
        reference.set_monitor(0.2);
        for _ in 0..2048 {
            assert!((plan.sample() - reference.sample() * 0.25).abs() < 1e-7);
        }
        plan.set_constant(cv, -2.0);
        assert!((0..128).all(|_| plan.sample() == 0.0));
        plan.set_constant(cv, 8.0);
        for _ in 0..128 {
            reference.sample();
        }
        for _ in 0..128 {
            assert!((plan.sample() - reference.sample()).abs() < 1e-7);
        }
    }

    #[test]
    fn lfo_can_modulate_amplitude_with_sample_clock() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Lfo).unwrap();
        let oscillator = rack.add(ModuleKind::Sine).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        rack.connect(Cable {
            source: Port { node: cv, index: 0 },
            destination: Port {
                node: oscillator,
                index: 1,
            },
        })
        .unwrap();
        connect(&mut rack, oscillator, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_lfo(cv, 2.0, 0.5));
        assert!(!plan.set_lfo(oscillator, 2.0, 0.5));
        plan.set_monitor(0.2);
        for _ in 0..2000 {
            plan.sample();
        }
        assert!((0..1999).all(|_| plan.sample().abs() < 1e-6));
        assert!((0..2000).any(|_| plan.sample().abs() > 0.08));
    }

    #[test]
    fn shared_tempo_controls_synced_lfo_without_block_dependence() {
        let mut rack = Rack::default();
        let lfo = rack.add(ModuleKind::Lfo).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, lfo, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(!plan.set_tempo(19.0));
        assert!(!plan.set_tempo(f64::NAN));
        assert!(plan.set_tempo(90.0));
        assert!(!plan.sync_lfo(out, 1, 1));
        assert!(plan.sync_lfo(lfo, 3, 4)); // 2 Hz
        for _ in 0..1000 {
            plan.sample();
        }
        plan.sample();
        assert!((plan.values[plan.index[&lfo]] - 1.0).abs() < 1e-10);
        plan.set_monitor(0.2);
        let mut twin = plan.clone();
        let mut a = [0.0; 2048];
        let mut b = [0.0; 2048];
        plan.render(&mut a);
        for block in b.chunks_mut(93) {
            twin.render(block);
        }
        assert_eq!(a, b);
    }

    #[test]
    fn envelope_routes_gate_to_amplitude() {
        let mut rack = Rack::default();
        let gate = rack.add(ModuleKind::Constant).unwrap();
        let env = rack.add(ModuleKind::Adsr).unwrap();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, gate, env);
        rack.connect(Cable {
            source: Port {
                node: env,
                index: 0,
            },
            destination: Port {
                node: osc,
                index: 1,
            },
        })
        .unwrap();
        connect(&mut rack, osc, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.set_monitor(0.2);
        assert!(plan.set_adsr(
            env,
            AdsrSettings {
                attack: 0.0,
                decay: 0.0,
                sustain: 0.5,
                release: 0.0
            }
        ));
        assert!(!plan.set_adsr(out, AdsrSettings::default()));
        assert!((0..128).all(|_| plan.sample() == 0.0));
        plan.set_constant(gate, 1.0);
        assert!((0..1024).any(|_| plan.sample().abs() > 0.08));
        plan.set_constant(gate, 0.0);
        assert!((0..128).all(|_| plan.sample() == 0.0));
    }

    #[test]
    fn routed_gate_drives_single_trigger_on_rising_edge() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let gate = rack.add(ModuleKind::Gate).unwrap();
        let trigger = rack.add(ModuleKind::Trigger).unwrap();
        connect(&mut rack, cv, gate);
        connect(&mut rack, gate, trigger);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_trigger_duration(trigger, 0.00025));
        assert!(!plan.set_trigger_duration(gate, 0.00025));
        plan.set_constant(cv, 1.0);
        for expected in [1.0, 1.0, 0.0, 0.0] {
            plan.sample();
            assert_eq!(plan.values[plan.index[&trigger]], expected);
        }
        plan.set_constant(cv, 0.0);
        plan.sample();
        plan.set_constant(cv, 1.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&trigger]], 1.0);
    }

    #[test]
    fn follower_can_route_rectified_audio_as_control() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let follower = rack.add(ModuleKind::Follower).unwrap();
        connect(&mut rack, cv, follower);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_follower(follower, 0.0, 0.0));
        assert!(!plan.set_follower(cv, 0.0, 0.0));
        plan.set_constant(cv, -0.75);
        plan.sample();
        assert_eq!(plan.values[plan.index[&follower]], 0.75);
        plan.set_constant(cv, 0.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&follower]], 0.0);
    }

    #[test]
    fn sample_hold_has_distinct_data_and_clock_ports() {
        let mut rack = Rack::default();
        let value = rack.add(ModuleKind::Constant).unwrap();
        let clock = rack.add(ModuleKind::Constant).unwrap();
        let hold = rack.add(ModuleKind::SampleHold).unwrap();
        connect(&mut rack, value, hold);
        rack.connect(Cable {
            source: Port {
                node: clock,
                index: 0,
            },
            destination: Port {
                node: hold,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        for (v, t, want) in [
            (2.0, 0.0, 0.0),
            (2.0, 1.0, 2.0),
            (5.0, 1.0, 2.0),
            (5.0, 0.0, 2.0),
            (5.0, 1.0, 5.0),
        ] {
            plan.set_constant(value, v);
            plan.set_constant(clock, t);
            plan.sample();
            assert_eq!(plan.values[plan.index[&hold]], want);
        }
    }

    #[test]
    fn routed_slew_has_rate_independent_ramp_duration() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let slew = rack.add(ModuleKind::Slew).unwrap();
        connect(&mut rack, cv, slew);
        for rate in [8000, 48000] {
            let mut plan = RenderPlan::compile(&rack, rate).unwrap();
            assert!(plan.set_slew(slew, 2.0, 4.0));
            plan.set_constant(cv, 1.0);
            for _ in 0..rate / 4 {
                plan.sample();
            }
            assert!((plan.values[plan.index[&slew]] - 0.5).abs() < 1e-10);
        }
    }

    #[test]
    fn attenuverter_remaps_bipolar_control() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let affine = rack.add(ModuleKind::Attenuverter).unwrap();
        connect(&mut rack, cv, affine);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_attenuverter(affine, -0.5, 0.5));
        for (v, want) in [(-1.0, 1.0), (0.0, 0.5), (1.0, 0.0)] {
            plan.set_constant(cv, v);
            plan.sample();
            assert_eq!(plan.values[plan.index[&affine]], want);
        }
    }

    #[test]
    fn quantizer_outputs_octave_units_for_oscillator_cv() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let quant = rack.add(ModuleKind::Quantizer).unwrap();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        connect(&mut rack, cv, quant);
        connect(&mut rack, quant, osc);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_quantizer(quant, 12, 0.0));
        plan.set_constant(cv, 0.98);
        plan.sample();
        assert_eq!(plan.values[plan.index[&quant]], 1.0);
        plan.sample();
        assert!((plan.values[plan.index[&osc]] - (440.0 / 48000.0 * TAU).sin()).abs() < 1e-12);
    }

    #[test]
    fn vca_modulates_existing_signal_without_changing_source() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let vca = rack.add(ModuleKind::Vca).unwrap();
        connect(&mut rack, source, vca);
        let unpatched = rack.clone();
        rack.connect(Cable {
            source: Port { node: cv, index: 0 },
            destination: Port {
                node: vca,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_vca_level(vca, 2.0));
        assert!(!plan.set_vca_level(vca, 2.1));
        assert!(!plan.set_vca_level(source, 1.0));
        plan.set_constant(source, -0.5);
        for (control, want) in [(-1.0, 0.0), (0.25, -0.25), (1.0, -1.0), (2.0, -1.0)] {
            plan.set_constant(cv, control);
            plan.sample();
            assert_eq!(plan.values[plan.index[&vca]], want);
            assert_eq!(plan.values[plan.index[&source]], -0.5);
        }
        let mut dry = RenderPlan::compile(&unpatched, 48000).unwrap();
        dry.set_constant(source, 0.5);
        dry.sample();
        assert_eq!(dry.values[dry.index[&vca]], 0.5);
    }

    #[test]
    fn lowpass_routes_and_settles_in_graph() {
        let mut rack = Rack::default();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let filter = rack.add(ModuleKind::LowPass).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, cv, filter);
        connect(&mut rack, filter, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_filter_cutoff(filter, 1200.0));
        assert!(!plan.set_filter_cutoff(cv, 1200.0));
        plan.set_constant(cv, 0.5);
        plan.set_monitor(0.2);
        assert!(plan.sample() < 0.001);
        for _ in 0..8192 {
            plan.sample();
        }
        assert!((plan.sample() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn high_and_bandpass_remove_dc_after_settling() {
        for kind in [ModuleKind::HighPass, ModuleKind::BandPass] {
            let mut rack = Rack::default();
            let source = rack.add(ModuleKind::Constant).unwrap();
            let filter = rack.add(kind).unwrap();
            connect(&mut rack, source, filter);
            let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
            plan.set_constant(source, 1.0);
            plan.sample();
            assert!(plan.values[plan.index[&filter]].abs() > 0.01);
            for _ in 0..8192 {
                plan.sample();
            }
            assert!(plan.values[plan.index[&filter]].abs() < 1e-10);
        }
    }

    #[test]
    fn patch_cutoff_cv_is_independent_of_audio_input() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Sine).unwrap();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let filter = rack.add(ModuleKind::LowPass).unwrap();
        connect(&mut rack, source, filter);
        rack.connect(Cable {
            source: Port { node: cv, index: 0 },
            destination: Port {
                node: filter,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let mut reference = plan.clone();
        plan.set_frequency(source, 1000.0);
        reference.set_frequency(source, 1000.0);
        assert!(plan.set_filter_resonance(filter, 0.8));
        assert!(reference.set_filter_resonance(filter, 0.8));
        plan.set_constant(cv, 1.0);
        reference.set_filter_cutoff(filter, 2000.0);
        for _ in 0..1000 {
            plan.sample();
            reference.sample();
            assert_eq!(
                plan.values[plan.index[&filter]],
                reference.values[reference.index[&filter]]
            );
        }
    }

    #[test]
    fn stereo_monitor_keeps_channels_separate_and_partitions_invariant() {
        let mut rack = Rack::default();
        let l = rack.add(ModuleKind::Constant).unwrap();
        let r = rack.add(ModuleKind::Constant).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, l, out);
        rack.connect(Cable {
            source: Port { node: r, index: 0 },
            destination: Port {
                node: out,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let mut empty = plan.clone();
        assert_eq!(empty.sample_stereo(), [0.0; 2]);
        plan.set_constant(l, 0.25);
        plan.set_constant(r, -0.75);
        plan.set_monitor(0.2);
        let mut twin = plan.clone();
        let mut a = [[0.0; 2]; 4096];
        let mut b = [[0.0; 2]; 4096];
        plan.render_stereo(&mut a);
        for block in b.chunks_mut(73) {
            twin.render_stereo(block);
        }
        assert_eq!(a, b);
        assert!((a[4095][0] - 0.05).abs() < 1e-6);
        assert!((a[4095][1] + 0.15).abs() < 1e-6);
        let [l, r] = plan.sample_stereo();
        assert!((twin.sample() - (l + r) * 0.5).abs() < 1e-8);
    }

    #[test]
    fn mixer_outputs_have_independently_addressable_ports() {
        let mut rack = Rack::default();
        let l = rack.add(ModuleKind::Constant).unwrap();
        let r = rack.add(ModuleKind::Constant).unwrap();
        let mixer = rack.add(ModuleKind::Mixer).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, l, mixer);
        rack.connect(Cable {
            source: Port { node: r, index: 0 },
            destination: Port {
                node: mixer,
                index: 3,
            },
        })
        .unwrap();
        connect(&mut rack, mixer, out);
        rack.connect(Cable {
            source: Port {
                node: mixer,
                index: 1,
            },
            destination: Port {
                node: out,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_mixer_channel(mixer, 0, 1.0, -1.0));
        assert!(plan.set_mixer_channel(mixer, 3, 0.5, 1.0));
        assert!(!plan.set_mixer_channel(out, 0, 1.0, 0.0));
        plan.set_constant(l, 0.25);
        plan.set_constant(r, -0.5);
        plan.set_monitor(0.2);
        let mut frames = [[0.0; 2]; 4096];
        plan.render_stereo(&mut frames);
        assert!((frames[4095][0] - 0.05).abs() < 1e-6);
        assert!((frames[4095][1] + 0.05).abs() < 1e-6);
    }

    #[test]
    fn split_and_merge_restore_mono_and_mid_side_round_trips() {
        let mut rack = Rack::default();
        let l = rack.add(ModuleKind::Constant).unwrap();
        let r = rack.add(ModuleKind::Constant).unwrap();
        let enc = rack.add(ModuleKind::MidSideEncode).unwrap();
        let dec = rack.add(ModuleKind::MidSideDecode).unwrap();
        let merge = rack.add(ModuleKind::MonoMerge).unwrap();
        let split = rack.add(ModuleKind::MonoSplit).unwrap();
        connect(&mut rack, l, enc);
        rack.connect(Cable {
            source: Port { node: r, index: 0 },
            destination: Port {
                node: enc,
                index: 1,
            },
        })
        .unwrap();
        for (src, dst) in [(enc, dec), (dec, merge)] {
            for port in [0, 1] {
                rack.connect(Cable {
                    source: Port {
                        node: src,
                        index: port,
                    },
                    destination: Port {
                        node: dst,
                        index: port,
                    },
                })
                .unwrap();
            }
        }
        connect(&mut rack, merge, split);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        for (a, b) in [(0.5, -0.25), (0.25, 0.25), (-0.75, 0.75)] {
            plan.set_constant(l, a);
            plan.set_constant(r, b);
            plan.sample();
            assert_eq!(plan.values[plan.index[&dec]], a);
            assert_eq!(plan.secondary[plan.index[&dec]], b);
            let mid = (a + b) * 0.5;
            assert_eq!(plan.values[plan.index[&split]], mid);
            assert_eq!(plan.secondary[plan.index[&split]], mid);
        }
    }

    #[test]
    fn delayed_route_can_read_secondary_output() {
        let mut rack = Rack::default();
        let input = rack.add(ModuleKind::Constant).unwrap();
        let split = rack.add(ModuleKind::MonoSplit).unwrap();
        let delay = rack.add(ModuleKind::UnitDelay).unwrap();
        connect(&mut rack, input, split);
        rack.connect(Cable {
            source: Port {
                node: split,
                index: 1,
            },
            destination: Port {
                node: delay,
                index: 0,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_constant(input, 0.5);
        plan.sample();
        assert_eq!(plan.values[plan.index[&delay]], 0.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&delay]], 0.25);
    }

    #[test]
    fn clipping_warning_is_independent_of_monitor_volume() {
        let mut rack = Rack::default();
        let l = rack.add(ModuleKind::Constant).unwrap();
        let r = rack.add(ModuleKind::Constant).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, l, out);
        rack.connect(Cable {
            source: Port { node: r, index: 0 },
            destination: Port {
                node: out,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_constant(l, 2.0);
        plan.set_constant(r, 0.5);
        for _ in 0..128 {
            assert_eq!(plan.sample_stereo(), [0.0; 2]);
        }
        let m = plan.take_meter();
        assert_eq!(m.frames, 128);
        assert_eq!(m.peak, [2.0, 0.5]);
        assert_eq!(m.rms, [2.0, 0.5]);
        assert_eq!(m.clipped, [128, 0]);
        assert_eq!(plan.take_meter(), MeterReading::default());
        plan.set_monitor(0.2);
        let mut frames = [[0.0; 2]; 1024];
        plan.render_stereo(&mut frames);
        assert!(frames.iter().flatten().all(|v| v.abs() <= 0.2));
        assert_eq!(plan.take_meter().clipped, [1024, 0]);
    }

    #[test]
    fn graph_delay_interpolates_impulse_and_rejects_excess_memory() {
        let mut rack = Rack::default();
        let src = rack.add(ModuleKind::Constant).unwrap();
        let d = rack.add(ModuleKind::Delay).unwrap();
        connect(&mut rack, src, d);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_delay(d, 2.5 / 8000.0, 1.0));
        plan.set_constant(src, 1.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&d]], 0.0);
        plan.set_constant(src, 0.0);
        for want in [0.0, 0.5, 0.5, 0.0] {
            plan.sample();
            assert_eq!(plan.values[plan.index[&d]], want);
        }
        for _ in 0..32 {
            rack.add(ModuleKind::Delay).unwrap();
        }
        assert!(matches!(
            RenderPlan::compile(&rack, 384000),
            Err(RackError::ResourceLimit)
        ));
    }

    #[test]
    fn stereo_delay_separates_channels_and_counts_both_buffers() {
        let mut rack = Rack::default();
        let l = rack.add(ModuleKind::Constant).unwrap();
        let r = rack.add(ModuleKind::Constant).unwrap();
        let d = rack.add(ModuleKind::StereoDelay).unwrap();
        connect(&mut rack, l, d);
        rack.connect(Cable {
            source: Port { node: r, index: 0 },
            destination: Port { node: d, index: 1 },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_stereo_delay(d, 0, 2.0 / 8000.0, 1.0));
        assert!(plan.set_stereo_delay(d, 1, 3.0 / 8000.0, 1.0));
        assert!(!plan.set_stereo_delay(d, 2, 0.1, 1.0));
        plan.set_constant(l, 1.0);
        plan.set_constant(r, 0.5);
        plan.sample();
        plan.set_constant(l, 0.0);
        plan.set_constant(r, 0.0);
        for want in [[0.0, 0.0], [1.0, 0.0], [0.0, 0.5], [0.0, 0.0]] {
            plan.sample();
            let i = plan.index[&d];
            assert_eq!([plan.values[i], plan.secondary[i]], want);
        }
        for _ in 0..5 {
            rack.add(ModuleKind::StereoDelay).unwrap();
        }
        assert!(matches!(
            RenderPlan::compile(&rack, 384000),
            Err(RackError::ResourceLimit)
        ));
    }

    #[test]
    fn feedback_delay_repeats_in_graph_with_negative_feedback() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let delay = rack.add(ModuleKind::Delay).unwrap();
        connect(&mut rack, source, delay);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.set_delay(delay, 1.0 / 8000.0, 1.0);
        assert!(plan.set_delay_feedback(delay, 0, -0.5, 0.0));
        assert!(!plan.set_delay_feedback(delay, 1, 0.5, 0.0));
        plan.set_constant(source, 1.0);
        plan.sample();
        plan.set_constant(source, 0.0);
        for want in [1.0, -0.5, 0.25, -0.125] {
            plan.sample();
            assert_eq!(plan.values[plan.index[&delay]], want);
        }
    }

    #[test]
    fn chorus_graph_routes_two_modulated_taps_and_replays() {
        let mut rack = Rack::default();
        let sine = rack.add(ModuleKind::Sine).unwrap();
        let chorus = rack.add(ModuleKind::Chorus).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, sine, chorus);
        connect(&mut rack, chorus, out);
        rack.connect(Cable {
            source: Port {
                node: chorus,
                index: 1,
            },
            destination: Port {
                node: out,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_chorus(chorus, 2.0, 0.006, 0.8));
        plan.set_monitor(0.2);
        let mut twin = plan.clone();
        let mut a = [[0.0; 2]; 4096];
        let mut b = [[0.0; 2]; 4096];
        plan.render_stereo(&mut a);
        for block in b.chunks_mut(83) {
            twin.render_stereo(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().any(|[l, r]| (l - r).abs() > 0.03));
    }

    #[test]
    fn flanger_mixed_graph_impulse_has_short_delayed_echo() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let f = rack.add(ModuleKind::Flanger).unwrap();
        connect(&mut rack, source, f);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_flanger(f, 1.0, 0.0, 0.0, 0.5));
        plan.set_constant(source, 1.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&f]], 0.5);
        plan.set_constant(source, 0.0);
        for i in 1..24 {
            plan.sample();
            assert_eq!(plan.values[plan.index[&f]], if i == 16 { 0.5 } else { 0.0 });
        }
    }

    #[test]
    fn phaser_graph_dry_mode_is_exact_and_wet_mode_changes_signal() {
        let mut rack = Rack::default();
        let s = rack.add(ModuleKind::Sine).unwrap();
        let p = rack.add(ModuleKind::Phaser).unwrap();
        connect(&mut rack, s, p);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_phaser(p, 1.0, 0.5, 0.0));
        for _ in 0..512 {
            plan.sample();
            assert_eq!(plan.values[plan.index[&s]], plan.values[plan.index[&p]]);
        }
        assert!(plan.set_phaser(p, 1.0, 0.5, 1.0));
        assert!((0..512).any(|_| {
            plan.sample();
            (plan.values[plan.index[&s]] - plan.values[plan.index[&p]]).abs() > 0.1
        }));
    }

    #[test]
    fn shapers_have_distinct_transfer_functions_in_graph() {
        let mut rack = Rack::default();
        let s = rack.add(ModuleKind::Constant).unwrap();
        let a = rack.add(ModuleKind::Waveshape).unwrap();
        let b = rack.add(ModuleKind::Wavefold).unwrap();
        connect(&mut rack, s, a);
        connect(&mut rack, s, b);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_shaper(a, 3.0, 1.0));
        assert!(plan.set_shaper(b, 3.0, 1.0));
        plan.set_constant(s, 0.5);
        plan.sample();
        assert_eq!(plan.values[plan.index[&b]], 0.5);
        assert!((plan.values[plan.index[&a]] - 1.5_f64.tanh()).abs() < 1e-12);
    }

    #[test]
    fn crusher_plan_holds_quantized_level_across_render_partitions() {
        let mut rack = Rack::default();
        let sine = rack.add(ModuleKind::Sine).unwrap();
        let c = rack.add(ModuleKind::Crusher).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, sine, c);
        connect(&mut rack, c, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_crusher(c, 4, 7, 1.0));
        plan.set_monitor(0.2);
        let mut twin = plan.clone();
        let mut a = [0.0; 1024];
        let mut b = [0.0; 1024];
        plan.render(&mut a);
        for block in b.chunks_mut(13) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().any(|v| v.abs() > 0.1));
    }

    #[test]
    fn ring_modulator_carrier_and_modulation_ports_are_distinct() {
        let mut rack = Rack::default();
        let carrier = rack.add(ModuleKind::Constant).unwrap();
        let cv = rack.add(ModuleKind::Constant).unwrap();
        let ring = rack.add(ModuleKind::RingMod).unwrap();
        connect(&mut rack, carrier, ring);
        rack.connect(Cable {
            source: Port { node: cv, index: 0 },
            destination: Port {
                node: ring,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_constant(carrier, 0.5);
        plan.set_constant(cv, -0.5);
        plan.sample();
        assert_eq!(plan.values[plan.index[&ring]], -0.25);
        assert!(plan.set_ring_mod(ring, 0.0, false));
        plan.sample();
        assert_eq!(plan.values[plan.index[&ring]], 0.5);
    }

    #[test]
    fn math_and_dc_blocker_route_control_signal() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Constant).unwrap();
        let b = rack.add(ModuleKind::Constant).unwrap();
        let math = rack.add(ModuleKind::Math).unwrap();
        let dc = rack.add(ModuleKind::DcBlock).unwrap();
        connect(&mut rack, a, math);
        rack.connect(Cable {
            source: Port { node: b, index: 0 },
            destination: Port {
                node: math,
                index: 1,
            },
        })
        .unwrap();
        connect(&mut rack, math, dc);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_math(math, MathMode::Multiply));
        assert!(plan.set_dc_cutoff(dc, 100.0));
        plan.set_constant(a, 0.5);
        plan.set_constant(b, -1.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&dc]], -0.5);
        for _ in 0..512 {
            plan.sample();
        }
        assert!(plan.values[plan.index[&dc]].abs() < 1e-12);
    }

    #[test]
    fn compressor_has_optional_independent_sidechain() {
        let mut rack = Rack::default();
        let s = rack.add(ModuleKind::Constant).unwrap();
        let side = rack.add(ModuleKind::Constant).unwrap();
        let c = rack.add(ModuleKind::Compressor).unwrap();
        connect(&mut rack, s, c);
        let self_patch = rack.clone();
        rack.connect(Cable {
            source: Port {
                node: side,
                index: 0,
            },
            destination: Port { node: c, index: 1 },
        })
        .unwrap();
        for (patch, want) in [(self_patch, 0.2), (rack, 0.1)] {
            let mut plan = RenderPlan::compile(&patch, 48000).unwrap();
            assert!(plan.set_compressor(
                c,
                CompressorSettings {
                    threshold: 0.25,
                    ratio: 2.0,
                    attack: 0.0,
                    release: 0.0,
                    makeup: 1.0
                }
            ));
            plan.set_constant(s, 0.2);
            plan.set_constant(side, 1.0);
            plan.sample();
            assert_eq!(plan.values[plan.index[&c]], want);
        }
    }

    #[test]
    fn limiter_graph_applies_ceiling_before_monitor() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let limiter = rack.add(ModuleKind::Limiter).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, source, limiter);
        connect(&mut rack, limiter, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_limiter(limiter, 0.4, 0.0));
        plan.set_constant(source, 10.0);
        plan.set_monitor(0.2);
        for _ in 0..40 {
            assert_eq!(plan.sample(), 0.0);
        }
        plan.sample();
        assert!((plan.values[plan.index[&limiter]] - 0.4).abs() < 1e-12);
        for _ in 0..1024 {
            assert!(plan.sample().abs() <= 0.081);
        }
        assert_eq!(plan.take_meter().clipped, [0, 0]);
    }

    #[test]
    fn equalizer_graph_unity_reconstructs_and_all_zero_mutes() {
        let mut rack = Rack::default();
        let s = rack.add(ModuleKind::Sine).unwrap();
        let eq = rack.add(ModuleKind::Equalizer).unwrap();
        connect(&mut rack, s, eq);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        for _ in 0..1000 {
            plan.sample();
            assert!((plan.values[plan.index[&s]] - plan.values[plan.index[&eq]]).abs() < 1e-12);
        }
        assert!(plan.set_equalizer(eq, 250.0, 3000.0, [0.0; 3]));
        plan.sample();
        assert_eq!(plan.values[plan.index[&eq]], 0.0);
    }

    #[test]
    fn reverb_tail_replays_across_stereo_block_partitions() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let room = rack.add(ModuleKind::Reverb).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, source, room);
        connect(&mut rack, room, out);
        rack.connect(Cable {
            source: Port {
                node: room,
                index: 1,
            },
            destination: Port {
                node: out,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_reverb(room, 0.7, 0.1, 1.0));
        plan.set_monitor(0.2);
        plan.set_constant(source, 1.0);
        plan.sample();
        plan.set_constant(source, 0.0);
        let mut twin = plan.clone();
        let mut a = [[0.0; 2]; 4096];
        let mut b = [[0.0; 2]; 4096];
        plan.render_stereo(&mut a);
        for block in b.chunks_mut(95) {
            twin.render_stereo(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().flatten().any(|v| v.abs() > 0.01));
    }

    #[test]
    fn granular_graph_freeze_has_deterministic_partitioned_output() {
        let mut rack = Rack::default();
        let s = rack.add(ModuleKind::Sine).unwrap();
        let g = rack.add(ModuleKind::Granular).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, s, g);
        connect(&mut rack, g, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_granular(g, 0.02, 1.5, 1.0));
        plan.set_monitor(0.2);
        let mut warmup = [0.0; 2048];
        plan.render(&mut warmup);
        assert!(plan.freeze_granular(g, true));
        let mut twin = plan.clone();
        let mut a = [0.0; 2048];
        let mut b = [0.0; 2048];
        plan.render(&mut a);
        for block in b.chunks_mut(89) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().any(|v| v.abs() > 0.08));
        assert!(a.iter().all(|v| v.abs() <= 0.2));
    }

    #[test]
    fn master_transport_outputs_one_tick_per_beat_and_run_gate() {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::Transport).unwrap();
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.sample();
        assert_eq!(plan.values[plan.index[&clock]], 0.0);
        plan.play_transport(true);
        for i in 0..8001 {
            plan.sample();
            let k = plan.index[&clock];
            assert_eq!(plan.values[k], f64::from(i % 4000 == 0));
            assert_eq!(plan.secondary[k], 1.0);
        }
        plan.play_transport(false);
        plan.sample();
        assert_eq!(plan.secondary[plan.index[&clock]], 0.0);
        let p = plan.transport_position();
        assert_eq!(p.rendered_frames, 8003);
        plan.reset_transport();
        plan.play_transport(true);
        plan.sample();
        assert_eq!(plan.values[plan.index[&clock]], 1.0);
    }

    #[test]
    fn clock_division_routes_subdivision_and_phase() {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::ClockDivision).unwrap();
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_clock_division(clock, 4, 1));
        plan.play_transport(true);
        for i in 0..2001 {
            plan.sample();
            let k = plan.index[&clock];
            assert_eq!(plan.values[k], f64::from(i % 1000 == 0));
            assert!((plan.secondary[k] - (i % 1000) as f64 / 1000.0).abs() < 1e-12);
        }
    }

    #[test]
    fn step_gate_can_follow_master_subdivision() {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::ClockDivision).unwrap();
        let seq = rack.add(ModuleKind::StepGate).unwrap();
        connect(&mut rack, clock, seq);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_clock_division(clock, 4, 1));
        assert!(plan.set_gate_pattern(seq, 2, 1, 0.001));
        plan.play_transport(true);
        for i in 0..2010 {
            plan.sample();
            let k = plan.index[&seq];
            assert_eq!(plan.values[k], f64::from(i % 2000 < 8));
            assert_eq!(plan.secondary[k], ((i / 1000) % 2) as f64);
        }
    }

    #[test]
    fn pitch_sequence_routes_gate_and_pitch_as_separate_signals() {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::ClockDivision).unwrap();
        let seq = rack.add(ModuleKind::PitchSequence).unwrap();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        connect(&mut rack, clock, seq);
        connect(&mut rack, seq, osc);
        rack.connect(Cable {
            source: Port {
                node: seq,
                index: 1,
            },
            destination: Port {
                node: osc,
                index: 1,
            },
        })
        .unwrap();
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_clock_division(clock, 4, 1));
        assert!(plan.set_pitch_pattern(seq, &[1.0, 0.0], 1, 0.01));
        plan.play_transport(true);
        for i in 0..2001 {
            plan.sample();
            let k = plan.index[&seq];
            assert_eq!(plan.values[k], if (i / 1000) % 2 == 0 { 1.0 } else { 0.0 });
            assert_eq!(plan.secondary[k], f64::from(i % 2000 < 80));
            if i % 2000 >= 80 {
                assert_eq!(plan.values[plan.index[&osc]], 0.0);
            }
        }
    }

    #[test]
    fn probabilistic_sequences_replay_identically_across_blocks() {
        let mut rack = Rack::default();
        let c = rack.add(ModuleKind::ClockDivision).unwrap();
        let seq = rack.add(ModuleKind::StepGate).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, c, seq);
        connect(&mut rack, seq, out);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.set_tempo(300.0);
        plan.set_clock_division(c, 16, 1);
        plan.set_gate_pattern(seq, 8, 255, 0.001);
        assert!(plan.set_step_order(seq, StepOrder::Random, 19));
        for i in 0..8 {
            assert!(plan.set_step_probability(seq, i, 50));
        }
        plan.play_transport(true);
        plan.set_monitor(0.1);
        let mut twin = plan.clone();
        let mut a = [0.0; 8192];
        let mut b = [0.0; 8192];
        plan.render(&mut a);
        for block in b.chunks_mut(83) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().any(|v| *v > 0.05));
        assert!(a.contains(&0.0));
    }

    #[test]
    fn euclidean_clocked_graph_has_exact_pulse_count() {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::ClockDivision).unwrap();
        let seq = rack.add(ModuleKind::StepGate).unwrap();
        connect(&mut rack, clock, seq);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.set_clock_division(clock, 4, 1);
        assert!(plan.set_euclidean(seq, 8, 3, 2, 0.000125));
        plan.play_transport(true);
        let mut pulses = 0;
        for _ in 0..8000 {
            plan.sample();
            pulses += plan.values[plan.index[&seq]] as usize;
        }
        assert_eq!(pulses, 3);
    }

    #[test]
    fn arpeggiator_clocked_graph_emits_sorted_control_values() {
        let mut rack = Rack::default();
        let c = rack.add(ModuleKind::ClockDivision).unwrap();
        let arp = rack.add(ModuleKind::Arpeggiator).unwrap();
        connect(&mut rack, c, arp);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        assert!(plan.set_clock_division(c, 4, 1));
        assert!(plan.set_arpeggiator(arp, &[0.5, 0.0], 1, ArpMode::Up, 0.001));
        plan.play_transport(true);
        for i in 0..2001 {
            plan.sample();
            let k = plan.index[&arp];
            assert_eq!(plan.values[k], if (i / 1000) % 2 == 0 { 0.0 } else { 0.5 });
            assert_eq!(plan.secondary[k], f64::from(i % 1000 < 8));
        }
    }

    #[test]
    fn pattern_slots_are_independent_per_module_and_preserve_gate_settings() {
        let mut rack = Rack::default();
        let c = rack.add(ModuleKind::Constant).unwrap();
        let a = rack.add(ModuleKind::StepGate).unwrap();
        let b = rack.add(ModuleKind::StepGate).unwrap();
        connect(&mut rack, c, a);
        connect(&mut rack, c, b);
        let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
        plan.set_gate_pattern(a, 1, 1, 0.001);
        plan.set_gate_pattern(b, 1, 0, 0.001);
        assert!(plan.save_pattern(a, 0));
        assert!(plan.save_pattern(b, 0));
        plan.set_gate_pattern(a, 1, 0, 0.001);
        assert!(plan.recall_pattern(a, 0));
        assert!(plan.recall_pattern(b, 0));
        plan.set_constant(c, 1.0);
        plan.sample();
        assert_eq!(plan.values[plan.index[&a]], 1.0);
        assert_eq!(plan.values[plan.index[&b]], 0.0);
        assert!(plan.clear_pattern(a, 0));
        assert!(!plan.pattern_occupied(a, 0));
        assert!(plan.pattern_occupied(b, 0));
    }

    #[test]
    fn midi_note_and_gate_feed_oscillator_without_device_access() {
        let mut rack = Rack::default();
        let midi = rack.add(ModuleKind::MidiMono).unwrap();
        let osc = rack.add(ModuleKind::Sine).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, midi, osc);
        rack.connect(Cable {
            source: Port {
                node: midi,
                index: 1,
            },
            destination: Port {
                node: osc,
                index: 1,
            },
        })
        .unwrap();
        connect(&mut rack, osc, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_frequency(osc, 440.0);
        plan.set_monitor(0.2);
        assert!((0..100).all(|_| plan.sample() == 0.0));
        assert!(plan.midi_event(midi, MidiEvent::parse(&[0x90, 69, 100]).unwrap()));
        assert!((0..1000).any(|_| plan.sample().abs() > 0.1));
        assert!(plan.midi_event(midi, MidiEvent::parse(&[0x80, 69, 0]).unwrap()));
        assert!((0..100).all(|_| plan.sample() == 0.0));
    }

    #[test]
    fn polyphonic_graph_replays_polyphonic_signal_partitioned() {
        let mut rack = Rack::default();
        let poly = rack.add(ModuleKind::PolySynth).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, poly, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_poly_voices(poly, 2));
        plan.set_monitor(0.2);
        assert!(plan.midi_event(poly, MidiEvent::parse(&[0x90, 69, 100]).unwrap()));
        assert!(plan.midi_event(poly, MidiEvent::parse(&[0x91, 81, 100]).unwrap()));
        assert_eq!(plan.active_voices(poly), Some(2));
        let mut twin = plan.clone();
        let mut a = [0.0; 1024];
        let mut b = [0.0; 1024];
        plan.render(&mut a);
        for block in b.chunks_mut(77) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!(a.iter().any(|v| v.abs() > 0.15));
        plan.midi_event(poly, MidiEvent::parse(&[0x80, 69, 0]).unwrap());
        assert_eq!(plan.active_voices(poly), Some(1));
    }

    #[test]
    fn per_cable_signed_gain_sums_before_processing_and_changes_live() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Constant).unwrap();
        let b = rack.add(ModuleKind::Constant).unwrap();
        let out = rack.add(ModuleKind::Through).unwrap();
        let first = Cable {
            source: Port { node: a, index: 0 },
            destination: Port {
                node: out,
                index: 0,
            },
        };
        let second = Cable {
            source: Port { node: b, index: 0 },
            destination: Port {
                node: out,
                index: 0,
            },
        };
        rack.connect(first).unwrap();
        rack.connect(second).unwrap();
        rack.set_cable_gain(second, -0.5).unwrap();
        assert_eq!(
            rack.set_cable_gain(first, f64::NAN),
            Err(RackError::InvalidValue)
        );
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_constant(a, 0.5);
        plan.set_constant(b, 0.5);
        plan.sample();
        assert_eq!(plan.values[plan.index[&out]], 0.25);
        assert!(plan.set_cable_gain(second, -1.0));
        plan.sample();
        assert_eq!(plan.values[plan.index[&out]], 0.0);
        assert!(plan.set_cable_gain(first, 0.0));
        plan.sample();
        assert_eq!(plan.values[plan.index[&out]], -0.5);
        assert!(!plan.set_cable_gain(second, 3.0));
    }

    #[test]
    fn disconnected_and_empty_racks_are_silent() {
        let mut rack = Rack::default();
        let mut empty = RenderPlan::compile(&rack, 48000).unwrap();
        empty.set_monitor(0.2);
        assert_eq!(empty.sample(), 0.0);
        rack.add(ModuleKind::Sine).unwrap();
        rack.add(ModuleKind::Output).unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.2);
        assert!((0..1024).all(|_| plan.sample() == 0.0));
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;
    use crate::rack::Port;
    #[test]
    fn stereo_width_mid_preservation_and_live_ramp() {
        for rate in [8000, 44100, 48000, 384000] {
            let mut rack = Rack::default();
            let input = rack.add(ModuleKind::StereoInput).unwrap();
            let width = rack.add(ModuleKind::StereoWidth).unwrap();
            let output = rack.add(ModuleKind::StereoOutput).unwrap();
            for index in 0..2 {
                for (a, b) in [(input, width), (width, output)] {
                    rack.connect(Cable {
                        source: Port { node: a, index },
                        destination: Port { node: b, index },
                    })
                    .unwrap();
                }
            }
            let mut plan = RenderPlan::compile(&rack, rate).unwrap();
            plan.set_monitor(0.1);
            assert!(plan.set_stereo_width(width, 0.0));
            for _ in 0..512 {
                let [l, r] = plan.sample_stereo_input([0.4, -0.2]);
                assert_eq!(l, r);
            }
            assert!(!plan.set_stereo_width(width, 2.1));
            assert!(plan.smooth_control(width, 11, 2.0));
            let len = (rate as f64 * 0.005).round() as usize;
            for i in 1..=len {
                let [l, r] = plan.sample_stereo_input([0.4, -0.2]);
                // Signed channel sum preserves mid; side grows linearly.
                assert!(((l - r) / (l + r) - 6.0 * i as f32 / len as f32).abs() < 0.0001);
            }
            let [l, r] = plan.sample_stereo_input([0.3, 0.3]);
            assert_eq!(l, r);
            assert!(!plan.smooth_control(width, 11, f64::NAN));
        }
    }
}
