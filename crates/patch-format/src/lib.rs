//! Bounded version-one patch document checks; matches the web format.
//! No rendering, audio device, or external file access occurs during validation.
use serde::{Deserialize, Deserializer};
use signalweft_dsp::rack::{Cable, ModuleKind, NodeId, Port, Rack};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PATCH_BYTES: usize = 512 * 1024;
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
fn unique_controls<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<BTreeMap<String, f64>>, D::Error> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = BTreeMap<String, f64>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a control object with unique keys")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, f64>()? {
                if result.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate control key"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Unique).map(Some)
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub name: String,
    pub tags: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema: String,
    version: u32,
    metadata: Metadata,
    patch: Patch,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    next: u32,
    nodes: Vec<Node>,
    cables: Vec<Edge>,
    macros: Vec<Macro>,
    automation: Vec<Point>,
    #[serde(default, deserialize_with = "present")]
    transport: Option<TransportConfig>,
    #[serde(default, deserialize_with = "present")]
    midi: Option<Vec<MidiPoint>>,
    #[serde(default, deserialize_with = "present")]
    groups: Option<Vec<SubrackGroup>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubrackGroup {
    pub name: String,
    pub nodes: Vec<u32>,
    pub collapsed: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransportConfig {
    pub bpm: f64,
    pub playing: bool,
    pub changes: Vec<TempoChange>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TempoChange {
    pub ms: u32,
    pub bpm: f64,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MidiPoint {
    pub id: u32,
    pub ms: u32,
    pub status: u8,
    pub a: u8,
    pub b: u8,
    pub length: u8,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub time: Option<MidiTime>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MidiTime {
    pub numerator: u64,
    pub ppq: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: u32,
    pub code: usize,
    pub x: u32,
    pub y: u32,
    #[serde(default, deserialize_with = "present")]
    pub hz: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub bypassed: Option<bool>,
    #[serde(default, deserialize_with = "unique_controls")]
    pub controls: Option<BTreeMap<String, f64>>,
    #[serde(default, deserialize_with = "present")]
    pub asset: Option<AssetReference>,
    #[serde(default, deserialize_with = "present")]
    pub tuning: Option<String>,
    #[serde(default, rename = "keyMap", deserialize_with = "present")]
    pub key_map: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetReference {
    pub sha256: String,
    pub bytes: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: u32,
    pub out: u8,
    pub to: u32,
    #[serde(rename = "in")]
    pub input: u8,
    #[serde(default, deserialize_with = "present")]
    pub gain: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    pub color: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub label: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Macro {
    pub value: f64,
    pub mappings: Vec<Mapping>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub id: u32,
    pub parameter: u32,
    pub from: f64,
    pub to: f64,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub curve: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub invert: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub slot: usize,
    pub seconds: f64,
    pub value: f64,
}

fn valid_signal_label(v: &str) -> bool {
    (1..=64).contains(&v.chars().count())
        && !v.chars().any(|c| matches!(c, '\u{0}'..='\u{1f}'|'\u{7f}'..='\u{9f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

fn finite(v: f64, min: f64, max: f64) -> bool {
    v.is_finite() && (min..=max).contains(&v)
}
fn text_valid(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= max && !s.chars().any(|c| c <= '\u{1f}')
}
fn control(kind: ModuleKind, id: u32) -> Option<(f64, f64, bool)> {
    use ModuleKind::*;
    match (kind, id) {
        (
            Sine | Saw | Triangle | Pulse | Wavetable | HardSync | FrequencyModulation
            | PhaseModulation | Additive | Sub | Unison,
            0,
        ) => Some((40.0, 2000.0, true)),
        (MultiTap, 120 | 122 | 124 | 126) => Some((1.0, 2000.0, true)),
        (MultiTap, 121 | 123 | 125 | 127) => Some((-1.0, 1.0, true)),
        (MidiMono | PolySynth | MidiCc, 341) => Some((0., 65535., false)),
        (MidiMono | PolySynth | MidiCc, 342) => Some((0., 16., false)),
        (MidiMono, 343) => Some((0., 15., false)),
        (MidiMono, 731) => Some((0., 2., false)),
        (MidiMono, 735) => Some((0., 2., false)),
        (PolySynth, 732) => Some((0., 2., false)),
        (PolySynth, 733) => Some((0., 1., false)),
        (PolySynth, 734) => Some((1., 16., false)),
        (MidiMono | PolySynth, 344) => Some((-12., 12., false)),
        (MidiMono | PolySynth, 345) => Some((1., 128., false)),
        (MidiMono | PolySynth, 736) => Some((0., 127., false)),
        (MidiMono | PolySynth, 737) => Some((220., 880., false)),
        (MidiMono | PolySynth, 346 | 347) => Some((0., 127., false)),
        (CoupledStrings, 646 | 647) => Some((20., 4000., false)),
        (CoupledStrings, 648) => Some((0.05, 10., false)),
        (CoupledStrings, 649) => Some((0., 0.5, false)),
        (CoupledStrings, 650) => Some((0., 0.99, false)),
        (CoupledStrings, 651) => Some((0., 1., false)),
        (CoupledStrings, 652) => Some((0.25, 4., false)),
        (CoupledStrings, 653) => Some((-0.5, 0.5, false)),
        (StereoLatencyAlign, 641) => Some((0., 16384., false)),
        (SpectralFlux, 639) => Some((0.001, 1., false)),
        (SpectralFlux, 640) => Some((0., 500., false)),
        (StereoSpectralDelay, 630 | 631) => Some((0., 192000., false)),
        (StereoSpectralDelay, 632..=634) => Some((0., 16., false)),
        (StereoSpectralDelay, 635..=637) => Some((-0.9, 0.9, false)),
        (StereoSpectralDelay, 638) => Some((0., 1., true)),
        (StereoSpectralShift, 628) => Some((-64., 64., false)),
        (StereoSpectralShift, 629) => Some((0., 1., true)),
        (StereoSpectralHold, 624 | 625) => Some((0., 192000., false)),
        (StereoSpectralHold, 626) => Some((10., 2000., false)),
        (StereoSpectralHold, 627) => Some((0., 1., true)),
        (StereoVocoder, 617) => Some((0., 1., false)),
        (StereoVocoder, 618 | 619) => Some((80., 16000., false)),
        (StereoVocoder, 620) => Some((0.5, 12., false)),
        (StereoVocoder, 621 | 622) => Some((0., 2000., false)),
        (StereoVocoder, 623) => Some((0., 1., true)),
        (StereoSpectralMorph, 614 | 616) => Some((0., 1., true)),
        (StereoSpectralMorph, 615) => Some((0., 1., false)),
        (StereoSpectralGate, 609 | 610) => Some((-90., 0., false)),
        (StereoSpectralGate, 611 | 612) => Some((0., 2000., false)),
        (StereoSpectralGate, 613) => Some((0., 1., true)),
        (StereoSpectralBand, 604 | 605) => Some((0., 192000., false)),
        (StereoSpectralBand, 606) => Some((0., 4000., false)),
        (StereoSpectralBand, 607) => Some((0., 1., false)),
        (StereoSpectralBand, 608) => Some((0., 1., true)),
        (SampleCloud, 597) => Some((1., 100., false)),
        (SampleCloud, 598) => Some((10., 250., false)),
        (SampleCloud, 599 | 602) => Some((0., 1., true)),
        (SampleCloud, 600) => Some((0., 1., false)),
        (SampleCloud, 601) => Some((-24., 24., false)),
        (SampleCloud, 603) => Some((0., 65535., false)),
        (SampleScrub, 586 | 590) => Some((0., 1., true)),
        (SampleScrub, 587) => Some((-1., 1., true)),
        (SampleScrub, 588 | 589 | 591) => Some((0., 1., false)),
        (StereoAgc, 572) => Some((-40., -6., false)),
        (StereoAgc, 573 | 574) => Some((0., 24., false)),
        (StereoAgc, 575) => Some((1., 1000., false)),
        (StereoAgc, 576 | 577) => Some((0., 2000., false)),
        (StereoAgc, 578) => Some((0., 1., true)),
        (StereoAgc, 579) => Some((0., 1., false)),
        (FrequencyWidth, 568) => Some((20., 16000., true)),
        (FrequencyWidth, 569 | 570) => Some((0., 2., true)),
        (FrequencyWidth, 571) => Some((0., 1., true)),
        (StereoDcRemoval, 564 | 565) => Some((1., 100., true)),
        (StereoDcRemoval, 566) => Some((0., 3., false)),
        (StereoDcRemoval, 567) => Some((0., 1., true)),
        (StereoWaveshaper, 559) => Some((0.1, 20., true)),
        (StereoWaveshaper, 560) => Some((0., 1., true)),
        (StereoWaveshaper, 561) => Some((-1., 1., true)),
        (StereoWaveshaper, 562) => Some((0., 4., false)),
        (StereoWaveshaper, 563) => Some((0., 1., false)),
        (StereoDualShelf, 554 | 555) => Some((20., 16000., true)),
        (StereoDualShelf, 556 | 557) => Some((-18., 18., true)),
        (StereoDualShelf, 558) => Some((0., 1., true)),
        (StereoPeakingEq, 550) => Some((20., 16000., true)),
        (StereoPeakingEq, 551) => Some((0.5, 8., true)),
        (StereoPeakingEq, 552) => Some((-18., 18., true)),
        (StereoPeakingEq, 553) => Some((0., 1., true)),
        (StereoBandNotch, 546) => Some((20., 16000., true)),
        (StereoBandNotch, 547) => Some((0.5, 8., true)),
        (StereoBandNotch, 548 | 549) => Some((0., 1., true)),
        (StereoFlanger, 539) => Some((0.01, 10., true)),
        (StereoFlanger, 540) => Some((0.5, 5., true)),
        (StereoFlanger, 541) => Some((0., 0.75, true)),
        (StereoFlanger, 542 | 544) => Some((0., 1., true)),
        (StereoFlanger, 543) => Some((-0.9, 0.9, true)),
        (StereoFlanger, 545) => Some((0., 1., false)),
        (StereoPrecedence, 536) => Some((-40., 40., true)),
        (StereoPrecedence, 537 | 538) => Some((0., 1., true)),
        (RandomWalk, 532) => Some((0.01, 50., true)),
        (RandomWalk, 533) => Some((0., 1., true)),
        (RandomWalk, 534) => Some((0., 10., true)),
        (RandomWalk, 535) => Some((0., 65535., false)),
        (AhrEnvelope, 526..=528) => Some((0., 30., false)),
        (AhrEnvelope, 529) => Some((0.25, 4., false)),
        (AhrEnvelope, 530) => Some((0., 1., false)),
        (AhrEnvelope, 531) => Some((0., 2., false)),
        (SequentialSwitch, 523 | 524) => Some((0., 1., false)),
        (SequentialSwitch, 525) => Some((0., 2., false)),
        (VoltageSelector, 521) => Some((0., 0.1, true)),
        (VoltageSelector, 522) => Some((0., 1., false)),
        (PulseMeasurement, 519) => Some((0.01, 10., false)),
        (PulseMeasurement, 520) => Some((0., 1., false)),
        (TriggerDelay, 518) => Some((0., 2000., false)),
        (TriggerBurst, 515) => Some((1., 16., false)),
        (TriggerBurst, 516) => Some((1., 1000., false)),
        (TriggerBurst, 517) => Some((0., 1., false)),
        (StereoPeakRms, 511 | 512) => Some((0., 2000., true)),
        (StereoPeakRms, 513) => Some((1., 2000., true)),
        (StereoPeakRms, 514) => Some((0., 3., false)),
        (BipolarLogic, 508) => Some((0., 3., false)),
        (BipolarLogic, 509) => Some((-10., 10., true)),
        (BipolarLogic, 510) => Some((0., 2., true)),
        (ClockMultiplier, 506) => Some((1., 8., false)),
        (ClockMultiplier, 507) => Some((1., 8., false)),
        (RandomScaleStep, 502) => Some((0., 65535., false)),
        (RandomScaleStep, 503) => Some((1., 4095., false)),
        (RandomScaleStep, 504) => Some((-24., 24., false)),
        (RandomScaleStep, 505) => Some((1., 4., false)),
        (DualSampleHold, 499) => Some((0., 1., false)),
        (DualSampleHold, 500 | 501) => Some((-16., 16., false)),
        (StereoCrossfade, 497 | 498) => Some((0., 1., true)),
        (AsymmetricSlew, 494 | 495) => Some((0., 10., true)),
        (AsymmetricSlew, 496) => Some((0., 1., false)),
        (WindowComparator, 491) => Some((-10., 10., true)),
        (WindowComparator, 492) => Some((0., 10., true)),
        (WindowComparator, 493) => Some((0., 2., true)),
        (StereoRmsGate, 483) => Some((-80., 0., false)),
        (StereoRmsGate, 484) => Some((0., 24., false)),
        (StereoRmsGate, 485) => Some((1., 200., false)),
        (StereoRmsGate, 486 | 488) => Some((0., 2000., false)),
        (StereoRmsGate, 487) => Some((0., 1000., false)),
        (StereoRmsGate, 489) => Some((0., 1., true)),
        (StereoRmsGate, 490) => Some((0., 1., false)),
        (StereoTransientShaper, 477 | 478) => Some((-1., 1., true)),
        (StereoTransientShaper, 479) => Some((0., 1., true)),
        (StereoTransientShaper, 480) => Some((0.1, 10., false)),
        (StereoTransientShaper, 481) => Some((15., 200., false)),
        (StereoTransientShaper, 482) => Some((0., 1., false)),
        (StereoTiltEq, 474) => Some((20., 12000., true)),
        (StereoTiltEq, 475) => Some((-24., 24., true)),
        (StereoTiltEq, 476) => Some((0., 1., true)),
        (StereoFilterMorph, 469) => Some((20., 16000., true)),
        (StereoFilterMorph, 470) => Some((0.5, 4., true)),
        (StereoFilterMorph, 471..=473) => Some((0., 1., true)),
        (StereoPhaser, 463) => Some((0.01, 10., true)),
        (StereoPhaser, 464) => Some((100., 4000., true)),
        (StereoPhaser, 465) => Some((0., 3., true)),
        (StereoPhaser, 466 | 468) => Some((0., 1., true)),
        (StereoPhaser, 467) => Some((-0.85, 0.85, true)),
        (TunedComb, 458) => Some((20., 4000., true)),
        (TunedComb, 459) => Some((-1., 1., true)),
        (TunedComb, 460) => Some((-0.95, 0.95, true)),
        (TunedComb, 461) => Some((0., 0.99, true)),
        (TunedComb, 462) => Some((0., 1., true)),
        (StereoTremoloPan, 452) => Some((0., 1., false)),
        (StereoTremoloPan, 453) => Some((0.01, 20., true)),
        (StereoTremoloPan, 454 | 457) => Some((0., 1., true)),
        (StereoTremoloPan, 455) => Some((0., 2., false)),
        (StereoTremoloPan, 456) => Some((0., 5., false)),
        (StereoChorus, 446) => Some((0.01, 10., true)),
        (StereoChorus, 447) => Some((12.5, 35., true)),
        (StereoChorus, 448) => Some((0., 12., true)),
        (StereoChorus, 449 | 451) => Some((0., 1., true)),
        (StereoChorus, 450) => Some((-0.8, 0.8, true)),
        (CrossFeedbackDelay, 438 | 439) => Some((1., 2000., false)),
        (CrossFeedbackDelay, 440) => Some((0., 0.95, false)),
        (CrossFeedbackDelay, 441 | 444 | 445) => Some((0., 1., false)),
        (CrossFeedbackDelay, 442) => Some((0., 0.99, false)),
        (CrossFeedbackDelay, 443) => Some((-0.85, 0.85, false)),
        (DuckingStereoDelay, 428 | 429) => Some((1., 2000., false)),
        (DuckingStereoDelay, 430) => Some((-0.95, 0.95, false)),
        (DuckingStereoDelay, 431) => Some((0., 0.99, false)),
        (DuckingStereoDelay, 432) => Some((0., 1., false)),
        (DuckingStereoDelay, 433) => Some((-80., 0., false)),
        (DuckingStereoDelay, 434) => Some((0., 60., false)),
        (DuckingStereoDelay, 435 | 436) => Some((0., 2., false)),
        (DuckingStereoDelay, 437) => Some((0., 1., false)),
        (AnalyticMorph, 423) => Some((20., 20000., true)),
        (AnalyticMorph, 424) => Some((0., 3., true)),
        (AnalyticMorph, 425) => Some((0.05, 0.95, true)),
        (AnalyticMorph, 426 | 427) => Some((0., 1., true)),
        (QuadratureOscillator, 419) => Some((20., 20000., false)),
        (QuadratureOscillator, 420 | 421) => Some((0., 1., false)),
        (SubharmonicDivider, 415) => Some((2., 16., false)),
        (SubharmonicDivider, 416) => Some((0.001, 1., false)),
        (SubharmonicDivider, 417) => Some((0.01, 2., false)),
        (SubharmonicDivider, 418) => Some((0., 1., false)),
        (Crusher, 409) => Some((2., 24., false)),
        (Crusher, 410) => Some((1., 1024., false)),
        (Crusher, 411 | 412 | 414) => Some((0., 1., false)),
        (Crusher, 413) => Some((0., 65535., false)),
        (StereoExciter, 403) => Some((80., 10000., false)),
        (StereoExciter, 404) => Some((0.1, 8., false)),
        (StereoExciter, 405..=408) => Some((0., 1., false)),
        (ModalPercussion, 389) => Some((20., 2000., false)),
        (ModalPercussion, 390..=393) => Some((0.5, 12., false)),
        (ModalPercussion, 394..=397) => Some((0.01, 10., false)),
        (ModalPercussion, 398..=402) => Some((0., 1., false)),
        (DrivenWaveguide, 383) => Some((20., 4000., false)),
        (DrivenWaveguide, 384) => Some((0., 0.98, false)),
        (DrivenWaveguide, 385) => Some((0., 0.99, false)),
        (DrivenWaveguide, 386) => Some((0.1, 8., false)),
        (DrivenWaveguide, 387) => Some((0., 1., false)),
        (DrivenWaveguide, 388) => Some((0., 1., false)),
        (DrivenWaveguide, 645) => Some((0., 500., false)),
        (PluckedString, 642) => Some((0.05, 0.95, false)),
        (PluckedString, 643) => Some((0., 1., false)),
        (PluckedString, 644) => Some((0., 0.95, false)),
        (PluckedString, 378) => Some((20., 4000., false)),
        (PluckedString, 379) => Some((0.05, 10., false)),
        (PluckedString, 380) => Some((0., 0.99, false)),
        (PluckedString, 381) => Some((0., 1., false)),
        (PluckedString, 382) => Some((0., 65535., false)),
        (StereoDiffusion, 374) => Some((0.25, 2., false)),
        (StereoDiffusion, 375) => Some((-0.85, 0.85, false)),
        (StereoDiffusion, 376) => Some((1., 4., false)),
        (StereoDiffusion, 377) => Some((0., 1., false)),
        (DynamicEq, 367) => Some((20., 16000., false)),
        (DynamicEq, 368) => Some((0.5, 12., false)),
        (DynamicEq, 369) => Some((-80., 0., false)),
        (DynamicEq, 370) => Some((1., 48., false)),
        (DynamicEq, 371) => Some((-18., 18., false)),
        (DynamicEq, 372 | 373) => Some((0., 2., false)),
        (StereoDeEsser, 361) => Some((500., 12000., false)),
        (StereoDeEsser, 362) => Some((-80., 0., false)),
        (StereoDeEsser, 363) => Some((1., 20., false)),
        (StereoDeEsser, 364 | 365) => Some((0., 2., false)),
        (StereoDeEsser, 366) => Some((0., 36., false)),
        (StereoExpander, 354) => Some((-80., 0., false)),
        (StereoExpander, 355) => Some((1., 20., false)),
        (StereoExpander, 356) => Some((0., 24., false)),
        (StereoExpander, 357 | 358) => Some((0., 2., false)),
        (StereoExpander, 359) => Some((0., 80., false)),
        (StereoExpander, 360) => Some((0., 1., false)),
        (Calibration, 350) => Some((0., 1., false)),
        (Calibration, 351) => Some((20., 20000., false)),
        (Calibration, 352) => Some((0., 1., false)),
        (Calibration, 353) => Some((0., 3., false)),
        (MidiOutput, 348) => Some((0., 15., false)),
        (MidiOutput, 349) => Some((1., 127., false)),
        (MidiCc, 337) => Some((0., 15., false)),
        (MidiCc, 338) => Some((0., 119., false)),
        (MidiCc, 339 | 340) => Some((-10., 10., false)),
        (Cellular, 326..=333) => Some((0., 255., false)),
        (Cellular, 334) => Some((0., 7., false)),
        (Cellular, 335) => Some((0.001, 2., false)),
        (Cellular, 336) => Some((0., 1., false)),
        (PatternSequencer, 700 | 701) => Some((0., 3., false)),
        (ClockDivision, 720 | 721) => Some((1., 64., false)),
        (ClockDivision, 722) => Some((500., 750., false)),
        (ClockDivision, 723) => Some((0., 999., false)),
        (TransportBar, 724) => Some((1., 32., false)),
        (EuclideanGate, 725) => Some((1., 64., false)),
        (EuclideanGate, 726) => Some((0., 64., false)),
        (EuclideanGate, 727) => Some((0., 63., false)),
        (EuclideanGate, 728) => Some((0.00001, 1., false)),
        (EuclideanGate, 729) => Some((0., 64., false)),
        (EuclideanGate, 730) => Some((0., 63., false)),
        (PatternSequencer, 702 | 703) => Some((0., 255., false)),
        (PatternSequencer, 704..=719) => Some((0., 0.5, false)),
        (PatternSequencer, 266 | 268 | 269) => Some((1., 8., false)),
        (PatternSequencer, 267) => Some((0., 3., false)),
        (PatternSequencer, 270..=277) => Some((-4., 4., false)),
        (PatternSequencer, 278..=285) => Some((0., 1., false)),
        (PatternSequencer, 286..=293) => Some((0.001, 2., false)),
        (PatternSequencer, 294..=301) => Some((0., 2., false)),
        (PatternSequencer, 302..=309) => Some((1., 8., false)),
        (PatternSequencer, 310..=317) => Some((0., 100., false)),
        (PatternSequencer, 318..=325) => Some((0., 4., false)),
        (PatternSequencer, 205) => Some((1., 8., false)),
        (PatternSequencer, 206..=213) => Some((-4., 4., false)),
        (PatternSequencer, 214..=221) => Some((0., 1., false)),
        (PatternSequencer, 246..=253) => Some((0., 100., false)),
        (PatternSequencer, 254..=261) => Some((0., 4., false)),
        (PatternSequencer, 263) => Some((0., 8., false)),
        (PatternSequencer, 264 | 265) => Some((1., 8., false)),
        (PatternSequencer, 262) => Some((0., 65535., false)),
        (PatternSequencer, 238..=245) => Some((1., 8., false)),
        (PatternSequencer, 230..=237) => Some((0., 2., false)),
        (PatternSequencer, 222..=229) => Some((0.001, 2., false)),
        (PolySample, 595) => Some((-1., 1., false)),
        (PolySample, 596) => Some((0., 1., false)),
        (PolySample, 594) => Some((0.25, 4., false)),
        (PolySample, 592 | 593) => Some((0., 2000., false)),
        (PolySample, 200) => Some((1., 16., false)),
        (PolySample, 202) => Some((1., 64., false)),
        (PolySample, 203) => Some((-24., 24., true)),
        (PolySample, 204) => Some((0., 1., true)),
        (PolySample, 201) => Some((0., 1., true)),
        (SamplePlayer, 194..=196) => Some((0., 1., false)),
        (SamplePlayer, 582) => Some((-24., 24., false)),
        (SamplePlayer, 585) => Some((0., 2000., false)),
        (SamplePlayer, 580 | 583 | 584) | (PolySample, 581) => Some((0., 1., false)),
        (SamplePlayer, 198) => Some((0., 1., false)),
        (SamplePlayer, 199) => Some((0., 2., false)),
        (SamplePlayer, 197) => Some((0., 0.25, false)),
        (StereoBalance, 191) => Some((-1., 1., true)),
        (StereoBalance, 192) => Some((20., 400., true)),
        (StereoBalance, 193) => Some((0., 1., true)),
        (NoiseGate, 185) => Some((0.001, 1., true)),
        (NoiseGate, 186) => Some((0., 0.95, true)),
        (NoiseGate, 187) => Some((0., 1., false)),
        (NoiseGate, 188 | 189) => Some((0., 2., false)),
        (NoiseGate, 190) => Some((0., 1., true)),
        (MultibandLimiter, 177) => Some((20., 800., true)),
        (MultibandLimiter, 178) => Some((1200., 3200., true)),
        (MultibandLimiter, 179..=182) => Some((0.01, 1., false)),
        (MultibandLimiter, 183) => Some((0., 2., false)),
        (MultibandLimiter, 184) => Some((0., 1., false)),
        (StereoCompressor, 171) => Some((0.001, 1.0, false)),
        (StereoCompressor, 172) => Some((1.0, 20.0, false)),
        (StereoCompressor, 173 | 174) => Some((0.0, 2.0, false)),
        (StereoCompressor, 175) => Some((0.0, 4.0, false)),
        (StereoCompressor, 176) => Some((0.0, 1.0, false)),
        (Spring, 166) => Some((0.0, 0.8, true)),
        (Spring, 167) => Some((0.0, 0.9, true)),
        (Spring, 168) => Some((0.0, 0.95, true)),
        (Spring, 169) => Some((0.0, 1.0, true)),
        (Reverb, 157) => Some((0.5, 1.5, false)),
        (Reverb, 158 | 162) => Some((0.0, 1.0, true)),
        (Reverb, 159) => Some((0.0, 0.95, true)),
        (Reverb, 160) => Some((0.1, 30.0, false)),
        (Reverb, 161) => Some((0.0, 0.99, false)),
        (Reverb, 163) => Some((0.0, 1.0, true)),
        (Reverb, 164) => Some((0.0, 4.0, true)),
        (Reverb, 170) => Some((0.0, 1.0, false)),
        (Reverb, 165) => Some((0.03, 2.0, true)),
        (Granular, 152) => Some((5.0, 200.0, false)),
        (Granular, 153) => Some((-12.0, 12.0, true)),
        (Granular, 154) => Some((0.0, 1.0, true)),
        (Granular, 155) => Some((0.0, 2.0, false)),
        (Granular, 156) => Some((0.0, 1.0, false)),
        (FrequencyShift, 150) => Some((-2000.0, 2000.0, true)),
        (FrequencyShift, 151) => Some((0.0, 1.0, true)),
        (PitchShift, 147) => Some((-12.0, 12.0, true)),
        (PitchShift, 148) => Some((20.0, 80.0, false)),
        (PitchShift, 149) => Some((0.0, 1.0, true)),
        (SpectralFreeze, 145) => Some((10.0, 1000.0, true)),
        (SpectralFreeze, 146) => Some((0.0, 1.0, true)),
        (WowFlutter, 139) => Some((5.0, 20.0, true)),
        (WowFlutter, 140) => Some((0.1, 2.0, true)),
        (WowFlutter, 141) => Some((0.0, 3.0, true)),
        (WowFlutter, 142) => Some((2.0, 20.0, true)),
        (WowFlutter, 143..=144) => Some((0.0, 1.0, true)),
        (ReverseEcho, 135) => Some((50.0, 2000.0, false)),
        (ReverseEcho, 136) => Some((0.0, 10.0, false)),
        (ReverseEcho, 137) => Some((-0.9, 0.9, true)),
        (ReverseEcho, 138) => Some((0.0, 1.0, true)),
        (MultiTap, 129) => Some((20.0, 300.0, true)),
        (MultiTap, 130) => Some((0.0, 2.0, false)),
        (MultiTap, 131..=134) => Some((0.0, 10.0, false)),
        (MultiTap, 128) => Some((0.0, 1.0, true)),
        (Rotary, 117) => Some((0.1, 12.0, true)),
        (Rotary, 118..=119) => Some((0.0, 1.0, true)),
        (Cabinet, 112) => Some((20.0, 300.0, true)),
        (Cabinet, 113) => Some((1000.0, 3200.0, true)),
        (Cabinet, 114) => Some((100.0, 800.0, true)),
        (Cabinet, 115..=116) => Some((0.0, 1.0, true)),
        (Convolver, 111) => Some((0.0, 1.0, true)),
        (Amp, 105) => Some((0.1, 20.0, true)),
        (Amp, 106..=109) => Some((0.0, 2.0, true)),
        (Amp, 110) => Some((0.0, 1.0, true)),
        (Tape, 100) => Some((0.1, 20.0, true)),
        (Tape, 101) => Some((-0.3, 0.3, true)),
        (Tape, 102..=104) => Some((0.0, 1.0, true)),
        (DiodeShaper, 99) => Some((-1.0, 1.0, false)),
        (Waveshape, 98) => Some((0.0, 3.0, false)),
        (Waveshape | Wavefold | DiodeShaper, 17) => Some((0.0, 1.0, false)),
        (Waveshape | Wavefold | DiodeShaper, 18) => Some((0.1, 20.0, false)),
        (Waveshape | Wavefold | DiodeShaper, 19) => Some((0.0, 1.0, false)),
        (Adsr | DualEnvelope | SegmentEnvelope, 55) | (DualEnvelope, 57) => {
            Some((0.01, 1.0, false))
        }
        (Adsr | DualEnvelope | SegmentEnvelope, 56) | (DualEnvelope, 58) => Some((0.0, 1.0, false)),
        (Adsr | DualEnvelope, 43 | 44 | 47) => Some((0.0, 1.0, false)),
        (Adsr | DualEnvelope, 45 | 46 | 48) => Some((0.0, 30.0, false)),
        (DualEnvelope, 49 | 50 | 53) => Some((0.0, 1.0, false)),
        (DualEnvelope, 51 | 52 | 54) => Some((0.0, 30.0, false)),
        (TransientShaper, 95 | 96) => Some((-1.0, 1.0, true)),
        (TransientShaper, 97) => Some((0.0, 1.0, true)),
        (Multiband, 84) => Some((20.0, 800.0, true)),
        (Multiband, 85) => Some((1200.0, 3200.0, true)),
        (Multiband, 86 | 88 | 90) => Some((0.001, 1.0, false)),
        (Multiband, 87 | 89 | 91) => Some((1.0, 20.0, false)),
        (Multiband, 92) => Some((0.0, 1.0, true)),
        (Multiband, 93 | 94) => Some((0.0, 2.0, false)),
        (Crossover, 83) => Some((5.0, 3200.0, true)),
        (Formant, 80) => Some((0.0, 4.0, false)),
        (Formant, 81) => Some((-1.0, 1.0, true)),
        (Formant, 82) => Some((0.0, 1.0, true)),
        (ResonatorBank, 74..=77) => Some((5.0, 3500.0, true)),
        (ResonatorBank, 78..=79) => Some((0.0, 1.0, true)),
        (ResonatorPair, 70 | 72) => Some((5.0, 3500.0, true)),
        (ResonatorPair, 71 | 73) => Some((0.5, 12.0, true)),
        (Ladder, 67) => Some((5.0, 3200.0, true)),
        (Ladder, 68) => Some((0.0, 3.5, true)),
        (Ladder, 69) => Some((0.0, 2.0, false)),
        (Rectifier, 64) => Some((0.0, 2.0, false)),
        (Comparator, 65) => Some((-10.0, 10.0, true)),
        (Comparator, 66) => Some((0.0, 2.0, true)),
        (LevelDetector, 62..=63) => Some((1.0, 1000.0, true)),
        (TransientDetector, 59) => Some((0.005, 1.0, true)),
        (TransientDetector, 60) => Some((0.0, 1000.0, true)),
        (TransientDetector, 61) => Some((1.0, 20.0, true)),
        (SegmentEnvelope, 41) => Some((0.0, 1.0, false)),
        (SegmentEnvelope, 42) => Some((0.0, 2.0, false)),
        (SegmentEnvelope, 32) => Some((1.0, 4.0, false)),
        (SegmentEnvelope, 33 | 35 | 37 | 39) => Some((0.0, 30.0, false)),
        (SegmentEnvelope, 34 | 36 | 38 | 40) => Some((0.0, 1.0, false)),
        (RandomStep | RandomSmooth | RandomTrigger, 28) => Some((0.01, 40.0, true)),
        (RandomStep | RandomSmooth | RandomTrigger, 29) => Some((0.0, 65535.0, false)),
        (RandomTrigger, 30) => Some((0.0, 1.0, true)),
        (RandomTrigger, 31) => Some((1.0, 20.0, true)),
        (StereoMatrix, 24..=27) => Some((-2.0, 2.0, true)),
        (Unison, 22) => Some((1.0, 7.0, true)),
        (Unison, 23) => Some((0.0, 100.0, true)),
        (Sine | Additive | Sub | FrequencyModulation, 21) => Some((0.0, 1.0, true)),
        (Sub, 20) => Some((1.0, 3.0, true)),
        (Additive, 16) => Some((1.0, 16.0, true)),
        (PhaseModulation, 14) => Some((-1.0, 1.0, true)),
        (PhaseModulation, 15) => Some((0.0, 4.0, true)),
        (FrequencyModulation, 422) => Some((-20000., 20000., true)),
        (FrequencyModulation, 13) => Some((0.0, 2000.0, true)),
        (Wavetable, 12) => Some((0.0, 1.0, true)),
        (Pulse, 1) => Some((0.01, 0.99, true)),
        (Gain, 2) | (Vca, 5) => Some((0.0, 2.0, true)),
        (Gain, 3) => Some((0.0, 1.0, false)),
        (Constant, 4) => Some((-10.0, 10.0, true)),
        (LowPass | HighPass | BandPass | Notch | AllPass, 6) => Some((5.0, 3500.0, true)),
        (LowPass | HighPass | BandPass | Notch | AllPass, 7) => Some((0.5, 12.0, true)),
        (LinearSweep, 8 | 9) => Some((1.0, 3500.0, false)),
        (LinearSweep, 10) => Some((0.02, 10.0, false)),
        (StereoWidth, 11) => Some((0.0, 2.0, true)),
        _ => None,
    }
}

/// Only produced by the complete bounded validator. Borrowed fields preserve
/// authored identity; callers cannot mutate the validated document in place.
pub struct ValidatedPatch {
    metadata: Metadata,
    patch: Patch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchFeature {
    Frequency,
    Controls,
    Bypass,
    Asset,
    Tuning,
    KeyboardMap,
    Macro,
    Automation,
    Transport,
    Midi,
    Groups,
    CablePresentation,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TopologyError {
    Unsupported(Vec<PatchFeature>),
    NodeLimit,
    Invalid,
}
/// Current portable native subset. Macro target support is additionally
/// validated during plan preparation, not inferred from feature presence alone.
pub const NATIVE_PORTABLE_FEATURES: &[PatchFeature] = &[
    PatchFeature::Frequency,
    PatchFeature::Controls,
    PatchFeature::Tuning,
    PatchFeature::KeyboardMap,
    PatchFeature::Transport,
    PatchFeature::Midi,
    PatchFeature::Bypass,
    PatchFeature::CablePresentation,
    PatchFeature::Macro,
    PatchFeature::Automation,
];
pub struct PreparedTopology {
    pub rack: Rack,
    pub ids: BTreeMap<u32, NodeId>,
    pub positions: BTreeMap<NodeId, (u32, u32)>,
}
impl ValidatedPatch {
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    pub fn next(&self) -> u32 {
        self.patch.next
    }
    pub fn nodes(&self) -> &[Node] {
        &self.patch.nodes
    }
    pub fn cables(&self) -> &[Edge] {
        &self.patch.cables
    }
    pub fn macros(&self) -> &[Macro] {
        &self.patch.macros
    }
    pub fn automation(&self) -> &[Point] {
        &self.patch.automation
    }
    pub fn transport(&self) -> Option<&TransportConfig> {
        self.patch.transport.as_ref()
    }
    pub fn midi(&self) -> Option<&[MidiPoint]> {
        self.patch.midi.as_deref()
    }
    pub fn groups(&self) -> Option<&[SubrackGroup]> {
        self.patch.groups.as_deref()
    }

    /// Build a detached topology only after the caller explicitly declares
    /// which authored features it can preserve/prepare. A missing capability
    /// never turns into a default setting or an accidental file load.
    pub fn build_topology(
        &self,
        max_nodes: usize,
        supported: &[PatchFeature],
    ) -> Result<PreparedTopology, TopologyError> {
        let missing = self
            .features()
            .into_iter()
            .filter(|f| !supported.contains(f))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(TopologyError::Unsupported(missing));
        }
        if self.nodes().len() > max_nodes || max_nodes > 256 {
            return Err(TopologyError::NodeLimit);
        }
        let mut rack = Rack::default();
        let mut ids = BTreeMap::new();
        let mut positions = BTreeMap::new();
        for n in self.nodes() {
            let kind = *ModuleKind::ALL.get(n.code).ok_or(TopologyError::Invalid)?;
            let id = rack.add(kind).map_err(|_| TopologyError::Invalid)?;
            if ids.insert(n.id, id).is_some() {
                return Err(TopologyError::Invalid);
            }
            positions.insert(id, (n.x, n.y));
        }
        let mut cables = Vec::with_capacity(self.cables().len());
        for e in self.cables() {
            let from = *ids.get(&e.from).ok_or(TopologyError::Invalid)?;
            let to = *ids.get(&e.to).ok_or(TopologyError::Invalid)?;
            cables.push((
                Cable {
                    source: Port {
                        node: from,
                        index: e.out,
                    },
                    destination: Port {
                        node: to,
                        index: e.input,
                    },
                },
                e.gain.unwrap_or(1.),
            ));
        }
        rack.connect_batch(&cables)
            .map_err(|_| TopologyError::Invalid)?;
        Ok(PreparedTopology {
            rack,
            ids,
            positions,
        })
    }
    /// Explicit authored feature inventory; no implication that a client supports it.
    pub fn features(&self) -> Vec<PatchFeature> {
        use PatchFeature::*;
        let mut result = Vec::new();
        let ns = &self.patch.nodes;
        for (present, feature) in [
            (ns.iter().any(|n| n.hz.is_some()), Frequency),
            (ns.iter().any(|n| n.controls.is_some()), Controls),
            (ns.iter().any(|n| n.bypassed.is_some()), Bypass),
            (ns.iter().any(|n| n.asset.is_some()), Asset),
            (ns.iter().any(|n| n.tuning.is_some()), Tuning),
            (ns.iter().any(|n| n.key_map.is_some()), KeyboardMap),
            (
                self.patch
                    .macros
                    .iter()
                    .any(|m| m.value != 0. || !m.mappings.is_empty()),
                Macro,
            ),
            (!self.patch.automation.is_empty(), Automation),
            (self.patch.transport.is_some(), Transport),
            (self.patch.midi.is_some(), Midi),
            (self.patch.groups.is_some(), Groups),
            (
                self.patch
                    .cables
                    .iter()
                    .any(|e| e.color.is_some() || e.label.is_some()),
                CablePresentation,
            ),
        ] {
            if present {
                result.push(feature);
            }
        }
        result
    }
}
/// Explicitly interpret a minimal, balanced two-cable stereo patch as the
/// first-party fixed effect's authored gain. This is parameter conversion,
/// NOT arbitrary graph hosting or signal-equivalent rack rendering.
pub fn fixed_stereo_gain(doc: &ValidatedPatch) -> Option<f64> {
    if !doc.features().is_empty() || doc.nodes().len() != 2 || doc.cables().len() != 2 {
        return None;
    }
    let source = doc
        .nodes()
        .iter()
        .find(|n| ModuleKind::ALL.get(n.code) == Some(&ModuleKind::StereoInput))?;
    let sink = doc
        .nodes()
        .iter()
        .find(|n| ModuleKind::ALL.get(n.code) == Some(&ModuleKind::StereoOutput))?;
    let mut gains = [None; 2];
    for edge in doc.cables() {
        if edge.from != source.id || edge.to != sink.id || edge.out != edge.input || edge.out > 1 {
            return None;
        }
        let gain = edge.gain.unwrap_or(1.0);
        if !(0.0..=0.2).contains(&gain) || gains[usize::from(edge.out)].replace(gain).is_some() {
            return None;
        }
    }
    let [Some(left), Some(right)] = gains else {
        return None;
    };
    (left == right).then_some(left)
}

pub fn validate(raw: &str) -> Result<Metadata, &'static str> {
    decode(raw).map(|d| d.metadata)
}
pub fn decode(raw: &str) -> Result<ValidatedPatch, &'static str> {
    if raw.len() > MAX_PATCH_BYTES {
        return Err("patch exceeds size limit");
    }
    let doc: Document = serde_json::from_str(raw).map_err(|_| "invalid patch JSON")?;
    if doc.schema != "signalweft.patch" || doc.version != 1 {
        return Err("unsupported patch schema");
    }
    let mut metadata = doc.metadata;
    metadata.name = metadata.name.trim().into();
    if !text_valid(&metadata.name, 80) || metadata.tags.len() > 12 {
        return Err("invalid metadata");
    }
    let mut seen = BTreeSet::new();
    metadata.tags = metadata
        .tags
        .into_iter()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty() && seen.insert(t.clone()))
        .collect();
    if metadata.tags.iter().any(|t| !text_valid(t, 32)) {
        return Err("invalid tags");
    }
    let p = doc.patch;
    if !(1..=1_000_000_000).contains(&p.next)
        || p.nodes.len() > 256
        || p.cables.len() > 1024
        || p.macros.len() != 4
        || p.automation.len() > 128
    {
        return Err("invalid rack limits");
    }
    let mut rack = Rack::default();
    let mut nodes = BTreeMap::new();
    for n in &p.nodes {
        let kind = *ModuleKind::ALL.get(n.code).ok_or("unknown module")?;
        if n.id == 0 || n.id >= p.next || n.x > 8192 || n.y > 8192 || nodes.contains_key(&n.id) {
            return Err("invalid module");
        }
        if n.bypassed.is_some() && kind.bypass_channels() == 0 {
            return Err("invalid module bypass");
        }
        if n.hz
            .is_some_and(|v| control(kind, 0).is_none() || !finite(v, 40.0, 2000.0))
        {
            return Err("invalid frequency");
        }
        if let Some(asset) = &n.asset
            && (!matches!(
                kind,
                ModuleKind::SamplePlayer
                    | ModuleKind::PolySample
                    | ModuleKind::SampleScrub
                    | ModuleKind::SampleCloud
                    | ModuleKind::Convolver
                    | ModuleKind::Wavetable
            ) || asset.sha256.len() != 64
                || !asset
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || !(12..=signalweft_dsp::sample::MAX_WAV_BYTES).contains(&asset.bytes))
        {
            return Err("invalid sample asset reference");
        }
        if let Some(text) = &n.tuning
            && (!matches!(kind, ModuleKind::MidiMono | ModuleKind::PolySynth)
                || text.len() > 4096
                || signalweft_dsp::tuning::Tuning::parse_scala(text).is_err())
        {
            return Err("invalid authored tuning");
        }
        if let Some(map) = &n.key_map {
            if !matches!(kind, ModuleKind::MidiMono | ModuleKind::PolySynth)
                || map.is_empty()
                || map.len() > 1024
            {
                return Err("invalid keyboard map");
            }
            let mut scale = if let Some(text) = &n.tuning {
                signalweft_dsp::tuning::Tuning::parse_scala(text)
                    .map_err(|_| "invalid authored tuning")?
            } else {
                let divisions = n
                    .controls
                    .as_ref()
                    .and_then(|c| c.get("345"))
                    .copied()
                    .unwrap_or(12.);
                if !(1.0..=128.).contains(&divisions) || divisions.fract() != 0. {
                    return Err("invalid authored tuning");
                }
                signalweft_dsp::tuning::Tuning::equal_divisions(divisions as usize)
                    .ok_or("invalid authored tuning")?
            };
            if !scale.set_key_map(map) {
                return Err("invalid keyboard map");
            }
        }
        for (key, &value) in n.controls.iter().flatten() {
            let id = key.parse::<u32>().map_err(|_| "invalid control")?;
            let (min, max, _) = control(kind, id).ok_or("unknown control")?;
            if id.to_string() != *key
                || !finite(value, min, max)
                || (matches!(
                    id,
                    3 | 17
                        | 41
                        | 156
                        | 170
                        | 176
                        | 184
                        | 194
                        | 198
                        | 336
                        | 350
                        | 360
                        | 388
                        | 407
                        | 412
                        | 437
                        | 445
                        | 452
                        | 482
                        | 490
                        | 496
                        | 499
                        | 517
                        | 520
                        | 522
                        | 523
                        | 524
                        | 530
                        | 545
                        | 563
                        | 579
                        | 580
                        | 581
                        | 583
                        | 584
                        | 591
                        | 607
                        | 615
                        | 617
                        | 651
                ) && value != 0.0
                    && value != 1.0)
                || (matches!(
                    id,
                    29 | 32 | 42 | 64 | 69 | 80 | 98 | 130..=134 | 155 | 199 | 200 | 202 | 205 | 238..=269 | 302..=334 | 337 | 338 | 341..=343 | 345..=349 | 353 | 376 | 382 | 409 | 410 | 413 | 415 | 455 | 456 | 502..=505 | 506..=507 | 508 | 514 | 515 | 525 | 531 | 535 | 562 | 566 | 603 | 628 | 632..=634 | 641 | 700..=703 | 720..=727 | 729..=734 | 736
                ) && value.fract() != 0.0)
            {
                return Err("invalid control");
            }
        }
        let id = rack.add(kind).map_err(|_| "rack full")?;
        nodes.insert(n.id, (id, kind));
    }
    if let Some(groups) = &p.groups {
        if groups.len() > 32 {
            return Err("too many subrack groups");
        }
        let mut names = BTreeSet::new();
        let mut members = BTreeSet::new();
        for group in groups {
            if !valid_signal_label(&group.name)
                || !names.insert(group.name.as_str())
                || !(2..=256).contains(&group.nodes.len())
                || group
                    .nodes
                    .iter()
                    .any(|id| !nodes.contains_key(id) || !members.insert(*id))
            {
                return Err("invalid subrack group");
            }
            // Collapsed is display metadata; both values preserve the same DSP topology.
            let _collapsed = group.collapsed;
        }
    }
    let mut edges = Vec::with_capacity(p.cables.len());
    for edge in &p.cables {
        if edge
            .color
            .as_deref()
            .is_some_and(|v| !matches!(v, "amber" | "mint" | "sky" | "violet" | "rose" | "slate"))
            || edge.label.as_ref().is_some_and(|v| !valid_signal_label(v))
        {
            return Err("invalid cable presentation");
        }
        let from = nodes.get(&edge.from).ok_or("unknown source")?.0;
        let to = nodes.get(&edge.to).ok_or("unknown destination")?.0;
        let cable = Cable {
            source: Port {
                node: from,
                index: edge.out,
            },
            destination: Port {
                node: to,
                index: edge.input,
            },
        };
        edges.push((cable, edge.gain.unwrap_or(1.0)));
    }
    rack.connect_batch(&edges).map_err(|_| "invalid cable")?;
    let mut mappings = BTreeSet::new();
    for bank in &p.macros {
        if !finite(bank.value, 0.0, 1.0) || bank.mappings.len() > 64 {
            return Err("invalid macro");
        }
        for m in &bank.mappings {
            let kind = nodes.get(&m.id).ok_or("unknown macro module")?.1;
            let (lo, hi, automatable) =
                control(kind, m.parameter).ok_or("unknown macro control")?;
            let _invert = m.invert; // either boolean is supported; serde rejects other types
            if !automatable
                || m.curve
                    .as_deref()
                    .is_some_and(|v| !matches!(v, "linear" | "ease-in" | "ease-out" | "smoothstep"))
                || !finite(m.from, lo, hi)
                || !finite(m.to, lo, hi)
                || !mappings.insert((m.id, m.parameter))
            {
                return Err("invalid macro mapping");
            }
        }
    }
    let mut points = Vec::new();
    if let Some(t) = &p.transport {
        let _playing = t.playing;
        if !(20.0..=300.0).contains(&t.bpm) || t.changes.len() > 128 {
            return Err("invalid transport timeline");
        }
        let mut prior = None;
        for event in &t.changes {
            if event.ms > 600000
                || prior.is_some_and(|v| event.ms <= v)
                || !(20.0..=300.0).contains(&event.bpm)
            {
                return Err("invalid tempo change");
            }
            prior = Some(event.ms);
        }
    }
    if let Some(events) = &p.midi {
        if events.len() > 128 {
            return Err("MIDI timeline limit");
        }
        let mut prior = (0u64, 1u64);
        for e in events {
            let (num, den) = if let Some(t) = &e.time {
                let den = u64::from(t.ppq);
                if den == 0
                    || den > 32767
                    || t.numerator > 600_000_000 * den
                    || t.numerator / (den * 1000) != u64::from(e.ms)
                {
                    return Err("invalid exact MIDI timestamp");
                }
                (t.numerator, den)
            } else {
                (u64::from(e.ms) * 1000, 1)
            };
            if u128::from(num) * u128::from(prior.1) < u128::from(prior.0) * u128::from(den) {
                return Err("invalid MIDI timeline order");
            }
            let kind = nodes.get(&e.id).map(|(_, kind)| *kind);
            if !matches!(
                kind,
                Some(ModuleKind::MidiMono | ModuleKind::PolySynth | ModuleKind::MidiCc)
            ) || e.ms > 600000
                || !(2..=3).contains(&e.length)
                || e.a >= 128
                || e.b >= 128
                || (e.length == 2 && e.b != 0)
                || signalweft_dsp::midi::MidiEvent::parse(
                    &[e.status, e.a, e.b][..e.length as usize],
                )
                .is_none()
            {
                return Err("invalid MIDI timeline event");
            }
            prior = (num, den);
        }
    }
    for point in &p.automation {
        if point.slot >= 4
            || !finite(point.seconds, 0.0, 600.0)
            || !finite(point.value, 0.0, 1.0)
            || points.contains(&(point.slot, point.seconds))
        {
            return Err("invalid automation");
        }
        points.push((point.slot, point.seconds));
    }
    Ok(ValidatedPatch { metadata, patch: p })
}

#[cfg(test)]
mod shared_format_tests {
    use super::*;
    #[test]
    fn standalone_validator_requires_no_service_or_network() {
        let source = serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric topology","tags":[]},"patch":{"next":1,"nodes":[],"cables":[],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}});
        assert_eq!(
            validate(&source.to_string()).unwrap(),
            Metadata {
                name: "Numeric topology".into(),
                tags: vec![]
            }
        );
        let mut bad = source;
        bad["version"] = serde_json::json!(2);
        assert!(validate(&bad.to_string()).is_err());
    }
}

#[cfg(test)]
mod typed_tests {
    use super::*;
    #[test]
    fn typed_document_retains_authored_ids_and_explicit_feature_presence() {
        let code = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Sine)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        let doc = serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":" Numeric ","tags":["TEST"]},"patch":{"next":99,"nodes":[{"id":4,"code":code,"x":12,"y":34,"hz":440},{"id":8,"code":sink,"x":48,"y":50}],"cables":[{"from":4,"out":0,"to":8,"in":0,"gain":-0.5,"label":"numeric"}],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[],"midi":[]}});
        let d = decode(&doc.to_string()).unwrap();
        assert_eq!(d.metadata().name, "Numeric");
        assert_eq!(d.metadata().tags, ["test"]);
        assert_eq!(d.next(), 99);
        assert_eq!(
            (d.nodes()[0].id, d.nodes()[0].x, d.nodes()[0].y),
            (4, 12, 34)
        );
        assert_eq!(d.cables()[0].gain, Some(-0.5));
        assert_eq!(d.cables()[0].label.as_deref(), Some("numeric"));
        assert_eq!(
            d.features(),
            [
                PatchFeature::Frequency,
                PatchFeature::Midi,
                PatchFeature::CablePresentation
            ]
        );
        assert_eq!(d.midi().unwrap().len(), 0);
    }
}

#[cfg(test)]
mod topology_tests {
    use super::*;
    fn document() -> serde_json::Value {
        let code = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Sine)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric topology","tags":[]},"patch":{"next":99,"nodes":[{"id":14,"code":code,"x":12,"y":34},{"id":8,"code":sink,"x":48,"y":50}],"cables":[{"from":14,"out":0,"to":8,"in":0,"gain":-0.5}],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}})
    }
    #[test]
    fn detached_topology_keeps_original_ids_coordinates_and_signed_routes() {
        let raw = document();
        let doc = decode(&raw.to_string()).unwrap();
        assert!(matches!(
            doc.build_topology(1, &[]),
            Err(TopologyError::NodeLimit)
        ));
        let t = doc.build_topology(16, &[]).unwrap();
        let a = t.ids[&14];
        let b = t.ids[&8];
        assert_ne!(a, b);
        assert_eq!(t.positions[&a], (12, 34));
        assert_eq!(t.positions[&b], (48, 50));
        let c = Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: 0 },
        };
        assert_eq!(t.rack.cable_gain(c), Some(-0.5));
        let mut bad = raw;
        bad["patch"]["nodes"][0]["hz"] = serde_json::json!(440.);
        let doc = decode(&bad.to_string()).unwrap();
        assert!(
            matches!(doc.build_topology(16,&[]),Err(TopologyError::Unsupported(v)) if v==vec![PatchFeature::Frequency])
        );
        assert!(doc.build_topology(16, &[PatchFeature::Frequency]).is_ok());
        assert_eq!(doc.nodes()[0].hz, Some(440.));
    }
}

/// Canonical topology-only portable export. Do not call for an authored document
/// with optional features not preserved by the caller.
pub fn encode_topology(
    rack: &Rack,
    positions: &BTreeMap<NodeId, (u32, u32)>,
    ids: &BTreeMap<u32, NodeId>,
    next: u32,
    metadata: &Metadata,
) -> Result<String, &'static str> {
    let mut reverse = BTreeMap::new();
    for (&authored, &runtime) in ids {
        if authored == 0
            || authored >= next
            || rack.kind(runtime).is_none()
            || reverse.insert(runtime, authored).is_some()
        {
            return Err("invalid authored identity");
        }
    }
    if reverse.len() != rack.nodes().count() || positions.len() != reverse.len() {
        return Err("incomplete authored identity or positions");
    }
    let mut nodes = Vec::with_capacity(ids.len());
    let mut cables = Vec::new();
    for (&authored, &runtime) in ids {
        let kind = rack.kind(runtime).ok_or("unknown runtime node")?;
        let code = ModuleKind::ALL
            .iter()
            .position(|k| *k == kind)
            .ok_or("unknown module")?;
        let &(x, y) = positions.get(&runtime).ok_or("missing authored position")?;
        nodes.push(serde_json::json!({"id":authored,"code":code,"x":x,"y":y}));
    }
    for cable in rack.cables() {
        let from = reverse
            .get(&cable.source.node)
            .ok_or("unknown authored source")?;
        let to = reverse
            .get(&cable.destination.node)
            .ok_or("unknown authored destination")?;
        let gain = rack.cable_gain(cable).ok_or("missing gain")?;
        cables.push(serde_json::json!({"from":from,"out":cable.source.index,"to":to,"in":cable.destination.index,"gain":gain}));
    }
    cables.sort_by_key(|c| {
        (
            c["from"].as_u64().unwrap(),
            c["out"].as_u64().unwrap(),
            c["to"].as_u64().unwrap(),
            c["in"].as_u64().unwrap(),
        )
    });
    let macros = vec![serde_json::json!({"value":0,"mappings":[]}); 4];
    let text=serde_json::to_string_pretty(&serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":metadata.name,"tags":metadata.tags},"patch":{"next":next,"nodes":nodes,"cables":cables,"macros":macros,"automation":[]}})).map_err(|_|"cannot encode topology")?+"\n";
    validate(&text)?;
    Ok(text)
}
#[cfg(test)]
mod topology_export_tests {
    use super::*;
    #[test]
    fn export_is_deterministic_and_reimports_nonsequential_identity_and_gain() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Sine).unwrap();
        let b = rack.add(ModuleKind::StereoOutput).unwrap();
        let edge = Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: 1 },
        };
        rack.connect(edge).unwrap();
        assert!(rack.set_cable_gain(edge, -0.75).is_ok());
        let pos = BTreeMap::from([(a, (12, 34)), (b, (56, 78))]);
        let ids = BTreeMap::from([(17, a), (9, b)]);
        let meta = Metadata {
            name: "Numeric topology".into(),
            tags: vec!["local".into()],
        };
        let text = encode_topology(&rack, &pos, &ids, 99, &meta).unwrap();
        assert_eq!(text, encode_topology(&rack, &pos, &ids, 99, &meta).unwrap());
        let doc = decode(&text).unwrap();
        assert_eq!(doc.metadata(), &meta);
        assert!(doc.features().is_empty());
        assert_eq!(doc.next(), 99);
        assert_eq!(
            doc.nodes().iter().map(|n| n.id).collect::<Vec<_>>(),
            [9, 17]
        );
        assert_eq!(doc.cables()[0].gain, Some(-0.75));
        let p = doc.build_topology(16, &[]).unwrap();
        assert_eq!(p.positions[&p.ids[&17]], (12, 34));
        assert_eq!(
            encode_topology(&p.rack, &p.positions, &p.ids, 99, &meta).unwrap(),
            text
        );
        assert!(
            encode_topology(&rack, &pos, &BTreeMap::from([(17, a), (9, a)]), 99, &meta).is_err()
        );
        assert!(encode_topology(&rack, &pos, &ids, 17, &meta).is_err());
        assert!(encode_topology(&rack, &BTreeMap::new(), &ids, 99, &meta).is_err());
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ScalarSettings {
    pub hz: Option<f64>,
    pub controls: Option<BTreeMap<u32, f64>>,
    pub tuning: Option<String>,
    pub key_map: Option<String>,
    pub bypassed: Option<bool>,
}
pub type ScalarSettingsMap = BTreeMap<NodeId, ScalarSettings>;
impl ValidatedPatch {
    pub fn scalar_settings(
        &self,
        ids: &BTreeMap<u32, NodeId>,
    ) -> Result<ScalarSettingsMap, &'static str> {
        let mut out = BTreeMap::new();
        for n in self.nodes() {
            if n.hz.is_none()
                && n.controls.is_none()
                && n.tuning.is_none()
                && n.key_map.is_none()
                && n.bypassed.is_none()
            {
                continue;
            }
            let runtime = *ids.get(&n.id).ok_or("unknown authored node")?;
            let controls = n
                .controls
                .as_ref()
                .map(|map| {
                    map.iter()
                        .map(|(k, &v)| k.parse::<u32>().map(|id| (id, v)))
                        .collect::<Result<BTreeMap<_, _>, _>>()
                })
                .transpose()
                .map_err(|_| "invalid authored scalar ID")?;
            out.insert(
                runtime,
                ScalarSettings {
                    hz: n.hz,
                    controls,
                    tuning: n.tuning.clone(),
                    key_map: n.key_map.clone(),
                    bypassed: n.bypassed,
                },
            );
        }
        Ok(out)
    }
}
/// Apply in the same order as the browser: legacy frequency first, then
/// numeric control IDs in ascending order, before any audio/device processing.
pub fn compile_scalars(
    rack: &Rack,
    settings: &ScalarSettingsMap,
    rate: u32,
) -> Result<signalweft_dsp::plan::RenderPlan, String> {
    let mut plan = signalweft_dsp::plan::RenderPlan::compile(rack, rate)
        .map_err(|e| format!("Patch compile: {e:?}"))?;
    for (&id, s) in settings {
        if rack.kind(id).is_none() {
            return Err("Unknown scalar target".into());
        }
        if let Some(hz) = s.hz
            && !plan.set_authored_control(id, 0, hz)
        {
            return Err("Authored frequency rejected".into());
        }
        if let Some(values) = &s.controls {
            for (&parameter, &value) in values {
                if !plan.set_authored_control(id, parameter, value) {
                    return Err(format!("Authored control {parameter} rejected"));
                }
            }
        }
        if let Some(text) = &s.tuning {
            if text.len() > 4096 {
                return Err("Authored scale exceeds size limit".into());
            }
            let tuning = signalweft_dsp::tuning::Tuning::parse_scala(text)
                .map_err(|_| "Invalid authored scale")?;
            if !plan.set_midi_tuning(id, tuning) {
                return Err("Authored scale target rejected".into());
            }
        }
        if let Some(map) = &s.key_map
            && (map.is_empty() || map.len() > 1024 || !plan.set_midi_key_map(id, map))
        {
            return Err("Authored key map rejected".into());
        }
        if let Some(bypassed) = s.bypassed
            && !plan.set_bypass(id, bypassed)
        {
            return Err("Authored bypass rejected".into());
        }
    }
    Ok(plan)
}
pub fn encode_scalars(
    rack: &Rack,
    positions: &BTreeMap<NodeId, (u32, u32)>,
    ids: &BTreeMap<u32, NodeId>,
    next: u32,
    metadata: &Metadata,
    settings: &ScalarSettingsMap,
) -> Result<String, &'static str> {
    if settings.keys().any(|id| rack.kind(*id).is_none()) {
        return Err("unknown scalar target");
    }
    let text = encode_topology(rack, positions, ids, next, metadata)?;
    let mut doc: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "invalid topology encoding")?;
    for node in doc["patch"]["nodes"]
        .as_array_mut()
        .ok_or("invalid topology encoding")?
    {
        let id = node["id"].as_u64().ok_or("missing identity")? as u32;
        if let Some(s) = settings.get(ids.get(&id).ok_or("unknown authored node")?) {
            if let Some(hz) = s.hz {
                node["hz"] = serde_json::json!(hz);
            }
            if let Some(controls) = &s.controls {
                node["controls"] = serde_json::json!(controls);
            }
            if let Some(tuning) = &s.tuning {
                node["tuning"] = serde_json::json!(tuning);
            }
            if let Some(map) = &s.key_map {
                node["keyMap"] = serde_json::json!(map);
            }
            if let Some(bypassed) = s.bypassed {
                node["bypassed"] = serde_json::json!(bypassed);
            }
        }
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|_| "cannot encode scalars")? + "\n";
    validate(&text)?;
    Ok(text)
}
#[cfg(test)]
mod scalar_tests {
    use super::*;
    #[test]
    fn portable_scalar_order_preserves_values_and_matches_shared_renderer() {
        let mut r = Rack::default();
        let a = r.add(ModuleKind::Sine).unwrap();
        let b = r.add(ModuleKind::StereoOutput).unwrap();
        r.connect(Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: 0 },
        })
        .unwrap();
        let ids = BTreeMap::from([(11, a), (7, b)]);
        let coords = BTreeMap::from([(a, (4, 5)), (b, (6, 7))]);
        let metadata = Metadata {
            name: "Numeric".into(),
            tags: vec![],
        };
        let settings = BTreeMap::from([(
            a,
            ScalarSettings {
                hz: Some(220.),
                controls: Some(BTreeMap::from([(0, 770.)])),
                ..ScalarSettings::default()
            },
        )]);
        let text = encode_scalars(&r, &coords, &ids, 12, &metadata, &settings).unwrap();
        let doc = decode(&text).unwrap();
        let p = doc
            .build_topology(16, &[PatchFeature::Frequency, PatchFeature::Controls])
            .unwrap();
        let s = doc.scalar_settings(&p.ids).unwrap();
        let mut native = compile_scalars(&p.rack, &s, 48000).unwrap();
        let mut direct = signalweft_dsp::plan::RenderPlan::compile(&r, 48000).unwrap();
        assert!(direct.set_frequency(a, 770.));
        assert!(native.set_monitor(0.1));
        assert!(direct.set_monitor(0.1));
        for _ in 0..128 {
            assert_eq!(native.sample_stereo(), direct.sample_stereo());
        }
        assert_eq!(
            encode_scalars(&p.rack, &p.positions, &p.ids, 12, &metadata, &s).unwrap(),
            text
        );
        let wrong = BTreeMap::from([(
            a,
            ScalarSettings {
                hz: None,
                controls: Some(BTreeMap::from([(4, 0.5)])),
                ..ScalarSettings::default()
            },
        )]);
        assert!(compile_scalars(&r, &wrong, 48000).is_err());
    }
}

