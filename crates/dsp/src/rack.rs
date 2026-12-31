//! Editable rack definition. The audio render plan is separate from this model.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    pub const fn from_raw(value: u32) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Sine,
    Saw,
    Triangle,
    Pulse,
    Noise,
    Constant,
    Lfo,
    Adsr,
    Gate,
    Trigger,
    Follower,
    SampleHold,
    Slew,
    Attenuverter,
    Quantizer,
    Vca,
    LowPass,
    HighPass,
    BandPass,
    Through,
    Gain,
    UnitDelay,
    Output,
    StereoOutput,
    Mixer,
    MonoSplit,
    MonoMerge,
    MidSideEncode,
    MidSideDecode,
    Delay,
    StereoDelay,
    Chorus,
    Flanger,
    Phaser,
    Waveshape,
    Wavefold,
    Crusher,
    RingMod,
    DcBlock,
    Math,
    Compressor,
    Limiter,
    Equalizer,
    Reverb,
    Granular,
    Transport,
    ClockDivision,
    StepGate,
    PitchSequence,
    Arpeggiator,
    MidiMono,
    PolySynth,
    TestImpulse,
    LinearSweep,
    StereoInput,
    StereoWidth,
    SamplePlayer,
    Wavetable,
    HardSync,
    FrequencyModulation,
    PhaseModulation,
    Additive,
    Sub,
    Unison,
    StereoMatrix,
    PinkNoise,
    RandomStep,
    RandomSmooth,
    RandomTrigger,
    SegmentEnvelope,
    DualEnvelope,
    TransientDetector,
    LevelDetector,
    Rectifier,
    Comparator,
    Ladder,
    Notch,
    AllPass,
    ResonatorPair,
    ResonatorBank,
    Formant,
    Crossover,
    Multiband,
    TransientShaper,
    DiodeShaper,
    Tape,
    Amp,
    Convolver,
    Cabinet,
    Rotary,
    MultiTap,
    ReverseEcho,
    WowFlutter,
    SpectralFreeze,
    PitchShift,
    FrequencyShift,
    Spring,
    StereoCompressor,
    MultibandLimiter,
    NoiseGate,
    StereoBalance,
    GraphRecorder,
    PolySample,
    PatternSequencer,
    Cellular,
    MidiClock,
    MidiCc,
    MidiOutput,
    Calibration,
    StereoExpander,
    StereoDeEsser,
    DynamicEq,
    StereoDiffusion,
    PluckedString,
    DrivenWaveguide,
    ModalPercussion,
    StereoExciter,
    SubharmonicDivider,
    QuadratureOscillator,
    AnalyticMorph,
    DuckingStereoDelay,
    CrossFeedbackDelay,
    StereoChorus,
    StereoTremoloPan,
    TunedComb,
    StereoPhaser,
    StereoFilterMorph,
    StereoTiltEq,
    StereoTransientShaper,
    StereoRmsGate,
    WindowComparator,
    AsymmetricSlew,
    StereoCrossfade,
    DualSampleHold,
    RandomScaleStep,
    ClockMultiplier,
    BipolarLogic,
    StereoPeakRms,
    TriggerBurst,
    TriggerDelay,
    PulseMeasurement,
    VoltageSelector,
    SequentialSwitch,
    AhrEnvelope,
    RandomWalk,
    StereoPrecedence,
    StereoFlanger,
    StereoBandNotch,
    StereoPeakingEq,
    StereoDualShelf,
    StereoWaveshaper,
    StereoDcRemoval,
    FrequencyWidth,
    StereoAgc,
    SampleScrub,
    SampleCloud,
    StereoSpectralBand,
    StereoSpectralGate,
    StereoSpectralMorph,
    StereoVocoder,
    StereoSpectralHold,
    StereoSpectralShift,
    StereoSpectralDelay,
    SpectralFlux,
    StereoLatencyAlign,
    CoupledStrings,
    TransportBar,
    EuclideanGate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    pub name: &'static str,
    pub inputs: u8,
    pub outputs: u8,
}