#[cfg(test)]
mod portable_tuning_tests {
    use super::*;
    use signalweft_dsp::midi::MidiEvent;
    #[test]
    fn authored_scale_reference_and_sparse_keys_survive_native_codec() {
        let mut rack = Rack::default();
        let midi = rack.add(ModuleKind::MidiMono).unwrap();
        let sink = rack.add(ModuleKind::StereoOutput).unwrap();
        rack.connect(Cable {
            source: Port {
                node: midi,
                index: 0,
            },
            destination: Port {
                node: sink,
                index: 0,
            },
        })
        .unwrap();
        rack.connect(Cable {
            source: Port {
                node: midi,
                index: 1,
            },
            destination: Port {
                node: sink,
                index: 1,
            },
        })
        .unwrap();
        let positions = BTreeMap::from([(midi, (10, 20)), (sink, (30, 40))]);
        let ids = BTreeMap::from([(7, midi), (11, sink)]);
        let metadata = Metadata {
            name: "Numeric tuning".into(),
            tags: vec![],
        };
        let settings = BTreeMap::from([(
            midi,
            ScalarSettings {
                controls: Some(BTreeMap::from([(736, 60.), (737, 550.)])),
                tuning: Some("Fixture\n3\n200.0\n700.0\n2".into()),
                key_map: Some("0 x 2".into()),
                ..ScalarSettings::default()
            },
        )]);
        let text = encode_scalars(&rack, &positions, &ids, 12, &metadata, &settings).unwrap();
        let doc = decode(&text).unwrap();
        let p = doc
            .build_topology(
                16,
                &[
                    PatchFeature::Controls,
                    PatchFeature::Tuning,
                    PatchFeature::KeyboardMap,
                ],
            )
            .unwrap();
        let s = doc.scalar_settings(&p.ids).unwrap();
        let mut plan = compile_scalars(&p.rack, &s, 48000).unwrap();
        assert!(plan.set_monitor(0.1));
        let id = p.ids[&7];
        // Allow the five-millisecond monitor ramp to settle before measuring CV.
        for _ in 0..4096 {
            plan.sample_stereo();
        }
        assert!(!plan.midi_event(id, MidiEvent::parse(&[0x90, 61, 100]).unwrap()));
        assert_eq!(plan.sample_stereo()[1], 0.0);
        assert!(plan.midi_event(id, MidiEvent::parse(&[0x90, 60, 100]).unwrap()));
        let pair = plan.sample_stereo();
        let reference = (550.0f32 / 440.0).log2();
        assert!((pair[0] - 0.1 * reference).abs() < 1e-7);
        assert!((pair[1] - 0.1).abs() < 1e-7);
        assert!(plan.midi_event(id, MidiEvent::parse(&[0x80, 60, 0]).unwrap()));
        assert_eq!(plan.sample_stereo()[1], 0.0);
        assert!(plan.midi_event(id, MidiEvent::parse(&[0x90, 62, 100]).unwrap()));
        let pair = plan.sample_stereo();
        assert!((pair[0] - 0.1 * (reference + 700.0 / 1200.0)).abs() < 1e-7);
        assert!((pair[1] - 0.1).abs() < 1e-7);
        assert_eq!(
            encode_scalars(&p.rack, &p.positions, &p.ids, 12, &metadata, &s).unwrap(),
            text
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuthoredTimeline {
    pub macros: Vec<Macro>,
    pub automation: Vec<Point>,
    pub transport: Option<TransportConfig>,
    pub midi: Option<Vec<MidiPoint>>,
}
impl Default for AuthoredTimeline {
    fn default() -> Self {
        Self {
            macros: vec![
                Macro {
                    value: 0.,
                    mappings: vec![]
                };
                4
            ],
            automation: vec![],
            transport: None,
            midi: None,
        }
    }
}
impl ValidatedPatch {
    pub fn timeline(&self) -> AuthoredTimeline {
        AuthoredTimeline {
            macros: self.patch.macros.clone(),
            automation: self.patch.automation.clone(),
            transport: self.patch.transport.clone(),
            midi: self.patch.midi.clone(),
        }
    }
}
impl AuthoredTimeline {
    pub fn remove_target(&mut self, id: u32) {
        for bank in &mut self.macros {
            bank.mappings.retain(|m| m.id != id);
        }
        if let Some(events) = &mut self.midi {
            events.retain(|e| e.id != id);
        }
    }
}
impl MidiPoint {
    pub fn reference_frame(&self, rate: u32) -> Result<u64, String> {
        let (num, den) = midi_timestamp(self)?;
        let time =
            signalweft_dsp::smf::SmfTime::from_micros_ratio(num, den).ok_or("Invalid MIDI time")?;
        time.frame(rate).ok_or_else(|| "Invalid MIDI frame".into())
    }
}
fn midi_timestamp(e: &MidiPoint) -> Result<(u64, u16), String> {
    if let Some(t) = &e.time {
        let den = u64::from(t.ppq);
        if den == 0
            || den > 32767
            || t.numerator > 600_000_000 * den
            || t.numerator / (den * 1000) != u64::from(e.ms)
        {
            return Err("Invalid exact MIDI timestamp".into());
        }
        Ok((t.numerator, t.ppq))
    } else if e.ms <= 600000 {
        Ok((u64::from(e.ms) * 1000, 1))
    } else {
        Err("Invalid MIDI time".into())
    }
}

fn native_macro_range(kind: ModuleKind, parameter: u32) -> Option<(f64, f64, f64)> {
    use ModuleKind::*;
    match (kind, parameter) {
        (Sine | Saw | Triangle | Pulse, 0) => Some((40., 2000., 1.)),
        (Pulse, 1) => Some((0.01, 0.99, 0.01)),
        (Gain | Vca | StereoWidth, 2 | 5 | 11)
            if matches!((kind, parameter), (Gain, 2) | (Vca, 5) | (StereoWidth, 11)) =>
        {
            Some((0., 2., 0.01))
        }
        (Constant, 4) => Some((-10., 10., 0.01)),
        _ => None,
    }
}
fn macro_quantized(value: f64, m: &Mapping, kind: ModuleKind) -> Result<f64, String> {
    let Some((lo, hi, step)) = native_macro_range(kind, m.parameter) else {
        return Err(format!(
            "Native macro control {} not supported",
            m.parameter
        ));
    };
    if !(0.0..=1.).contains(&value) || !finite(m.from, lo, hi) || !finite(m.to, lo, hi) {
        return Err("Invalid macro value or range".into());
    }
    let x = if m.invert.unwrap_or(false) {
        1. - value
    } else {
        value
    };
    let response = match m.curve.as_deref().unwrap_or("linear") {
        "linear" => x,
        "ease-in" => x * x,
        "ease-out" => 1. - (1. - x) * (1. - x),
        "smoothstep" => x * x * (3. - 2. * x),
        _ => return Err("Invalid macro curve".into()),
    };
    let raw = m.from + (m.to - m.from) * response;
    let q = (lo + ((raw - lo) / step).round() * step).clamp(lo, hi);
    Ok(format!("{q:.8}")
        .parse::<f64>()
        .map_err(|_| "Invalid macro quantization")?)
}
fn compile_macro_events(
    rack: &Rack,
    ids: &BTreeMap<u32, NodeId>,
    timeline: &AuthoredTimeline,
    rate: u32,
) -> Result<Vec<signalweft_dsp::plan::TimedControl>, String> {
    use signalweft_dsp::plan::TimedControl;
    if timeline.macros.len() != 4 || timeline.automation.len() > 128 {
        return Err("Macro/automation limit".into());
    }
    let mut used = BTreeSet::new();
    for bank in &timeline.macros {
        if !(0.0..=1.).contains(&bank.value) || bank.mappings.len() > 64 {
            return Err("Invalid macro bank".into());
        }
        for m in &bank.mappings {
            let kind = ids
                .get(&m.id)
                .and_then(|id| rack.kind(*id))
                .ok_or("Unknown macro target")?;
            if !used.insert((m.id, m.parameter)) {
                return Err("Duplicate macro mapping".into());
            }
            macro_quantized(bank.value, m, kind)?;
        }
    }
    let mut points = timeline.automation.iter().collect::<Vec<_>>();
    if points
        .iter()
        .any(|p| p.slot >= 4 || !finite(p.seconds, 0., 600.) || !finite(p.value, 0., 1.))
    {
        return Err("Invalid automation point".into());
    }
    points.sort_by(|a, b| a.seconds.total_cmp(&b.seconds).then(a.slot.cmp(&b.slot)));
    if points
        .windows(2)
        .any(|w| w[0].seconds == w[1].seconds && w[0].slot == w[1].slot)
    {
        return Err("Duplicate automation point".into());
    }
    let mut events = Vec::new();
    for p in points {
        let frame = (p.seconds * f64::from(rate)).round() as u64;
        for m in &timeline.macros[p.slot].mappings {
            let id = *ids.get(&m.id).ok_or("Unknown macro target")?;
            let kind = rack.kind(id).ok_or("Unknown macro target")?;
            events.push(TimedControl {
                frame,
                id,
                parameter: m.parameter,
                value: macro_quantized(p.value, m, kind)?,
            });
        }
    }
    Ok(events)
}
pub fn compile_timeline(
    rack: &Rack,
    settings: &ScalarSettingsMap,
    ids: &BTreeMap<u32, NodeId>,
    timeline: &AuthoredTimeline,
    rate: u32,
) -> Result<signalweft_dsp::plan::RenderPlan, String> {
    let mut plan = compile_scalars(rack, settings, rate)?;
    if let Some(t) = &timeline.transport {
        if t.changes.len() > 128 || !plan.set_tempo(t.bpm) {
            return Err("Invalid transport".into());
        }
        plan.play_transport(t.playing);
        let mut prior = None;
        for event in &t.changes {
            if event.ms > 600000 || prior.is_some_and(|p| p >= event.ms) {
                return Err("Invalid tempo timeline".into());
            }
            let frame = (u64::from(event.ms) * u64::from(rate) + 500) / 1000;
            if !plan.schedule_tempo_change(frame, event.bpm) {
                return Err("Tempo change rejected".into());
            }
            prior = Some(event.ms);
        }
    }
    if let Some(events) = &timeline.midi {
        if events.len() > 128 {
            return Err("MIDI event limit".into());
        }
        let mut prior = (0u64, 1u16);
        for e in events {
            let (num, den) = midi_timestamp(e)?;
            if u128::from(num) * u128::from(prior.1) < u128::from(prior.0) * u128::from(den) {
                return Err("Invalid MIDI timeline order".into());
            }
            let Some(&id) = ids.get(&e.id) else {
                return Err("Unknown authored MIDI target".into());
            };
            if !(2..=3).contains(&e.length) || e.length == 2 && e.b != 0 {
                return Err("Invalid MIDI packet".into());
            }
            let raw = [e.status, e.a, e.b];
            let Some(event) = signalweft_dsp::midi::MidiEvent::parse(&raw[..usize::from(e.length)])
            else {
                return Err("Invalid MIDI packet".into());
            };
            let frame = e.reference_frame(rate)?;
            if !plan.schedule_midi_event(id, frame, event) {
                return Err("MIDI event rejected".into());
            }
            prior = (num, den);
        }
    }
    let automation = compile_macro_events(rack, ids, timeline, rate)?;
    if !plan.prepare_authored_automation(automation) {
        return Err("Authored automation rejected".into());
    }
    Ok(plan)
}
pub fn encode_timeline(
    rack: &Rack,
    positions: &BTreeMap<NodeId, (u32, u32)>,
    ids: &BTreeMap<u32, NodeId>,
    next: u32,
    metadata: &Metadata,
    settings: &ScalarSettingsMap,
    timeline: &AuthoredTimeline,
) -> Result<String, &'static str> {
    let text = encode_scalars(rack, positions, ids, next, metadata, settings)?;
    let mut doc: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "invalid scalar encoding")?;
    doc["patch"]["macros"] =
        serde_json::to_value(&timeline.macros).map_err(|_| "invalid macros")?;
    doc["patch"]["automation"] =
        serde_json::to_value(&timeline.automation).map_err(|_| "invalid automation")?;
    if let Some(t) = &timeline.transport {
        doc["patch"]["transport"] = serde_json::to_value(t).map_err(|_| "invalid transport")?;
    }
    if let Some(events) = &timeline.midi {
        doc["patch"]["midi"] = serde_json::to_value(events).map_err(|_| "invalid MIDI timeline")?;
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|_| "cannot encode timeline")? + "\n";
    validate(&text)?;
    Ok(text)
}
#[cfg(test)]
mod native_timeline_tests {
    use super::*;
    #[test]
    fn exact_authored_time_native_dispatch_matches_legacy_order_and_roundtrips() {
        let mut rack = Rack::default();
        let midi = rack.add(ModuleKind::MidiMono).unwrap();
        let sink = rack.add(ModuleKind::StereoOutput).unwrap();
        rack.connect(Cable {
            source: Port {
                node: midi,
                index: 1,
            },
            destination: Port {
                node: sink,
                index: 0,
            },
        })
        .unwrap();
        let ids = BTreeMap::from([(77, midi), (5, sink)]);
        let positions = BTreeMap::from([(midi, (2, 3)), (sink, (4, 5))]);
        let settings = ScalarSettingsMap::new();
        let metadata = Metadata {
            name: "Numeric timing".into(),
            tags: vec![],
        };
        let timeline = AuthoredTimeline {
            macros: AuthoredTimeline::default().macros,
            automation: vec![],
            transport: Some(TransportConfig {
                bpm: 120.,
                playing: true,
                changes: vec![TempoChange { ms: 2, bpm: 180. }],
            }),
            midi: Some(vec![
                MidiPoint {
                    id: 77,
                    ms: 1,
                    status: 0x90,
                    a: 69,
                    b: 100,
                    length: 3,
                    time: Some(MidiTime {
                        numerator: 500000,
                        ppq: 480,
                    }),
                },
                MidiPoint {
                    id: 77,
                    ms: 1,
                    status: 0x80,
                    a: 69,
                    b: 0,
                    length: 3,
                    time: Some(MidiTime {
                        numerator: 520000,
                        ppq: 480,
                    }),
                },
            ]),
        };
        let text =
            encode_timeline(&rack, &positions, &ids, 78, &metadata, &settings, &timeline).unwrap();
        let doc = decode(&text).unwrap();
        let p = doc
            .build_topology(16, &[PatchFeature::Transport, PatchFeature::Midi])
            .unwrap();
        assert_eq!(doc.timeline(), timeline);
        let mut plan =
            compile_timeline(&p.rack, &settings, &p.ids, &doc.timeline(), 48000).unwrap();
        assert!(plan.set_monitor(0.1));
        for frame in 0..100 {
            let value = plan.sample_stereo()[0];
            let ramp = 0.1f64 * (1.0 - (239.0f64 / 240.0).powi(frame + 1));
            let expected = if (50..52).contains(&frame) {
                ramp as f32
            } else {
                0.0
            };
            assert!(
                (value - expected).abs() < 1e-7,
                "frame {frame}: {value} vs {expected}"
            );
        }
        assert_eq!(plan.transport_tempo(), 180.);
        let mut removed = timeline.clone();
        removed.remove_target(77);
        assert_eq!(removed.midi.unwrap().len(), 0);
        assert_eq!(
            encode_timeline(
                &p.rack,
                &p.positions,
                &p.ids,
                78,
                &metadata,
                &settings,
                &doc.timeline()
            )
            .unwrap(),
            text
        );
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CablePresentation {
    pub color: Option<String>,
    pub label: Option<String>,
}
pub type CablePresentationMap = BTreeMap<Cable, CablePresentation>;
impl ValidatedPatch {
    pub fn cable_presentation(
        &self,
        ids: &BTreeMap<u32, NodeId>,
    ) -> Result<CablePresentationMap, &'static str> {
        let mut map = BTreeMap::new();
        for e in self.cables() {
            if e.color.is_none() && e.label.is_none() {
                continue;
            }
            let from = *ids.get(&e.from).ok_or("unknown source")?;
            let to = *ids.get(&e.to).ok_or("unknown destination")?;
            map.insert(
                Cable {
                    source: Port {
                        node: from,
                        index: e.out,
                    },
                    destination: Port {
                        node: to,
                        index: e.input,
                    },
                },
                CablePresentation {
                    color: e.color.clone(),
                    label: e.label.clone(),
                },
            );
        }
        Ok(map)
    }
}
/// Preserve presentation on the same cable identity only; the input is an
/// already encoded authored patch, and the final JSON is strictly revalidated.
pub fn encode_presentation(
    text: &str,
    ids: &BTreeMap<u32, NodeId>,
    presentation: &CablePresentationMap,
) -> Result<String, &'static str> {
    let mut doc: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "invalid portable encoding")?;
    let mut found = BTreeSet::new();
    for e in doc["patch"]["cables"]
        .as_array_mut()
        .ok_or("invalid portable cables")?
    {
        let u32field = |name: &str| {
            e[name]
                .as_u64()
                .and_then(|x| u32::try_from(x).ok())
                .ok_or("invalid cable identity")
        };
        let source = *ids
            .get(&u32field("from")?)
            .ok_or("unknown authored source")?;
        let destination = *ids
            .get(&u32field("to")?)
            .ok_or("unknown authored destination")?;
        let cable = Cable {
            source: Port {
                node: source,
                index: u8::try_from(u32field("out")?).map_err(|_| "invalid port")?,
            },
            destination: Port {
                node: destination,
                index: u8::try_from(u32field("in")?).map_err(|_| "invalid port")?,
            },
        };
        if let Some(p) = presentation.get(&cable) {
            if !found.insert(cable) {
                return Err("duplicate cable presentation");
            }
            if let Some(color) = &p.color {
                e["color"] = serde_json::json!(color);
            }
            if let Some(label) = &p.label {
                e["label"] = serde_json::json!(label);
            }
        }
    }
    if found.len() != presentation.len() {
        return Err("stale cable presentation");
    }
    let result =
        serde_json::to_string_pretty(&doc).map_err(|_| "cannot encode presentation")? + "\n";
    validate(&result)?;
    Ok(result)
}
#[cfg(test)]
mod bypass_presentation_tests {
    use super::*;
    #[test]
    fn bypass_signed_cable_and_metadata_survive_native_roundtrip() {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Constant).unwrap();
        let gain = rack.add(ModuleKind::Gain).unwrap();
        let sink = rack.add(ModuleKind::StereoOutput).unwrap();
        let cable = Cable {
            source: Port {
                node: source,
                index: 0,
            },
            destination: Port {
                node: gain,
                index: 0,
            },
        };
        rack.connect(cable).unwrap();
        rack.set_cable_gain(cable, -0.5).unwrap();
        rack.connect(Cable {
            source: Port {
                node: gain,
                index: 0,
            },
            destination: Port {
                node: sink,
                index: 0,
            },
        })
        .unwrap();
        let ids = BTreeMap::from([(5, source), (9, gain), (12, sink)]);
        let coordinates = BTreeMap::from([(source, (1, 2)), (gain, (3, 4)), (sink, (5, 6))]);
        let settings = BTreeMap::from([
            (
                source,
                ScalarSettings {
                    controls: Some(BTreeMap::from([(4, 0.5)])),
                    ..ScalarSettings::default()
                },
            ),
            (
                gain,
                ScalarSettings {
                    controls: Some(BTreeMap::from([(2, 0.)])),
                    bypassed: Some(true),
                    ..ScalarSettings::default()
                },
            ),
        ]);
        let presentation = BTreeMap::from([(
            cable,
            CablePresentation {
                color: Some("mint".into()),
                label: Some("Signed route".into()),
            },
        )]);
        let metadata = Metadata {
            name: "Numeric bypass".into(),
            tags: vec![],
        };
        let base = encode_scalars(&rack, &coordinates, &ids, 13, &metadata, &settings).unwrap();
        let text = encode_presentation(&base, &ids, &presentation).unwrap();
        let doc = decode(&text).unwrap();
        let t = doc
            .build_topology(
                16,
                &[
                    PatchFeature::Controls,
                    PatchFeature::Bypass,
                    PatchFeature::CablePresentation,
                ],
            )
            .unwrap();
        let s = doc.scalar_settings(&t.ids).unwrap();
        let p = doc.cable_presentation(&t.ids).unwrap();
        let mut plan = compile_scalars(&t.rack, &s, 48000).unwrap();
        assert!(plan.set_monitor(0.1));
        for _ in 0..4096 {
            plan.sample_stereo();
        }
        assert!((plan.sample_stereo()[0] + 0.025).abs() < 1e-7);
        let again = encode_scalars(&t.rack, &t.positions, &t.ids, 13, &metadata, &s).unwrap();
        assert_eq!(encode_presentation(&again, &t.ids, &p).unwrap(), text);
    }
}

#[cfg(test)]
mod portable_macro_tests {
    use super::*;
    #[test]
    fn portable_macro_quantization_and_native_automation_match_manual_live_dispatch() {
        let mut rack = Rack::default();
        let dc = rack.add(ModuleKind::Constant).unwrap();
        let sink = rack.add(ModuleKind::StereoOutput).unwrap();
        rack.connect(Cable {
            source: Port { node: dc, index: 0 },
            destination: Port {
                node: sink,
                index: 0,
            },
        })
        .unwrap();
        let ids = BTreeMap::from([(3, dc), (8, sink)]);
        let coords = BTreeMap::from([(dc, (1, 2)), (sink, (3, 4))]);
        let meta = Metadata {
            name: "Numeric automation".into(),
            tags: vec![],
        };
        let settings = ScalarSettingsMap::new();
        let mut t = AuthoredTimeline::default();
        t.macros[0].mappings.push(Mapping {
            id: 3,
            parameter: 4,
            from: 0.,
            to: 1.,
            curve: Some("ease-in".into()),
            invert: Some(true),
        });
        t.automation.push(Point {
            slot: 0,
            seconds: 0.001,
            value: 0.5,
        });
        let text = encode_timeline(&rack, &coords, &ids, 9, &meta, &settings, &t).unwrap();
        let doc = decode(&text).unwrap();
        let p = doc
            .build_topology(16, &[PatchFeature::Macro, PatchFeature::Automation])
            .unwrap();
        let events = compile_macro_events(&p.rack, &p.ids, &doc.timeline(), 8000).unwrap();
        assert_eq!(events[0].frame, 8);
        assert_eq!(events[0].value, 0.25);
        let mut a = compile_timeline(&p.rack, &settings, &p.ids, &doc.timeline(), 8000).unwrap();
        let mut b = compile_scalars(&p.rack, &settings, 8000).unwrap();
        assert!(a.set_monitor(0.1));
        assert!(b.set_monitor(0.1));
        for i in 0..64 {
            if i == 8 {
                assert!(b.smooth_control(p.ids[&3], 4, 0.25));
            }
            assert_eq!(a.sample_stereo(), b.sample_stereo());
        }
        assert_eq!(
            encode_timeline(
                &p.rack,
                &p.positions,
                &p.ids,
                9,
                &meta,
                &settings,
                &doc.timeline()
            )
            .unwrap(),
            text
        );
        t.macros[0].mappings[0].parameter = 7;
        assert!(compile_timeline(&rack, &settings, &ids, &t, 8000).is_err());
    }
}