impl ModuleKind {
    pub const ALL: &'static [Self] = &[
        Self::Sine,
        Self::Saw,
        Self::Triangle,
        Self::Pulse,
        Self::Noise,
        Self::Constant,
        Self::Lfo,
        Self::Adsr,
        Self::Gate,
        Self::Trigger,
        Self::Follower,
        Self::SampleHold,
        Self::Slew,
        Self::Attenuverter,
        Self::Quantizer,
        Self::Vca,
        Self::LowPass,
        Self::HighPass,
        Self::BandPass,
        Self::Through,
        Self::Gain,
        Self::UnitDelay,
        Self::Output,
        Self::StereoOutput,
        Self::Mixer,
        Self::MonoSplit,
        Self::MonoMerge,
        Self::MidSideEncode,
        Self::MidSideDecode,
        Self::Delay,
        Self::StereoDelay,
        Self::Chorus,
        Self::Flanger,
        Self::Phaser,
        Self::Waveshape,
        Self::Wavefold,
        Self::Crusher,
        Self::RingMod,
        Self::DcBlock,
        Self::Math,
        Self::Compressor,
        Self::Limiter,
        Self::Equalizer,
        Self::Reverb,
        Self::Granular,
        Self::Transport,
        Self::ClockDivision,
        Self::StepGate,
        Self::PitchSequence,
        Self::Arpeggiator,
        Self::MidiMono,
        Self::PolySynth,
        Self::TestImpulse,
        Self::LinearSweep,
        Self::StereoInput,
        Self::StereoWidth,
        Self::SamplePlayer,
        Self::Wavetable,
        Self::HardSync,
        Self::FrequencyModulation,
        Self::PhaseModulation,
        Self::Additive,
        Self::Sub,
        Self::Unison,
        Self::StereoMatrix,
        Self::PinkNoise,
        Self::RandomStep,
        Self::RandomSmooth,
        Self::RandomTrigger,
        Self::SegmentEnvelope,
        Self::DualEnvelope,
        Self::TransientDetector,
        Self::LevelDetector,
        Self::Rectifier,
        Self::Comparator,
        Self::Ladder,
        Self::Notch,
        Self::AllPass,
        Self::ResonatorPair,
        Self::ResonatorBank,
        Self::Formant,
        Self::Crossover,
        Self::Multiband,
        Self::TransientShaper,
        Self::DiodeShaper,
        Self::Tape,
        Self::Amp,
        Self::Convolver,
        Self::Cabinet,
        Self::Rotary,
        Self::MultiTap,
        Self::ReverseEcho,
        Self::WowFlutter,
        Self::SpectralFreeze,
        Self::PitchShift,
        Self::FrequencyShift,
        Self::Spring,
        Self::StereoCompressor,
        Self::MultibandLimiter,
        Self::NoiseGate,
        Self::StereoBalance,
        Self::GraphRecorder,
        Self::PolySample,
        Self::PatternSequencer,
        Self::Cellular,
        Self::MidiClock,
        Self::MidiCc,
        Self::MidiOutput,
        Self::Calibration,
        Self::StereoExpander,
        Self::StereoDeEsser,
        Self::DynamicEq,
        Self::StereoDiffusion,
        Self::PluckedString,
        Self::DrivenWaveguide,
        Self::ModalPercussion,
        Self::StereoExciter,
        Self::SubharmonicDivider,
        Self::QuadratureOscillator,
        Self::AnalyticMorph,
        Self::DuckingStereoDelay,
        Self::CrossFeedbackDelay,
        Self::StereoChorus,
        Self::StereoTremoloPan,
        Self::TunedComb,
        Self::StereoPhaser,
        Self::StereoFilterMorph,
        Self::StereoTiltEq,
        Self::StereoTransientShaper,
        Self::StereoRmsGate,
        Self::WindowComparator,
        Self::AsymmetricSlew,
        Self::StereoCrossfade,
        Self::DualSampleHold,
        Self::RandomScaleStep,
        Self::ClockMultiplier,
        Self::BipolarLogic,
        Self::StereoPeakRms,
        Self::TriggerBurst,
        Self::TriggerDelay,
        Self::PulseMeasurement,
        Self::VoltageSelector,
        Self::SequentialSwitch,
        Self::AhrEnvelope,
        Self::RandomWalk,
        Self::StereoPrecedence,
        Self::StereoFlanger,
        Self::StereoBandNotch,
        Self::StereoPeakingEq,
        Self::StereoDualShelf,
        Self::StereoWaveshaper,
        Self::StereoDcRemoval,
        Self::FrequencyWidth,
        Self::StereoAgc,
        Self::SampleScrub,
        Self::SampleCloud,
        Self::StereoSpectralBand,
        Self::StereoSpectralGate,
        Self::StereoSpectralMorph,
        Self::StereoVocoder,
        Self::StereoSpectralHold,
        Self::StereoSpectralShift,
        Self::StereoSpectralDelay,
        Self::SpectralFlux,
        Self::StereoLatencyAlign,
        Self::CoupledStrings,
        Self::TransportBar,
        Self::EuclideanGate,
    ];
    /// Dry bypass paths, independent of modulation/sidechain sockets. A unit
    /// feedback delay, source, sink, recorder, or channel-format converter
    /// cannot be bypassed.
    pub const fn bypass_channels(self) -> u8 {
        match self {
            Self::Slew
            | Self::AsymmetricSlew
            | Self::Attenuverter
            | Self::Quantizer
            | Self::Vca
            | Self::LowPass
            | Self::HighPass
            | Self::BandPass
            | Self::Through
            | Self::Gain
            | Self::Delay
            | Self::Flanger
            | Self::Phaser
            | Self::Waveshape
            | Self::Wavefold
            | Self::Crusher
            | Self::RingMod
            | Self::DcBlock
            | Self::Compressor
            | Self::Limiter
            | Self::Equalizer
            | Self::Granular
            | Self::Rectifier
            | Self::Ladder
            | Self::Notch
            | Self::AllPass
            | Self::ResonatorBank
            | Self::Formant
            | Self::Multiband
            | Self::TransientShaper
            | Self::DiodeShaper
            | Self::Tape
            | Self::Amp
            | Self::MultiTap
            | Self::ReverseEcho
            | Self::WowFlutter
            | Self::SpectralFreeze
            | Self::FrequencyShift
            | Self::MultibandLimiter
            | Self::PluckedString
            | Self::DrivenWaveguide
            | Self::ModalPercussion
            | Self::SubharmonicDivider
            | Self::TunedComb
            | Self::NoiseGate => 1,
            Self::StereoDelay
            | Self::DuckingStereoDelay
            | Self::CrossFeedbackDelay
            | Self::StereoChorus
            | Self::StereoTremoloPan
            | Self::StereoPhaser
            | Self::StereoFilterMorph
            | Self::StereoTiltEq
            | Self::StereoTransientShaper
            | Self::StereoRmsGate
            | Self::StereoCrossfade
            | Self::StereoPrecedence
            | Self::StereoFlanger
            | Self::StereoBandNotch
            | Self::StereoPeakingEq
            | Self::StereoDualShelf
            | Self::StereoWaveshaper
            | Self::StereoDcRemoval
            | Self::FrequencyWidth
            | Self::StereoAgc
            | Self::StereoVocoder
            | Self::CoupledStrings
            | Self::Reverb
            | Self::StereoWidth
            | Self::StereoMatrix
            | Self::Convolver
            | Self::Cabinet
            | Self::PitchShift
            | Self::Spring
            | Self::StereoCompressor
            | Self::StereoExpander
            | Self::StereoDeEsser
            | Self::DynamicEq
            | Self::StereoDiffusion
            | Self::StereoExciter
            | Self::StereoBalance => 2,
            _ => 0,
        }
    }
    /// Only true left/right audio pairs qualify; pitch/gate and M/S sockets do not.
    pub const fn stereo_inputs(self) -> bool {
        matches!(
            self,
            Self::StereoOutput
                | Self::StereoDelay
                | Self::DuckingStereoDelay
                | Self::CrossFeedbackDelay
                | Self::StereoChorus
                | Self::StereoTremoloPan
                | Self::StereoPhaser
                | Self::StereoFilterMorph
                | Self::StereoTiltEq
                | Self::StereoTransientShaper
                | Self::StereoRmsGate
                | Self::StereoCrossfade
                | Self::StereoPrecedence
                | Self::StereoFlanger
                | Self::StereoBandNotch
                | Self::StereoPeakingEq
                | Self::StereoDualShelf
                | Self::StereoWaveshaper
                | Self::StereoDcRemoval
                | Self::FrequencyWidth
                | Self::StereoAgc
                | Self::StereoSpectralBand
                | Self::StereoSpectralGate
                | Self::StereoSpectralMorph
                | Self::StereoVocoder
                | Self::StereoSpectralHold
                | Self::StereoSpectralShift
                | Self::StereoSpectralDelay
                | Self::StereoLatencyAlign
                | Self::CoupledStrings
                | Self::StereoPeakRms
                | Self::Reverb
                | Self::Spring
                | Self::StereoCompressor
                | Self::StereoExpander
                | Self::StereoDeEsser
                | Self::DynamicEq
                | Self::StereoDiffusion
                | Self::StereoExciter
                | Self::StereoBalance
                | Self::GraphRecorder
                | Self::MonoMerge
                | Self::MidSideEncode
                | Self::StereoWidth
                | Self::StereoMatrix
                | Self::Convolver
                | Self::Cabinet
                | Self::PitchShift
        )
    }
    pub const fn stereo_outputs(self) -> bool {
        matches!(
            self,
            Self::StereoDelay
                | Self::DuckingStereoDelay
                | Self::CrossFeedbackDelay
                | Self::StereoChorus
                | Self::StereoTremoloPan
                | Self::StereoPhaser
                | Self::StereoFilterMorph
                | Self::StereoTiltEq
                | Self::StereoTransientShaper
                | Self::StereoRmsGate
                | Self::StereoCrossfade
                | Self::StereoPrecedence
                | Self::StereoFlanger
                | Self::StereoBandNotch
                | Self::StereoPeakingEq
                | Self::StereoDualShelf
                | Self::StereoWaveshaper
                | Self::StereoDcRemoval
                | Self::FrequencyWidth
                | Self::StereoAgc
                | Self::StereoSpectralBand
                | Self::StereoSpectralGate
                | Self::StereoSpectralMorph
                | Self::StereoVocoder
                | Self::StereoSpectralHold
                | Self::StereoSpectralShift
                | Self::StereoSpectralDelay
                | Self::StereoLatencyAlign
                | Self::CoupledStrings
                | Self::Reverb
                | Self::Spring
                | Self::StereoCompressor
                | Self::StereoExpander
                | Self::StereoDeEsser
                | Self::DynamicEq
                | Self::StereoDiffusion
                | Self::StereoExciter
                | Self::StereoBalance
                | Self::GraphRecorder
                | Self::Mixer
                | Self::Chorus
                | Self::MonoSplit
                | Self::MidSideDecode
                | Self::StereoInput
                | Self::StereoWidth
                | Self::StereoMatrix
                | Self::Convolver
                | Self::Cabinet
                | Self::PitchShift
                | Self::Rotary
                | Self::SamplePlayer
                | Self::PolySample
                | Self::SampleScrub
                | Self::SampleCloud
                | Self::Calibration
        )
    }
    /// Intentional fixed processing latency only. User-authored delay modules
    /// and control-analysis timing are not static host latency declarations.
    pub const fn fixed_latency_frames(self) -> u32 {
        match self {
            Self::StereoSpectralBand
            | Self::StereoSpectralGate
            | Self::StereoSpectralMorph
            | Self::StereoSpectralHold
            | Self::StereoSpectralShift
            | Self::StereoSpectralDelay => crate::spectral::STFT_LATENCY_FRAMES as u32,
            _ => 0,
        }
    }
    /// Known fixed algorithmic buffering at a specific device rate. Unknown
    /// is not zero: modulation, explicit delays, or uncharacterized paths may
    /// impose other delays. This reports only the declared buffering.
    pub fn declared_latency_frames(self, rate: u32) -> Option<u32> {
        if !(8000..=384000).contains(&rate) {
            return None;
        }
        match self {
            Self::Limiter => Some(crate::dynamics::lookahead_frames(rate) as u32),
            Self::MultibandLimiter => Some(2 * crate::dynamics::lookahead_frames(rate) as u32),
            _ => {
                let n = self.fixed_latency_frames();
                (n > 0).then_some(n)
            }
        }
    }
    pub const fn descriptor(self) -> Descriptor {
        match self {
            Self::CoupledStrings => Descriptor {
                name: "Coupled string resonators",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoLatencyAlign => Descriptor {
                name: "Stereo latency alignment",
                inputs: 2,
                outputs: 2,
            },
            Self::SpectralFlux => Descriptor {
                name: "Spectral flux detector",
                inputs: 1,
                outputs: 2,
            },
            Self::StereoSpectralDelay => Descriptor {
                name: "Stereo three-band spectral delay",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoSpectralShift => Descriptor {
                name: "Stereo spectral bin shift",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoSpectralHold => Descriptor {
                name: "Stereo selective spectral hold",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoVocoder => Descriptor {
                name: "Stereo envelope vocoder",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoSpectralMorph => Descriptor {
                name: "Stereo spectral magnitude morph",
                inputs: 4,
                outputs: 2,
            },
            Self::StereoSpectralGate => Descriptor {
                name: "Stereo spectral gate",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoSpectralBand => Descriptor {
                name: "Stereo spectral band",
                inputs: 2,
                outputs: 2,
            },
            Self::SampleCloud => Descriptor {
                name: "Granular WAV cloud",
                inputs: 2,
                outputs: 2,
            },
            Self::SampleScrub => Descriptor {
                name: "Voltage-controlled WAV scrub",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoAgc => Descriptor {
                name: "Linked stereo automatic gain",
                inputs: 3,
                outputs: 2,
            },
            Self::FrequencyWidth => Descriptor {
                name: "Frequency-selective stereo width",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoDcRemoval => Descriptor {
                name: "Stereo mid-side DC removal",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoWaveshaper => Descriptor {
                name: "Stereo oversampled waveshaper",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoDualShelf => Descriptor {
                name: "Stereo dual shelf EQ",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoPeakingEq => Descriptor {
                name: "Stereo parametric peaking EQ",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoBandNotch => Descriptor {
                name: "Stereo band-pass notch morph",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoFlanger => Descriptor {
                name: "Stereo comb flanger",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoPrecedence => Descriptor {
                name: "Stereo precedence microdelay",
                inputs: 2,
                outputs: 2,
            },
            Self::RandomWalk => Descriptor {
                name: "Bounded random walk",
                inputs: 2,
                outputs: 2,
            },
            Self::AhrEnvelope => Descriptor {
                name: "Attack hold release envelope",
                inputs: 2,
                outputs: 2,
            },
            Self::SequentialSwitch => Descriptor {
                name: "Clocked sequential switch",
                inputs: 4,
                outputs: 2,
            },
            Self::VoltageSelector => Descriptor {
                name: "CV-addressed signal selector",
                inputs: 4,
                outputs: 2,
            },
            Self::PulseMeasurement => Descriptor {
                name: "Pulse width and period",
                inputs: 2,
                outputs: 2,
            },
            Self::TriggerDelay => Descriptor {
                name: "Queued trigger delay",
                inputs: 2,
                outputs: 2,
            },
            Self::TriggerBurst => Descriptor {
                name: "Triggered pulse burst",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoPeakRms => Descriptor {
                name: "Stereo peak and RMS follower",
                inputs: 2,
                outputs: 2,
            },
            Self::BipolarLogic => Descriptor {
                name: "Hysteretic bipolar logic",
                inputs: 2,
                outputs: 2,
            },
            Self::ClockMultiplier => Descriptor {
                name: "Clock multiplier",
                inputs: 2,
                outputs: 2,
            },
            Self::RandomScaleStep => Descriptor {
                name: "Clocked random scale step",
                inputs: 2,
                outputs: 2,
            },
            Self::DualSampleHold => Descriptor {
                name: "Dual sample and hold",
                inputs: 4,
                outputs: 2,
            },
            Self::StereoCrossfade => Descriptor {
                name: "Stereo A/B crossfader",
                inputs: 4,
                outputs: 2,
            },
            Self::AsymmetricSlew => Descriptor {
                name: "Asymmetric curve slew",
                inputs: 2,
                outputs: 1,
            },
            Self::WindowComparator => Descriptor {
                name: "Hysteretic window comparator",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoRmsGate => Descriptor {
                name: "Linked stereo RMS gate",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoTransientShaper => Descriptor {
                name: "Linked stereo transient shaper",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoTiltEq => Descriptor {
                name: "Stereo tilt equalizer",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoFilterMorph => Descriptor {
                name: "Stereo variable-slope filter",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoPhaser => Descriptor {
                name: "Stereo four-stage phaser",
                inputs: 2,
                outputs: 2,
            },
            Self::TunedComb => Descriptor {
                name: "Tuned comb filter",
                inputs: 2,
                outputs: 1,
            },
            Self::StereoTremoloPan => Descriptor {
                name: "Stereo tremolo / autopan",
                inputs: 3,
                outputs: 2,
            },
            Self::StereoChorus => Descriptor {
                name: "Stereo chorus ensemble",
                inputs: 2,
                outputs: 2,
            },
            Self::CrossFeedbackDelay => Descriptor {
                name: "Cross-feedback freeze delay",
                inputs: 2,
                outputs: 2,
            },
            Self::DuckingStereoDelay => Descriptor {
                name: "Ducking stereo delay",
                inputs: 3,
                outputs: 2,
            },
            Self::AnalyticMorph => Descriptor {
                name: "Continuous waveform morph",
                inputs: 3,
                outputs: 1,
            },
            Self::QuadratureOscillator => Descriptor {
                name: "Quadrature oscillator",
                inputs: 2,
                outputs: 2,
            },
            Self::SubharmonicDivider => Descriptor {
                name: "Subharmonic crossing divider",
                inputs: 1,
                outputs: 1,
            },
            Self::StereoExciter => Descriptor {
                name: "Stereo harmonic exciter",
                inputs: 2,
                outputs: 2,
            },
            Self::ModalPercussion => Descriptor {
                name: "Inharmonic modal percussion",
                inputs: 4,
                outputs: 1,
            },
            Self::DrivenWaveguide => Descriptor {
                name: "Driven waveguide resonator",
                inputs: 3,
                outputs: 1,
            },
            Self::PluckedString => Descriptor {
                name: "Plucked string resonator",
                inputs: 3,
                outputs: 1,
            },
            Self::StereoDiffusion => Descriptor {
                name: "Stereo allpass diffusion",
                inputs: 2,
                outputs: 2,
            },
            Self::DynamicEq => Descriptor {
                name: "Linked stereo dynamic EQ",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoDeEsser => Descriptor {
                name: "Linked stereo de-esser",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoExpander => Descriptor {
                name: "Linked stereo expander",
                inputs: 3,
                outputs: 2,
            },
            Self::Calibration => Descriptor {
                name: "Stereo calibration probe",
                inputs: 0,
                outputs: 2,
            },
            Self::MidiOutput => Descriptor {
                name: "MIDI packet output",
                inputs: 2,
                outputs: 0,
            },
            Self::MidiCc => Descriptor {
                name: "MIDI CC mapping",
                inputs: 0,
                outputs: 2,
            },
            Self::MidiClock => Descriptor {
                name: "MIDI realtime clock",
                inputs: 0,
                outputs: 2,
            },
            Self::Cellular => Descriptor {
                name: "Cellular grid sequencer",
                inputs: 2,
                outputs: 2,
            },
            Self::PatternSequencer => Descriptor {
                name: "Accent pattern sequencer",
                inputs: 2,
                outputs: 2,
            },
            Self::PolySample => Descriptor {
                name: "Polyphonic WAV sampler",
                inputs: 4,
                outputs: 2,
            },
            Self::GraphRecorder => Descriptor {
                name: "Graph buffer recorder",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoBalance => Descriptor {
                name: "Stereo balance / bass mono",
                inputs: 2,
                outputs: 2,
            },
            Self::NoiseGate => Descriptor {
                name: "Noise gate / hold",
                inputs: 1,
                outputs: 1,
            },
            Self::MultibandLimiter => Descriptor {
                name: "Multiband lookahead limiter",
                inputs: 1,
                outputs: 1,
            },
            Self::StereoCompressor => Descriptor {
                name: "Linked stereo compressor",
                inputs: 3,
                outputs: 2,
            },
            Self::Spring => Descriptor {
                name: "Dispersive spring reverb",
                inputs: 2,
                outputs: 2,
            },
            Self::FrequencyShift => Descriptor {
                name: "Single-sideband frequency shifter",
                inputs: 1,
                outputs: 1,
            },
            Self::PitchShift => Descriptor {
                name: "Stereo pitch shifter",
                inputs: 2,
                outputs: 2,
            },
            Self::SpectralFreeze => Descriptor {
                name: "Spectral freeze",
                inputs: 2,
                outputs: 1,
            },
            Self::WowFlutter => Descriptor {
                name: "Wow and flutter delay",
                inputs: 1,
                outputs: 1,
            },
            Self::ReverseEcho => Descriptor {
                name: "Reverse-buffer echo",
                inputs: 1,
                outputs: 1,
            },
            Self::MultiTap => Descriptor {
                name: "Multi-tap delay",
                inputs: 1,
                outputs: 1,
            },
            Self::Rotary => Descriptor {
                name: "Rotary stereo modulation",
                inputs: 1,
                outputs: 2,
            },
            Self::Cabinet => Descriptor {
                name: "Stereo cabinet filter",
                inputs: 2,
                outputs: 2,
            },
            Self::Convolver => Descriptor {
                name: "WAV impulse convolver",
                inputs: 2,
                outputs: 2,
            },
            Self::Amp => Descriptor {
                name: "Amplifier tone stack",
                inputs: 1,
                outputs: 1,
            },
            Self::Tape => Descriptor {
                name: "Tape coloration",
                inputs: 1,
                outputs: 1,
            },
            Self::DiodeShaper => Descriptor {
                name: "Asymmetric diode shaper",
                inputs: 1,
                outputs: 1,
            },
            Self::TransientShaper => Descriptor {
                name: "Transient shaper",
                inputs: 1,
                outputs: 1,
            },
            Self::Multiband => Descriptor {
                name: "Multiband dynamics",
                inputs: 1,
                outputs: 1,
            },
            Self::Crossover => Descriptor {
                name: "Crossover band split",
                inputs: 2,
                outputs: 2,
            },
            Self::Formant => Descriptor {
                name: "Formant filter",
                inputs: 2,
                outputs: 1,
            },
            Self::ResonatorBank => Descriptor {
                name: "Resonator bank",
                inputs: 2,
                outputs: 1,
            },
            Self::ResonatorPair => Descriptor {
                name: "Parallel resonators",
                inputs: 2,
                outputs: 2,
            },
            Self::Notch => Descriptor {
                name: "Notch filter",
                inputs: 2,
                outputs: 1,
            },
            Self::AllPass => Descriptor {
                name: "All-pass filter",
                inputs: 2,
                outputs: 1,
            },
            Self::Ladder => Descriptor {
                name: "Ladder filter",
                inputs: 2,
                outputs: 1,
            },
            Self::Rectifier => Descriptor {
                name: "CV rectifier",
                inputs: 1,
                outputs: 1,
            },
            Self::Comparator => Descriptor {
                name: "CV comparator",
                inputs: 2,
                outputs: 2,
            },
            Self::LevelDetector => Descriptor {
                name: "Peak and RMS detector",
                inputs: 1,
                outputs: 2,
            },
            Self::TransientDetector => Descriptor {
                name: "Transient detector",
                inputs: 1,
                outputs: 2,
            },
            Self::DualEnvelope => Descriptor {
                name: "Dual ADSR envelope",
                inputs: 2,
                outputs: 2,
            },
            Self::SegmentEnvelope => Descriptor {
                name: "Multi-segment envelope",
                inputs: 1,
                outputs: 1,
            },
            Self::RandomTrigger => Descriptor {
                name: "Random trigger",
                inputs: 0,
                outputs: 1,
            },
            Self::RandomSmooth => Descriptor {
                name: "Random smooth voltage",
                inputs: 0,
                outputs: 1,
            },
            Self::RandomStep => Descriptor {
                name: "Random stepped voltage",
                inputs: 0,
                outputs: 1,
            },
            Self::PinkNoise => Descriptor {
                name: "Pink noise",
                inputs: 0,
                outputs: 1,
            },
            Self::StereoMatrix => Descriptor {
                name: "Mid/side matrix",
                inputs: 2,
                outputs: 2,
            },
            Self::Unison => Descriptor {
                name: "Unison oscillator",
                inputs: 2,
                outputs: 1,
            },
            Self::Sub => Descriptor {
                name: "Sub oscillator",
                inputs: 3,
                outputs: 1,
            },
            Self::Additive => Descriptor {
                name: "Additive oscillator",
                inputs: 3,
                outputs: 1,
            },
            Self::PhaseModulation => Descriptor {
                name: "Phase modulation oscillator",
                inputs: 3,
                outputs: 1,
            },
            Self::FrequencyModulation => Descriptor {
                name: "Frequency modulation oscillator",
                inputs: 4,
                outputs: 1,
            },
            Self::HardSync => Descriptor {
                name: "Hard sync oscillator",
                inputs: 3,
                outputs: 1,
            },
            Self::Wavetable => Descriptor {
                name: "Wavetable oscillator",
                inputs: 2,
                outputs: 1,
            },
            Self::Sine => Descriptor {
                name: "Sine oscillator",
                inputs: 3,
                outputs: 1,
            },
            Self::Saw => Descriptor {
                name: "Saw oscillator",
                inputs: 2,
                outputs: 1,
            },
            Self::Triangle => Descriptor {
                name: "Triangle oscillator",
                inputs: 2,
                outputs: 1,
            },
            Self::Pulse => Descriptor {
                name: "Pulse oscillator",
                inputs: 2,
                outputs: 1,
            },
            Self::Noise => Descriptor {
                name: "White noise",
                inputs: 0,
                outputs: 1,
            },
            Self::Constant => Descriptor {
                name: "Constant control",
                inputs: 0,
                outputs: 1,
            },
            Self::Lfo => Descriptor {
                name: "Sine LFO",
                inputs: 0,
                outputs: 1,
            },
            Self::Adsr => Descriptor {
                name: "ADSR envelope",
                inputs: 1,
                outputs: 1,
            },
            Self::Gate => Descriptor {
                name: "Gate threshold",
                inputs: 1,
                outputs: 1,
            },
            Self::Trigger => Descriptor {
                name: "Trigger pulse",
                inputs: 1,
                outputs: 1,
            },
            Self::Follower => Descriptor {
                name: "Envelope follower",
                inputs: 1,
                outputs: 1,
            },
            Self::SampleHold => Descriptor {
                name: "Sample & hold",
                inputs: 2,
                outputs: 1,
            },
            Self::Slew => Descriptor {
                name: "Slew limiter",
                inputs: 1,
                outputs: 1,
            },
            Self::Attenuverter => Descriptor {
                name: "Attenuverter / offset",
                inputs: 1,
                outputs: 1,
            },
            Self::Quantizer => Descriptor {
                name: "Pitch quantizer",
                inputs: 1,
                outputs: 1,
            },
            Self::Vca => Descriptor {
                name: "Voltage-controlled amplifier",
                inputs: 2,
                outputs: 1,
            },
            Self::LowPass => Descriptor {
                name: "Low-pass filter",
                inputs: 2,
                outputs: 1,
            },
            Self::HighPass => Descriptor {
                name: "High-pass filter",
                inputs: 2,
                outputs: 1,
            },
            Self::BandPass => Descriptor {
                name: "Band-pass filter",
                inputs: 2,
                outputs: 1,
            },
            Self::Through => Descriptor {
                name: "Through",
                inputs: 1,
                outputs: 1,
            },
            Self::Gain => Descriptor {
                name: "Gain / mute",
                inputs: 1,
                outputs: 1,
            },
            Self::UnitDelay => Descriptor {
                name: "One-sample feedback delay",
                inputs: 1,
                outputs: 1,
            },
            Self::Mixer => Descriptor {
                name: "Four-channel stereo mixer",
                inputs: 4,
                outputs: 2,
            },
            Self::MonoSplit => Descriptor {
                name: "Mono split",
                inputs: 1,
                outputs: 2,
            },
            Self::MonoMerge => Descriptor {
                name: "Stereo downmix",
                inputs: 2,
                outputs: 1,
            },
            Self::MidSideEncode => Descriptor {
                name: "Mid/side split",
                inputs: 2,
                outputs: 2,
            },
            Self::MidSideDecode => Descriptor {
                name: "Mid/side merge",
                inputs: 2,
                outputs: 2,
            },
            Self::Delay => Descriptor {
                name: "Fractional delay",
                inputs: 1,
                outputs: 1,
            },
            Self::StereoDelay => Descriptor {
                name: "Stereo delay",
                inputs: 2,
                outputs: 2,
            },
            Self::Chorus => Descriptor {
                name: "Stereo chorus",
                inputs: 1,
                outputs: 2,
            },
            Self::Flanger => Descriptor {
                name: "Feedback flanger",
                inputs: 1,
                outputs: 1,
            },
            Self::Phaser => Descriptor {
                name: "Four-stage phaser",
                inputs: 1,
                outputs: 1,
            },
            Self::Waveshape => Descriptor {
                name: "Soft waveshaper",
                inputs: 1,
                outputs: 1,
            },
            Self::Wavefold => Descriptor {
                name: "Wavefolder",
                inputs: 1,
                outputs: 1,
            },
            Self::Crusher => Descriptor {
                name: "Sample / bit reducer",
                inputs: 1,
                outputs: 1,
            },
            Self::RingMod => Descriptor {
                name: "Ring / AM modulator",
                inputs: 2,
                outputs: 1,
            },
            Self::DcBlock => Descriptor {
                name: "DC blocker",
                inputs: 1,
                outputs: 1,
            },
            Self::Math => Descriptor {
                name: "Signal math",
                inputs: 2,
                outputs: 1,
            },
            Self::Compressor => Descriptor {
                name: "Compressor / sidechain",
                inputs: 2,
                outputs: 1,
            },
            Self::Limiter => Descriptor {
                name: "Lookahead limiter",
                inputs: 1,
                outputs: 1,
            },
            Self::Equalizer => Descriptor {
                name: "Three-band EQ",
                inputs: 1,
                outputs: 1,
            },
            Self::Reverb => Descriptor {
                name: "Stereo network reverb",
                inputs: 2,
                outputs: 2,
            },
            Self::Granular => Descriptor {
                name: "Granular history",
                inputs: 1,
                outputs: 1,
            },
            Self::Transport => Descriptor {
                name: "Master transport",
                inputs: 0,
                outputs: 2,
            },
            Self::EuclideanGate => Descriptor {
                name: "Euclidean gate sequencer",
                inputs: 2,
                outputs: 1,
            },
            Self::TransportBar => Descriptor {
                name: "Transport bar counter",
                inputs: 0,
                outputs: 2,
            },
            Self::ClockDivision => Descriptor {
                name: "Clock divide / multiply",
                inputs: 0,
                outputs: 2,
            },
            Self::StepGate => Descriptor {
                name: "Step gate sequencer",
                inputs: 2,
                outputs: 2,
            },
            Self::PitchSequence => Descriptor {
                name: "Pitch + gate sequencer",
                inputs: 2,
                outputs: 2,
            },
            Self::Arpeggiator => Descriptor {
                name: "Clocked arpeggiator",
                inputs: 2,
                outputs: 2,
            },
            Self::MidiMono => Descriptor {
                name: "MIDI note / gate",
                inputs: 0,
                outputs: 2,
            },
            Self::PolySynth => Descriptor {
                name: "Polyphonic voice bank",
                inputs: 0,
                outputs: 1,
            },
            Self::TestImpulse => Descriptor {
                name: "Test impulse",
                inputs: 0,
                outputs: 1,
            },
            Self::LinearSweep => Descriptor {
                name: "Linear frequency sweep",
                inputs: 0,
                outputs: 1,
            },
            Self::StereoInput => Descriptor {
                name: "Stereo audio input",
                inputs: 0,
                outputs: 2,
            },
            Self::SamplePlayer => Descriptor {
                name: "WAV sample player",
                inputs: 1,
                outputs: 2,
            },
            Self::StereoWidth => Descriptor {
                name: "Stereo width",
                inputs: 2,
                outputs: 2,
            },
            Self::StereoOutput => Descriptor {
                name: "Stereo monitor",
                inputs: 2,
                outputs: 0,
            },
            Self::Output => Descriptor {
                name: "Monitor",
                inputs: 1,
                outputs: 0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RackError {
    Full,
    UnknownNode,
    InvalidPort,
    DuplicateCable,
    UnknownCable,
    Cycle,
    InvalidSampleRate,
    ResourceLimit,
    InvalidValue,
}

pub const MAX_NODES: usize = 256;
pub const MAX_CABLES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Port {
    pub node: NodeId,
    pub index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cable {
    pub source: Port,
    pub destination: Port,
}

#[derive(Debug, Clone, Default)]
pub struct Rack {
    nodes: BTreeMap<NodeId, ModuleKind>,
    cables: BTreeMap<Cable, f64>,
    next_id: u32,
}

impl Rack {
    pub fn add(&mut self, kind: ModuleKind) -> Result<NodeId, RackError> {
        if self.nodes.len() >= MAX_NODES {
            return Err(RackError::Full);
        }
        self.next_id = self.next_id.checked_add(1).ok_or(RackError::Full)?;
        let id = NodeId(self.next_id);
        self.nodes.insert(id, kind);
        Ok(id)
    }

    pub fn remove(&mut self, id: NodeId) -> Result<ModuleKind, RackError> {
        let kind = self.nodes.remove(&id).ok_or(RackError::UnknownNode)?;
        self.cables
            .retain(|c, _| c.source.node != id && c.destination.node != id);
        Ok(kind)
    }

    pub fn connect(&mut self, cable: Cable) -> Result<(), RackError> {
        let source = self.kind(cable.source.node).ok_or(RackError::UnknownNode)?;
        let destination = self
            .kind(cable.destination.node)
            .ok_or(RackError::UnknownNode)?;
        if cable.source.index >= source.descriptor().outputs
            || cable.destination.index >= destination.descriptor().inputs
        {
            return Err(RackError::InvalidPort);
        }
        if self.cables.contains_key(&cable) {
            return Err(RackError::DuplicateCable);
        }
        if self.cables.len() >= MAX_CABLES {
            return Err(RackError::Full);
        }
        self.cables.insert(cable, 1.0);
        if self.order().is_err() {
            self.cables.remove(&cable);
            return Err(RackError::Cycle);
        }
        Ok(())
    }

    /// Validate a complete cable transaction and run topology ordering once.
    /// Preserve every existing cable and gain if any edge or cycle is invalid.
    pub fn connect_batch(&mut self, edges: &[(Cable, f64)]) -> Result<(), RackError> {
        if edges.len() > MAX_CABLES - self.cables.len() {
            return Err(RackError::Full);
        }
        let mut draft = self.cables.clone();
        for &(cable, gain) in edges {
            let source = self.kind(cable.source.node).ok_or(RackError::UnknownNode)?;
            let destination = self
                .kind(cable.destination.node)
                .ok_or(RackError::UnknownNode)?;
            if cable.source.index >= source.descriptor().outputs
                || cable.destination.index >= destination.descriptor().inputs
            {
                return Err(RackError::InvalidPort);
            }
            if !(-2.0..=2.0).contains(&gain) {
                return Err(RackError::InvalidValue);
            }
            if draft.insert(cable, gain).is_some() {
                return Err(RackError::DuplicateCable);
            }
        }
        let original = std::mem::replace(&mut self.cables, draft);
        if self.order().is_err() {
            self.cables = original;
            return Err(RackError::Cycle);
        }
        Ok(())
    }

    /// Stable Kahn ordering; deterministic even when multiple sources are ready.
    pub fn order(&self) -> Result<Vec<NodeId>, RackError> {
        let mut degree: BTreeMap<_, usize> = self.nodes.keys().map(|&id| (id, 0)).collect();
        for cable in self.cables.keys() {
            if self.kind(cable.destination.node) == Some(ModuleKind::UnitDelay) {
                continue;
            }
            *degree
                .get_mut(&cable.destination.node)
                .ok_or(RackError::UnknownNode)? += 1;
        }
        let mut ready: BTreeSet<_> = degree
            .iter()
            .filter_map(|(&id, &d)| (d == 0).then_some(id))
            .collect();
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            for cable in self.cables.keys().filter(|c| {
                c.source.node == id && self.kind(c.destination.node) != Some(ModuleKind::UnitDelay)
            }) {
                let d = degree
                    .get_mut(&cable.destination.node)
                    .ok_or(RackError::UnknownNode)?;
                *d -= 1;
                if *d == 0 {
                    ready.insert(cable.destination.node);
                }
            }
        }
        if order.len() != self.nodes.len() {
            return Err(RackError::Cycle);
        }
        Ok(order)
    }

    pub fn disconnect(&mut self, cable: Cable) -> Result<(), RackError> {
        if self.cables.remove(&cable).is_some() {
            Ok(())
        } else {
            Err(RackError::UnknownCable)
        }
    }

    pub fn cables(&self) -> impl Iterator<Item = Cable> + '_ {
        self.cables.keys().copied()
    }

    pub fn cable_gain(&self, cable: Cable) -> Option<f64> {
        self.cables.get(&cable).copied()
    }
    pub fn set_cable_gain(&mut self, cable: Cable, gain: f64) -> Result<(), RackError> {
        if !gain.is_finite() || !(-2.0..=2.0).contains(&gain) {
            return Err(RackError::InvalidValue);
        }
        *self.cables.get_mut(&cable).ok_or(RackError::UnknownCable)? = gain;
        Ok(())
    }

    pub fn kind(&self, id: NodeId) -> Option<ModuleKind> {
        self.nodes.get(&id).copied()
    }

    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, ModuleKind)> + '_ {
        self.nodes.iter().map(|(&id, &kind)| (id, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cable(source: NodeId, destination: NodeId) -> Cable {
        Cable {
            source: Port {
                node: source,
                index: 0,
            },
            destination: Port {
                node: destination,
                index: 0,
            },
        }
    }

    #[test]
    fn stable_order_and_cycle_rejection() {
        let mut rack = Rack::default();
        let out = rack.add(ModuleKind::Output).unwrap();
        let pass = rack.add(ModuleKind::Through).unwrap();
        let source = rack.add(ModuleKind::Sine).unwrap();
        let work = rack.add(ModuleKind::Through).unwrap();
        rack.connect(cable(pass, out)).unwrap();
        rack.connect(cable(source, pass)).unwrap();
        assert_eq!(rack.order().unwrap(), [source, pass, out, work]);
        assert_eq!(rack.connect(cable(work, work)), Err(RackError::Cycle));
        assert_eq!(rack.cables().count(), 2);
    }

    #[test]
    fn only_explicit_sample_delay_breaks_a_feedback_cycle() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Through).unwrap();
        let b = rack.add(ModuleKind::Gain).unwrap();
        let d = rack.add(ModuleKind::UnitDelay).unwrap();
        rack.connect(cable(a, b)).unwrap();
        assert_eq!(rack.connect(cable(b, a)), Err(RackError::Cycle));
        rack.connect(cable(b, d)).unwrap();
        rack.connect(cable(d, a)).unwrap();
        assert_eq!(rack.order().unwrap(), [d, a, b]);
        assert_eq!(rack.connect(cable(b, a)), Err(RackError::Cycle));
        assert_eq!(rack.cables().count(), 3);
        rack.remove(d).unwrap();
        assert_eq!(rack.cables().collect::<Vec<_>>(), [cable(a, b)]);
    }

    #[test]
    fn fan_out_disconnect_is_local_to_one_edge() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Sine).unwrap();
        let a = rack.add(ModuleKind::Through).unwrap();
        let b = rack.add(ModuleKind::Output).unwrap();
        rack.connect(cable(source, a)).unwrap();
        rack.connect(cable(source, b)).unwrap();
        assert_eq!(rack.disconnect(cable(source, a)), Ok(()));
        assert_eq!(
            rack.disconnect(cable(source, a)),
            Err(RackError::UnknownCable)
        );
        assert_eq!(rack.cables().collect::<Vec<_>>(), [cable(source, b)]);
        rack.connect(cable(source, a)).unwrap();
        rack.remove(b).unwrap();
        assert_eq!(rack.cables().collect::<Vec<_>>(), [cable(source, a)]);
    }

    #[test]
    fn connection_validation_and_node_removal() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Sine).unwrap();
        let b = rack.add(ModuleKind::Output).unwrap();
        let c = rack.add(ModuleKind::Sine).unwrap();
        assert_eq!(rack.connect(cable(b, a)), Err(RackError::InvalidPort));
        let mut invalid = cable(a, c);
        invalid.destination.index = 9;
        assert_eq!(rack.connect(invalid), Err(RackError::InvalidPort));
        let mut wrong = cable(a, b);
        wrong.source.index = 1;
        assert_eq!(rack.connect(wrong), Err(RackError::InvalidPort));
        assert_eq!(rack.connect(cable(a, b)), Ok(()));
        assert_eq!(rack.connect(cable(a, b)), Err(RackError::DuplicateCable));
        assert_eq!(rack.connect(cable(c, b)), Ok(()));
        assert_eq!(
            rack.cables().collect::<Vec<_>>(),
            [cable(a, b), cable(c, b)]
        );
        rack.remove(a).unwrap();
        assert_eq!(rack.cables().collect::<Vec<_>>(), [cable(c, b)]);
        assert_eq!(rack.connect(cable(a, b)), Err(RackError::UnknownNode));
        rack.remove(b).unwrap();
        assert_eq!(rack.connect(cable(c, b)), Err(RackError::UnknownNode));
    }

    #[test]
    fn stable_identity_and_descriptors() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Sine).unwrap();
        let b = rack.add(ModuleKind::Output).unwrap();
        assert_eq!(a.get(), 1);
        assert_eq!(b.get(), 2);
        assert_eq!(rack.kind(a), Some(ModuleKind::Sine));
        assert_eq!(ModuleKind::Sine.descriptor().outputs, 1);
        assert_eq!(ModuleKind::Output.descriptor().inputs, 1);
        assert_eq!(rack.remove(a), Ok(ModuleKind::Sine));
        assert_eq!(rack.remove(a), Err(RackError::UnknownNode));
        assert_eq!(rack.kind(a), None);
        let c = rack.add(ModuleKind::Sine).unwrap();
        assert_eq!(c.get(), 3);
        assert_eq!(
            rack.nodes().collect::<Vec<_>>(),
            [(b, ModuleKind::Output), (c, ModuleKind::Sine)]
        );
    }

    #[test]
    fn capacity_and_id_overflow_are_non_destructive() {
        let mut rack = Rack::default();
        for _ in 0..MAX_NODES {
            rack.add(ModuleKind::Sine).unwrap();
        }
        assert_eq!(rack.add(ModuleKind::Output), Err(RackError::Full));
        assert_eq!(rack.nodes().count(), MAX_NODES);
        let mut exhausted = Rack {
            next_id: u32::MAX,
            ..Rack::default()
        };
        assert_eq!(exhausted.add(ModuleKind::Output), Err(RackError::Full));
        assert_eq!(exhausted.nodes().count(), 0);
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    fn edge(a: NodeId, b: NodeId, i: u8) -> Cable {
        Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: i },
        }
    }
    #[test]
    fn batch_matches_sequential_and_rolls_back_cycles_duplicates_and_bad_gains() {
        let mut base = Rack::default();
        let a = base.add(ModuleKind::Through).unwrap();
        let b = base.add(ModuleKind::Through).unwrap();
        let c = base.add(ModuleKind::Mixer).unwrap();
        let edges = [
            (edge(a, b, 0), -0.5),
            (edge(a, c, 0), 1.0),
            (edge(b, c, 1), 0.25),
        ];
        let mut sequential = base.clone();
        for (cable, gain) in edges {
            sequential.connect(cable).unwrap();
            sequential.set_cable_gain(cable, gain).unwrap();
        }
        base.connect_batch(&edges).unwrap();
        assert_eq!(base.order(), sequential.order());
        assert_eq!(
            base.cables().collect::<Vec<_>>(),
            sequential.cables().collect::<Vec<_>>()
        );
        assert_eq!(base.cable_gain(edges[0].0), Some(-0.5));
        let old = base.cables().collect::<Vec<_>>();
        assert_eq!(
            base.connect_batch(&[(edge(c, a, 0), 1.0)]),
            Err(RackError::Cycle)
        );
        assert_eq!(
            base.connect_batch(&[(edge(a, c, 2), 1.0), (edge(a, c, 0), 1.0)]),
            Err(RackError::DuplicateCable)
        );
        assert_eq!(
            base.connect_batch(&[(edge(a, c, 2), f64::NAN)]),
            Err(RackError::InvalidValue)
        );
        assert_eq!(base.cables().collect::<Vec<_>>(), old);
    }
}