/// Explicit editable native subset with browser-matched bounds, steps, and defaults.
/// Other authored controls are preserved but not presented as editable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeControl {
    pub id: u32,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
}
impl NativeControl {
    const fn new(
        id: u32,
        label: &'static str,
        min: f64,
        max: f64,
        step: f64,
        default: f64,
    ) -> Self {
        Self {
            id,
            label,
            min,
            max,
            step,
            default,
        }
    }
}
pub fn native_controls(kind: ModuleKind) -> &'static [NativeControl] {
    use ModuleKind::*;
    use NativeControl as C;
    match kind {
        Sine | Saw | Triangle => const { &[C::new(0, "FREQUENCY", 40., 2000., 1., 220.)] },
        Pulse => {
            const {
                &[
                    C::new(0, "FREQUENCY", 40., 2000., 1., 220.),
                    C::new(1, "PULSE WIDTH", 0.01, 0.99, 0.01, 0.5),
                ]
            }
        }
        Gain => {
            const {
                &[
                    C::new(2, "GAIN", 0., 2., 0.01, 1.),
                    C::new(3, "MUTE", 0., 1., 1., 0.),
                ]
            }
        }
        Constant => const { &[C::new(4, "VALUE", -10., 10., 0.01, 0.)] },
        Vca => const { &[C::new(5, "LEVEL", 0., 2., 0.01, 1.)] },
        StereoWidth => const { &[C::new(11, "WIDTH", 0., 2., 0.01, 1.)] },
        StereoLatencyAlign => const { &[C::new(641, "ALIGN FRAMES", 0., 16384., 1., 1024.)] },
        MidiMono | PolySynth => {
            const {
                &[
                    C::new(344, "DEGREE OFFSET", -12., 12., 0.01, 0.),
                    C::new(345, "EQUAL DIVISIONS", 1., 128., 1., 12.),
                    C::new(736, "REF MIDI NOTE", 0., 127., 1., 69.),
                    C::new(737, "REF HZ", 220., 880., 1., 440.),
                ]
            }
        }
        _ => const { &[] },
    }
}

#[cfg(test)]
mod fixed_stereo_parameter_tests {
    use super::*;
    fn document(left: f64, right: f64) -> serde_json::Value {
        let input = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoInput)
            .unwrap();
        let output = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        serde_json::json!({"schema":"signalweft.patch","version":1,
          "metadata":{"name":"Fixed effect gain","tags":[]},"patch":{"next":10,
          "nodes":[{"id":4,"code":input,"x":0,"y":0},{"id":9,"code":output,"x":20,"y":20}],
          "cables":[{"from":4,"out":0,"to":9,"in":0,"gain":left},{"from":4,"out":1,"to":9,"in":1,"gain":right}],
          "macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}})
    }
    #[test]
    fn fixed_effect_conversion_is_explicit_balanced_and_refuses_other_features() {
        for gain in [0., 0.07, 0.2] {
            let raw = document(gain, gain).to_string();
            assert_eq!(fixed_stereo_gain(&decode(&raw).unwrap()), Some(gain));
        }
        for (a, b) in [(0.1, 0.2), (-0.1, -0.1), (0.3, 0.3)] {
            assert_eq!(
                fixed_stereo_gain(&decode(&document(a, b).to_string()).unwrap()),
                None
            );
        }
        let mut cross = document(0.1, 0.1);
        cross["patch"]["cables"][0]["in"] = serde_json::json!(1);
        cross["patch"]["cables"][1]["in"] = serde_json::json!(0);
        assert_eq!(
            fixed_stereo_gain(&decode(&cross.to_string()).unwrap()),
            None
        );
        let mut label = document(0.1, 0.1);
        label["patch"]["cables"][0]["label"] = serde_json::json!("Not a parameter-only patch");
        assert_eq!(
            fixed_stereo_gain(&decode(&label.to_string()).unwrap()),
            None
        );
    }
}
