//! Host-independent MIDI events. This module never opens devices or sends external messages.
use crate::tuning::Tuning;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteId {
    pub channel: u8,
    pub note: u8,
}
impl NoteId {
    pub fn valid(self) -> bool {
        self.channel < 16 && self.note < 128
    }
    pub fn octave_cv(self) -> f64 {
        (f64::from(self.note) - 69.0) / 12.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    NoteOn {
        key: NoteId,
        velocity: u8,
    },
    NoteOff {
        key: NoteId,
        velocity: u8,
    },
    PolyPressure {
        key: NoteId,
        pressure: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
    Timbre {
        channel: u8,
        value: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
}
impl MidiEvent {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() == 2 && bytes[0] & 0xf0 == 0xd0 && bytes[1] < 128 {
            return Some(Self::ChannelPressure {
                channel: bytes[0] & 15,
                pressure: bytes[1],
            });
        }
        if bytes.len() != 3 || bytes[1] >= 128 || bytes[2] >= 128 {
            return None;
        }
        let key = NoteId {
            channel: bytes[0] & 15,
            note: bytes[1],
        };
        match bytes[0] & 0xf0 {
            0x90 if bytes[2] > 0 => Some(Self::NoteOn {
                key,
                velocity: bytes[2],
            }),
            0x80 | 0x90 => Some(Self::NoteOff {
                key,
                velocity: bytes[2],
            }),
            0xb0 if bytes[1] == 74 => Some(Self::Timbre {
                channel: key.channel,
                value: bytes[2],
            }),
            0xb0 if bytes[1] < 120 || (matches!(bytes[1], 120 | 123) && bytes[2] == 0) => {
                Some(Self::ControlChange {
                    channel: key.channel,
                    controller: bytes[1],
                    value: bytes[2],
                })
            }
            0xe0 => Some(Self::PitchBend {
                channel: key.channel,
                value: u16::from(bytes[1]) | (u16::from(bytes[2]) << 7),
            }),
            0xa0 => Some(Self::PolyPressure {
                key,
                pressure: bytes[2],
            }),
            _ => None,
        }
    }
    pub fn valid(self) -> bool {
        match self {
            Self::NoteOn { key, velocity } => key.valid() && (1..128).contains(&velocity),
            Self::NoteOff { key, velocity } => key.valid() && velocity < 128,
            Self::PolyPressure { key, pressure } => key.valid() && pressure < 128,
            Self::ChannelPressure { channel, pressure } => channel < 16 && pressure < 128,
            Self::PitchBend { channel, value } => channel < 16 && value < 16384,
            Self::Timbre { channel, value } => channel < 16 && value < 128,
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                channel < 16
                    && ((controller < 120 && value < 128)
                        || (matches!(controller, 120 | 123) && value == 0))
            }
        }
    }
}
/// Host-independent channel route; destination 16 preserves the source.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MidiRoute {
    mask: u16,
    destination: u8,
    range_a: u8,
    range_b: u8,
}
impl Default for MidiRoute {
    fn default() -> Self {
        Self {
            mask: u16::MAX,
            destination: 16,
            range_a: 0,
            range_b: 127,
        }
    }
}
impl MidiRoute {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            341 if (0.0..=65535.0).contains(&value) && value.fract() == 0. => {
                self.mask = value as u16
            }
            342 if (0.0..=16.0).contains(&value) && value.fract() == 0. => {
                self.destination = value as u8
            }
            346 if (0.0..=127.0).contains(&value) && value.fract() == 0. => {
                self.range_a = value as u8
            }
            347 if (0.0..=127.0).contains(&value) && value.fract() == 0. => {
                self.range_b = value as u8
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn channel(&self, source: u8) -> Option<u8> {
        if source >= 16 || self.mask & (1u16 << source) == 0 {
            return None;
        }
        Some(if self.destination == 16 {
            source
        } else {
            self.destination
        })
    }
    pub(crate) fn map(&self, event: MidiEvent) -> Option<MidiEvent> {
        if !event.valid() {
            return None;
        }
        let channel = self.channel(event.channel())?;
        if let MidiEvent::NoteOn { key, .. }
        | MidiEvent::NoteOff { key, .. }
        | MidiEvent::PolyPressure { key, .. } = event
            && !(self.range_a.min(self.range_b)..=self.range_a.max(self.range_b))
                .contains(&key.note)
        {
            return None;
        }
        let key = |key: NoteId| NoteId { channel, ..key };
        Some(match event {
            MidiEvent::NoteOn { key: k, velocity } => MidiEvent::NoteOn {
                key: key(k),
                velocity,
            },
            MidiEvent::NoteOff { key: k, velocity } => MidiEvent::NoteOff {
                key: key(k),
                velocity,
            },
            MidiEvent::PolyPressure { key: k, pressure } => MidiEvent::PolyPressure {
                key: key(k),
                pressure,
            },
            MidiEvent::ChannelPressure { pressure, .. } => {
                MidiEvent::ChannelPressure { channel, pressure }
            }
            MidiEvent::PitchBend { value, .. } => MidiEvent::PitchBend { channel, value },
            MidiEvent::Timbre { value, .. } => MidiEvent::Timbre { channel, value },
            MidiEvent::ControlChange {
                controller, value, ..
            } => MidiEvent::ControlChange {
                channel,
                controller,
                value,
            },
        })
    }
}
#[cfg(test)]
mod route_tests {
    use super::*;
    #[test]
    fn note_range_filters_all_key_events_but_not_channel_expression() {
        let mut r = MidiRoute::default();
        assert!(r.control(346, 80.));
        assert!(r.control(347, 60.));
        assert!(!r.control(346, 1.5));
        assert!(!r.control(347, 128.));
        for status in [0x90, 0x80, 0xa0] {
            for n in [59, 60, 70, 80, 81] {
                let event = MidiEvent::parse(&[status, n, 100]).unwrap();
                assert_eq!(r.map(event).is_some(), (60..=80).contains(&n));
            }
        }
        for bytes in [[0xe0, 0, 64], [0xb0, 7, 80]] {
            let event = MidiEvent::parse(&bytes).unwrap();
            assert_eq!(r.map(event), Some(event));
        }
    }
    #[test]
    fn channel_filter_and_rewrite_cover_every_event_family() {
        let mut r = MidiRoute::default();
        for bytes in [
            &[0x93, 64, 80][..],
            &[0x83, 64, 10],
            &[0xa3, 64, 70],
            &[0xd3, 70],
            &[0xe3, 0, 64],
            &[0xb3, 74, 99],
            &[0xb3, 7, 100],
        ] {
            let event = MidiEvent::parse(bytes).unwrap();
            assert_eq!(r.map(event), Some(event));
            let mut mapped = bytes.to_vec();
            mapped[0] = (mapped[0] & 0xf0) | 2;
            let mut route = r;
            assert!(route.control(342, 2.));
            assert_eq!(route.map(event), MidiEvent::parse(&mapped));
            assert!(route.control(341, 1.));
            assert_eq!(route.map(event), None);
        }
        assert!(!r.control(341, 0.5));
        assert!(!r.control(342, 17.));
        assert_eq!(r.channel(16), None);
    }
}
/// Complete single-byte realtime messages. No MIDI device is opened here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiRealtime {
    Clock,
    Start,
    Stop,
    Continue,
}
impl MidiRealtime {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0xf8] => Some(Self::Clock),
            [0xfa] => Some(Self::Start),
            [0xfc] => Some(Self::Stop),
            [0xfb] => Some(Self::Continue),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Default)]
pub(crate) struct MidiClock {
    playing: bool,
    ticks: u64,
    pending: bool,
    phase: u8,
}
impl MidiClock {
    pub(crate) fn event(&mut self, event: MidiRealtime) {
        match event {
            MidiRealtime::Start => {
                self.playing = true;
                self.ticks = 0;
                self.phase = 0;
                self.pending = false;
            }
            MidiRealtime::Stop => {
                self.playing = false;
                self.pending = false;
            }
            MidiRealtime::Continue => self.playing = true,
            MidiRealtime::Clock if self.playing => {
                self.pending = true;
                self.ticks = self.ticks.saturating_add(1);
                self.phase = (self.phase + 1) % 24;
            }
            MidiRealtime::Clock => {}
        }
    }
    pub(crate) fn sample(&mut self) -> [f64; 2] {
        let pulse = self.playing && std::mem::take(&mut self.pending);
        [f64::from(pulse), f64::from(self.phase) / 24.]
    }
}
#[cfg(test)]
mod realtime_tests {
    use super::*;
    #[test]
    fn complete_realtime_bytes_and_ppqn_start_stop_continue() {
        let mut m = MidiClock::default();
        for (status, expected) in [
            (0xf8, MidiRealtime::Clock),
            (0xfa, MidiRealtime::Start),
            (0xfc, MidiRealtime::Stop),
            (0xfb, MidiRealtime::Continue),
        ] {
            assert_eq!(MidiRealtime::parse(&[status]), Some(expected));
        }
        for bytes in [&[][..], &[0xfe], &[0xf8, 0], &[0x90, 60, 100]] {
            assert!(MidiRealtime::parse(bytes).is_none());
        }
        m.event(MidiRealtime::Clock);
        assert_eq!(m.sample(), [0., 0.]);
        m.event(MidiRealtime::Start);
        for i in 1..=24 {
            m.event(MidiRealtime::Clock);
            assert_eq!(m.sample(), [1., f64::from(i % 24) / 24.]);
            assert_eq!(m.sample()[0], 0.);
        }
        m.event(MidiRealtime::Clock);
        m.event(MidiRealtime::Stop);
        assert_eq!(m.sample(), [0., 1. / 24.]);
        m.event(MidiRealtime::Clock);
        assert_eq!(m.sample(), [0., 1. / 24.]);
        m.event(MidiRealtime::Continue);
        m.event(MidiRealtime::Clock);
        assert_eq!(m.sample(), [1., 2. / 24.]);
        m.event(MidiRealtime::Start);
        assert_eq!(m.sample(), [0., 0.]);
    }
}
/// Explicitly learned or assigned channel/controller mapped to CV and a one-sample pulse.
#[derive(Debug, Clone)]
pub(crate) struct MidiCc {
    channel: u8,
    controller: u8,
    learn: bool,
    value: u8,
    pending: bool,
    min: f64,
    max: f64,
}
impl Default for MidiCc {
    fn default() -> Self {
        Self {
            channel: 0,
            controller: 1,
            learn: false,
            value: 0,
            pending: false,
            min: 0.,
            max: 1.,
        }
    }
}
impl MidiCc {
    pub(crate) fn control(&mut self, id: u32, value: f64) -> bool {
        match id {
            337 if (0.0..=15.0).contains(&value) && value.fract() == 0. => {
                self.channel = value as u8;
                self.value = 0;
                self.pending = false;
                self.learn = false;
            }
            338 if (0.0..=119.0).contains(&value) && value.fract() == 0. => {
                self.controller = value as u8;
                self.value = 0;
                self.pending = false;
                self.learn = false;
            }
            339 if (-10.0..=10.0).contains(&value) => self.min = value,
            340 if (-10.0..=10.0).contains(&value) => self.max = value,
            _ => return false,
        }
        true
    }
    pub(crate) fn silence(&mut self) {
        self.value = 0;
        self.pending = false;
        self.learn = false;
    }
    pub(crate) fn arm(&mut self, armed: bool) {
        self.learn = armed;
    }
    pub(crate) fn assignment(&self) -> [u8; 2] {
        [self.channel, self.controller]
    }
    pub(crate) fn event(&mut self, event: MidiEvent) -> bool {
        if !event.valid() {
            return false;
        }
        let (channel, controller, value) = match event {
            MidiEvent::ControlChange {
                channel,
                controller,
                value,
            } => (channel, controller, value),
            MidiEvent::Timbre { channel, value } => (channel, 74, value),
            _ => return false,
        };
        if self.learn {
            self.channel = channel;
            self.controller = controller;
            self.learn = false;
        }
        if channel != self.channel || controller != self.controller {
            return false;
        }
        self.value = value;
        self.pending = true;
        true
    }
    pub(crate) fn sample(&mut self) -> [f64; 2] {
        [
            self.min + (self.max - self.min) * f64::from(self.value) / 127.,
            f64::from(std::mem::take(&mut self.pending)),
        ]
    }
}
#[cfg(test)]
mod cc_tests {
    use super::*;
    #[test]
    fn cc_learn_is_explicit_latched_and_matches_only_assigned_channel_controller() {
        let mut c = MidiCc::default();
        let cc = MidiEvent::parse(&[0xb3, 7, 127]).unwrap();
        assert!(!c.event(cc));
        c.arm(true);
        assert!(!c.event(MidiEvent::parse(&[0x93, 60, 100]).unwrap()));
        assert!(c.event(cc));
        assert_eq!(c.assignment(), [3, 7]);
        assert_eq!(c.sample(), [1., 1.]);
        assert_eq!(c.sample(), [1., 0.]);
        assert!(!c.event(MidiEvent::parse(&[0xb2, 7, 64]).unwrap()));
        assert!(!c.event(MidiEvent::parse(&[0xb3, 8, 64]).unwrap()));
        assert!(c.control(339, 1.));
        assert!(c.control(340, -1.));
        assert!(c.event(MidiEvent::parse(&[0xb3, 7, 0]).unwrap()));
        assert_eq!(c.sample(), [1., 1.]);
        c.arm(true);
        assert!(c.event(MidiEvent::parse(&[0xb4, 74, 127]).unwrap()));
        assert_eq!(c.assignment(), [4, 74]);
        assert_eq!(c.sample(), [-1., 1.]);
        assert!(!c.control(337, 16.));
        assert!(!c.control(338, 120.));
        assert!(MidiEvent::parse(&[0xb0, 123, 0]).is_some());
        assert!(MidiEvent::parse(&[0xb0, 123, 1]).is_none());
    }
}
fn bend_octaves(value: u16, range: f64) -> f64 {
    let delta = f64::from(value) - 8192.0;
    let normalized = if delta < 0.0 {
        delta / 8192.0
    } else {
        delta / 8191.0
    };
    normalized * range / 12.0
}

/// Channel-local RPN 0,0 pitch-bend sensitivity. Null/other RPNs and NRPN
/// selection never change bend range; unsupported data is ignored.
#[derive(Debug, Clone, Copy)]
struct RpnBend {
    msb: u8,
    lsb: u8,
}
impl Default for RpnBend {
    fn default() -> Self {
        Self { msb: 127, lsb: 127 }
    }
}
impl RpnBend {
    fn control(&mut self, controller: u8, value: u8, current: f64) -> Result<Option<f64>, ()> {
        match controller {
            101 => {
                self.msb = value;
                Ok(None)
            }
            100 => {
                self.lsb = value;
                Ok(None)
            }
            98 | 99 => {
                *self = Self::default();
                Ok(None)
            }
            6 | 38 if self.msb == 0 && self.lsb == 0 => {
                let semitones = current.floor();
                let cents = ((current - semitones) * 100.).round();
                let range = if controller == 6 {
                    f64::from(value) + cents / 100.
                } else if value <= 99 {
                    semitones + f64::from(value) / 100.
                } else {
                    return Err(());
                };
                if (0.0..=48.).contains(&range) {
                    Ok(Some(range))
                } else {
                    Err(())
                }
            }
            _ => Err(()),
        }
    }
}
/// Last-note priority, bounded held notes on a selected channel.
#[derive(Debug, Clone)]
pub(crate) struct MidiMono {
    channel: u8,
    priority: u8,
    glide_seconds: f64,
    glide_value: f64,
    glide_target: f64,
    glide_delta: f64,
    glide_remaining: u32,
    glide_gate: bool,
    held: [u8; 128],
    physical: [bool; 128],
    sustain: bool,
    sostenuto: bool,
    captured: [bool; 128],
    len: usize,
    pitch: f64,
    bend: u16,
    bend_range: f64,
    rpn: RpnBend,
    tuning: Tuning,
    degree_offset: f64,
}
impl Default for MidiMono {
    fn default() -> Self {
        Self {
            channel: 0,
            priority: 0,
            glide_seconds: 0.,
            glide_value: 0.,
            glide_target: 0.,
            glide_delta: 0.,
            glide_remaining: 0,
            glide_gate: false,
            held: [0; 128],
            physical: [false; 128],
            sustain: false,
            sostenuto: false,
            captured: [false; 128],
            len: 0,
            pitch: 0.0,
            bend: 8192,
            bend_range: 2.0,
            rpn: RpnBend::default(),
            tuning: Tuning::default(),
            degree_offset: 0.0,
        }
    }
}
impl MidiMono {
    pub(crate) fn recover(&mut self) {
        self.len = 0;
        self.physical.fill(false);
        self.glide_gate = false;
        self.glide_remaining = 0;
        self.sustain = false;
        self.sostenuto = false;
        self.rpn = RpnBend::default();
        self.captured.fill(false);
        self.pitch = 0.;
        self.bend = 8192;
    }
    pub(crate) fn silence_channel(&mut self, channel: u8) {
        if self.channel == channel {
            self.len = 0;
            self.physical.fill(false);
            self.glide_gate = false;
            self.glide_remaining = 0;
            self.sustain = false;
            self.sostenuto = false;
            self.rpn = RpnBend::default();
            self.captured.fill(false);
            self.pitch = 0.0;
        }
    }
    pub(crate) fn tuning_control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            344 if (-12.0..=12.0).contains(&value) => self.degree_offset = value,
            345 if (1.0..=128.0).contains(&value) && value.fract() == 0.0 => {
                let mut next = Tuning::equal_divisions(value as usize).unwrap();
                next.preserve_reference(&self.tuning);
                self.tuning = next;
            }
            736 if (0.0..=127.).contains(&value) && value.fract() == 0. => {
                let (_, hz) = self.tuning.reference();
                self.tuning.set_reference(value as u8, hz);
            }
            737 if (220.0..=880.).contains(&value) => {
                let (note, _) = self.tuning.reference();
                self.tuning.set_reference(note, value);
            }
            _ => return false,
        }
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_key_map(&mut self, text: &str) -> bool {
        if !self.tuning.set_key_map(text) {
            return false;
        }
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_tuning(&mut self, mut tuning: Tuning) {
        tuning.preserve_reference(&self.tuning);
        self.tuning = tuning;
        self.refresh_tuning();
    }
    fn refresh_tuning(&mut self) {
        let mut kept = 0;
        for i in 0..self.len {
            let note = self.held[i];
            if self
                .tuning
                .fractional_cv((f64::from(note) + self.degree_offset).clamp(0., 127.))
                .is_some()
            {
                self.held[kept] = note;
                kept += 1;
            } else {
                self.physical[usize::from(note)] = false;
                self.captured[usize::from(note)] = false;
            }
        }
        self.len = kept;
        if self.len > 0 {
            let note = match self.priority {
                1 => *self.held[..self.len].iter().min().unwrap(),
                2 => *self.held[..self.len].iter().max().unwrap(),
                _ => self.held[self.len - 1],
            };
            self.pitch = self
                .tuning
                .fractional_cv((f64::from(note) + self.degree_offset).clamp(0., 127.))
                .unwrap_or(0.);
        } else {
            self.glide_gate = false;
            self.glide_remaining = 0;
        }
    }
    pub(crate) fn set_priority(&mut self, value: f64) -> bool {
        if !(0.0..=2.).contains(&value) || value.fract() != 0. {
            return false;
        }
        self.priority = value as u8;
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_channel(&mut self, channel: u8) -> bool {
        if channel >= 16 {
            return false;
        }
        self.channel = channel;
        self.len = 0;
        self.physical.fill(false);
        self.glide_gate = false;
        self.glide_remaining = 0;
        self.sustain = false;
        self.sostenuto = false;
        self.rpn = RpnBend::default();
        self.captured.fill(false);
        self.pitch = 0.0;
        self.bend = 8192;
        true
    }
    pub(crate) fn set_bend_range(&mut self, channel: u8, semitones: f64) -> bool {
        if channel != self.channel || !semitones.is_finite() || !(0.0..=48.0).contains(&semitones) {
            return false;
        }
        self.bend_range = semitones;
        true
    }
    fn release_deferred(&mut self) {
        let mut kept = 0;
        for index in 0..self.len {
            let note = self.held[index];
            if self.physical[note as usize] || self.sustain || self.captured[note as usize] {
                self.held[kept] = note;
                kept += 1;
            }
        }
        self.len = kept;
        self.refresh_tuning();
    }
    pub(crate) fn event(&mut self, event: MidiEvent) -> bool {
        if !event.valid() {
            return false;
        }
        if let MidiEvent::PitchBend { channel, value } = event {
            if channel != self.channel {
                return false;
            }
            self.bend = value;
            return true;
        }
        if let MidiEvent::ControlChange {
            channel,
            controller: mode @ (120 | 123),
            ..
        } = event
        {
            if channel != self.channel {
                return false;
            }
            self.physical.fill(false);
            if mode == 120 {
                self.len = 0;
                self.captured.fill(false);
            } else {
                self.release_deferred();
            }
            return true;
        }
        if let MidiEvent::ControlChange {
            channel,
            controller: 64,
            value,
        } = event
        {
            if channel != self.channel {
                return false;
            }
            self.sustain = value >= 64;
            self.release_deferred();
            return true;
        }
        if let MidiEvent::ControlChange {
            channel,
            controller: 66,
            value,
        } = event
        {
            if channel != self.channel {
                return false;
            }
            let down = value >= 64;
            if down && !self.sostenuto {
                self.captured = self.physical;
            } else if !down {
                self.captured.fill(false);
            }
            self.sostenuto = down;
            self.release_deferred();
            return true;
        }
        if let MidiEvent::ControlChange {
            channel,
            controller,
            value,
        } = event
        {
            if channel != self.channel {
                return false;
            }
            return match self.rpn.control(controller, value, self.bend_range) {
                Ok(Some(range)) => {
                    self.bend_range = range;
                    true
                }
                Ok(None) => true,
                Err(()) => false,
            };
        }
        let key = match event {
            MidiEvent::NoteOn { key, .. } | MidiEvent::NoteOff { key, .. } => key,
            _ => return false,
        };
        if key.channel != self.channel {
            return false;
        }
        let on = matches!(event, MidiEvent::NoteOn { .. });
        if on
            && self
                .tuning
                .fractional_cv((f64::from(key.note) + self.degree_offset).clamp(0., 127.))
                .is_none()
        {
            return false;
        }
        self.physical[key.note as usize] = on;
        if !on && (self.sustain || self.captured[key.note as usize]) {
            return true;
        }
        if let Some(index) = self.held[..self.len].iter().position(|&v| v == key.note) {
            self.held.copy_within(index + 1..self.len, index);
            self.len -= 1;
        }
        if matches!(event, MidiEvent::NoteOn { .. }) {
            self.held[self.len] = key.note;
            self.len += 1;
        }
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_glide(&mut self, seconds: f64) -> bool {
        if !(0.0..=2.).contains(&seconds) {
            return false;
        }
        self.glide_seconds = seconds;
        self.glide_gate = false;
        self.glide_remaining = 0;
        true
    }
    pub(crate) fn sample_glide(&mut self, rate: f64) -> [f64; 2] {
        let gate = self.len > 0;
        if self.glide_seconds == 0. || !gate || !self.glide_gate {
            self.glide_value = self.pitch;
            self.glide_target = self.pitch;
            self.glide_remaining = 0;
            self.glide_gate = gate;
            return self.sample();
        }
        if self.glide_target != self.pitch {
            self.glide_target = self.pitch;
            self.glide_remaining = (self.glide_seconds * rate).round().max(1.) as u32;
            self.glide_delta =
                (self.glide_target - self.glide_value) / f64::from(self.glide_remaining);
        }
        if self.glide_remaining > 0 {
            self.glide_remaining -= 1;
            if self.glide_remaining == 0 {
                self.glide_value = self.glide_target;
            } else {
                self.glide_value += self.glide_delta;
            }
        }
        [
            self.glide_value + bend_octaves(self.bend, self.bend_range),
            1.,
        ]
    }
    pub(crate) fn sample(&self) -> [f64; 2] {
        [
            self.pitch + bend_octaves(self.bend, self.bend_range),
            f64::from(self.len > 0),
        ]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_note_messages_and_zero_velocity_off() {
        assert_eq!(
            MidiEvent::parse(&[0x93, 69, 127]),
            Some(MidiEvent::NoteOn {
                key: NoteId {
                    channel: 3,
                    note: 69
                },
                velocity: 127
            })
        );
        assert_eq!(
            MidiEvent::parse(&[0x93, 69, 0]),
            Some(MidiEvent::NoteOff {
                key: NoteId {
                    channel: 3,
                    note: 69
                },
                velocity: 0
            })
        );
        for bytes in [
            &[0x90, 128, 1][..],
            &[0x90, 60, 129],
            &[0x90, 60],
            &[0x70, 60, 1],
        ] {
            assert!(MidiEvent::parse(bytes).is_none());
        }
        assert!(
            !MidiEvent::NoteOn {
                key: NoteId {
                    channel: 16,
                    note: 60
                },
                velocity: 1
            }
            .valid()
        );
    }
    #[test]
    fn mono_last_note_priority_releases_to_held_note() {
        let mut m = MidiMono::default();
        assert_eq!(m.sample(), [0.0, 0.0]);
        assert!(m.set_channel(2));
        assert!(!m.set_channel(16));
        for (bytes, want) in [
            ([0x92, 69, 100], [0.0, 1.0]),
            ([0x92, 81, 100], [1.0, 1.0]),
            ([0x82, 81, 0], [0.0, 1.0]),
            ([0x92, 69, 0], [0.0, 0.0]),
        ] {
            assert!(m.event(MidiEvent::parse(&bytes).unwrap()));
            assert_eq!(m.sample(), want);
        }
        assert!(!m.event(MidiEvent::parse(&[0x90, 69, 100]).unwrap()));
        for note in 0..128 {
            assert!(m.event(MidiEvent::parse(&[0x92, note, 1]).unwrap()));
        }
        assert_eq!(m.len, 128);
        assert!(m.event(MidiEvent::parse(&[0x92, 69, 127]).unwrap()));
        assert_eq!(m.len, 128);
        assert_eq!(m.sample(), [0.0, 1.0]);
    }
}

pub const MAX_VOICES: usize = 16;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MpeZone {
    #[default]
    Off,
    Lower(u8),
    Upper(u8),
}
impl MpeZone {
    fn master(self) -> Option<u8> {
        match self {
            Self::Off => None,
            Self::Lower(_) => Some(0),
            Self::Upper(_) => Some(15),
        }
    }
    fn member(self, channel: u8) -> bool {
        match self {
            Self::Off => channel < 16,
            Self::Lower(n) => channel > 0 && channel <= n,
            Self::Upper(n) => channel < 15 && channel >= 15 - n,
        }
    }
    fn valid(self) -> bool {
        match self {
            Self::Off => true,
            Self::Lower(n) | Self::Upper(n) => (1..=15).contains(&n),
        }
    }
}
impl MidiEvent {
    fn channel(self) -> u8 {
        match self {
            Self::NoteOn { key, .. }
            | Self::NoteOff { key, .. }
            | Self::PolyPressure { key, .. } => key.channel,
            Self::ChannelPressure { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::Timbre { channel, .. }
            | Self::ControlChange { channel, .. } => channel,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceModulation {
    pub pitch_octaves: f64,
    pub level: f64,
    pub vibrato_hz: f64,
    pub vibrato_depth: f64,
}
impl Default for VoiceModulation {
    fn default() -> Self {
        Self {
            pitch_octaves: 0.0,
            level: 1.0,
            vibrato_hz: 5.0,
            vibrato_depth: 0.0,
        }
    }
}
impl VoiceModulation {
    fn valid(self) -> bool {
        self.pitch_octaves.is_finite()
            && (-4.0..=4.0).contains(&self.pitch_octaves)
            && self.level.is_finite()
            && (0.0..=1.0).contains(&self.level)
            && self.vibrato_hz.is_finite()
            && (0.01..=40.0).contains(&self.vibrato_hz)
            && self.vibrato_depth.is_finite()
            && (0.0..=1.0).contains(&self.vibrato_depth)
    }
}
#[derive(Debug, Clone, Copy, Default)]
struct PolyVoice {
    key: Option<NoteId>,
    phase: f64,
    frequency: f64,
    modulation: VoiceModulation,
    lfo_phase: f64,
    velocity: u8,
    pressure: u8,
    held: bool,
    physical: bool,
    sostenuto_mask: u16,
    age: u64,
    envelope: f64,
    release_step: f64,
    last: f64,
    tail: f64,
    tail_left: u32,
    tail_length: u32,
}
#[derive(Debug, Clone)]
pub(crate) struct PolySynth {
    voices: [PolyVoice; MAX_VOICES],
    limit: usize,
    rate: f64,
    attack: u32,
    release: u32,
    steal: bool,
    steal_policy: u8,
    velocity_sensitivity: f64,
    pressure_depth: f64,
    channel_pressure: [u8; 16],
    sustain: [bool; 16],
    sostenuto: [bool; 16],
    bend: [u16; 16],
    bend_range: [f64; 16],
    rpn: [RpnBend; 16],
    zone: MpeZone,
    timbre: [u8; 16],
    tuning: Tuning,
    degree_offset: f64,
    age: u64,
}
impl PolySynth {
    pub(crate) fn recover(&mut self) {
        self.voices.fill(PolyVoice::default());
        self.sustain.fill(false);
        self.sostenuto.fill(false);
        self.rpn.fill(RpnBend::default());
        self.bend = [8192; 16];
        self.channel_pressure = [0; 16];
        self.timbre = [0; 16];
        self.age = 0;
    }
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            voices: [PolyVoice::default(); MAX_VOICES],
            limit: 8,
            rate: f64::from(rate),
            attack: 0,
            release: 0,
            steal: false,
            steal_policy: 0,
            velocity_sensitivity: 0.0,
            pressure_depth: 0.0,
            channel_pressure: [0; 16],
            sustain: [false; 16],
            sostenuto: [false; 16],
            bend: [8192; 16],
            bend_range: [2.0; 16],
            rpn: [RpnBend::default(); 16],
            zone: MpeZone::Off,
            timbre: [0; 16],
            tuning: Tuning::default(),
            degree_offset: 0.0,
            age: 0,
        }
    }
    pub(crate) fn silence_channel(&mut self, channel: u8) {
        if channel >= 16 {
            return;
        }
        self.sustain[channel as usize] = false;
        self.sostenuto[channel as usize] = false;
        self.rpn[channel as usize] = RpnBend::default();
        for voice in &mut self.voices[..self.limit] {
            voice.sostenuto_mask &= !(1u16 << channel);
            if voice.key.is_some_and(|key| key.channel == channel) {
                *voice = PolyVoice::default();
            }
        }
        self.release_deferred();
    }
    fn sustained(pedals: &[bool; 16], zone: MpeZone, channel: u8) -> bool {
        pedals[channel as usize] || zone.master().is_some_and(|master| pedals[master as usize])
    }
    fn release_voice(voice: &mut PolyVoice, release: u32) {
        if release == 0 || voice.envelope == 0. {
            *voice = PolyVoice::default();
        } else {
            voice.held = false;
            voice.release_step = voice.envelope / f64::from(release);
        }
    }
    fn release_deferred(&mut self) {
        let pedals = self.sustain;
        let zone = self.zone;
        let release = self.release;
        for voice in &mut self.voices[..self.limit] {
            if voice.held
                && !voice.physical
                && voice.sostenuto_mask == 0
                && voice
                    .key
                    .is_some_and(|key| !Self::sustained(&pedals, zone, key.channel))
            {
                Self::release_voice(voice, release);
            }
        }
    }
    pub(crate) fn tuning_control(&mut self, parameter: u32, value: f64) -> bool {
        match parameter {
            344 if (-12.0..=12.0).contains(&value) => self.degree_offset = value,
            345 if (1.0..=128.0).contains(&value) && value.fract() == 0.0 => {
                let mut next = Tuning::equal_divisions(value as usize).unwrap();
                next.preserve_reference(&self.tuning);
                self.tuning = next;
            }
            736 if (0.0..=127.).contains(&value) && value.fract() == 0. => {
                let (_, hz) = self.tuning.reference();
                self.tuning.set_reference(value as u8, hz);
            }
            737 if (220.0..=880.).contains(&value) => {
                let (note, _) = self.tuning.reference();
                self.tuning.set_reference(note, value);
            }
            _ => return false,
        }
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_key_map(&mut self, text: &str) -> bool {
        if !self.tuning.set_key_map(text) {
            return false;
        }
        self.refresh_tuning();
        true
    }
    pub(crate) fn set_tuning(&mut self, mut tuning: Tuning) {
        tuning.preserve_reference(&self.tuning);
        self.tuning = tuning;
        self.refresh_tuning();
    }
    fn refresh_tuning(&mut self) {
        for v in &mut self.voices[..self.limit] {
            if let Some(key) = v.key {
                if let Some(cv) = self
                    .tuning
                    .fractional_cv((f64::from(key.note) + self.degree_offset).clamp(0., 127.))
                {
                    v.frequency = 440. * cv.exp2();
                } else {
                    *v = PolyVoice::default();
                }
            }
        }
    }
    pub(crate) fn set_mpe_zone(&mut self, zone: MpeZone) -> bool {
        if !zone.valid() || self.active() != 0 {
            return false;
        }
        self.zone = zone;
        self.sustain.fill(false);
        self.sostenuto.fill(false);
        self.rpn.fill(RpnBend::default());
        self.bend = [8192; 16];
        self.channel_pressure = [0; 16];
        self.timbre = [0; 16];
        self.bend_range = [2.0; 16];
        if zone != MpeZone::Off {
            for channel in 0..16 {
                if zone.member(channel) {
                    self.bend_range[usize::from(channel)] = 48.0;
                }
            }
        }
        true
    }
    pub(crate) fn set_bend_range(&mut self, channel: u8, semitones: f64) -> bool {
        if channel >= 16 || !semitones.is_finite() || !(0.0..=48.0).contains(&semitones) {
            return false;
        }
        self.bend_range[usize::from(channel)] = semitones;
        true
    }
    pub(crate) fn configure_expression(&mut self, velocity: f64, pressure: f64) -> bool {
        if ![velocity, pressure]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        {
            return false;
        }
        self.velocity_sensitivity = velocity;
        self.pressure_depth = pressure;
        true
    }
    pub(crate) fn configure_behavior(&mut self, attack: f64, release: f64, steal: bool) -> bool {
        if ![attack, release]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=10.0).contains(&v))
        {
            return false;
        }
        self.attack = (attack * self.rate).round() as u32;
        self.release = (release * self.rate).round() as u32;
        self.steal = steal;
        true
    }
    pub(crate) fn allocation_control(&mut self, id: u32, value: f64) -> bool {
        match id {
            732 if (0.0..=2.).contains(&value) && value.fract() == 0. => {
                self.steal_policy = value as u8;
                true
            }
            733 if value == 0. || value == 1. => {
                self.steal = value == 1.;
                true
            }
            734 if (1.0..=MAX_VOICES as f64).contains(&value) && value.fract() == 0. => {
                self.set_count(value as usize)
            }
            _ => false,
        }
    }
    pub(crate) fn set_count(&mut self, count: usize) -> bool {
        if !(1..=MAX_VOICES).contains(&count) || self.active() != 0 {
            return false;
        }
        self.limit = count;
        true
    }
    pub(crate) fn active(&self) -> usize {
        self.voices[..self.limit]
            .iter()
            .filter(|v| v.key.is_some())
            .count()
    }
    pub(crate) fn event(&mut self, event: MidiEvent) -> bool {
        if !event.valid() {
            return false;
        }
        let channel = event.channel();
        if self.zone != MpeZone::Off {
            let member = self.zone.member(channel);
            if matches!(
                event,
                MidiEvent::NoteOn { .. }
                    | MidiEvent::NoteOff { .. }
                    | MidiEvent::PolyPressure { .. }
            ) && !member
            {
                return false;
            }
            if !member && self.zone.master() != Some(channel) {
                return false;
            }
        }
        match event {
            MidiEvent::NoteOn { key, velocity } => {
                let Some(cv) = self
                    .tuning
                    .fractional_cv((f64::from(key.note) + self.degree_offset).clamp(0., 127.))
                else {
                    return false;
                };
                let existing = self.voices[..self.limit]
                    .iter()
                    .position(|v| v.key == Some(key));
                let free = self.voices[..self.limit]
                    .iter()
                    .position(|v| v.key.is_none());
                let fallback = if self.steal {
                    let voices = &self.voices[..self.limit];
                    let selected = match self.steal_policy {
                        1 => voices.iter().enumerate().min_by_key(|(_, v)| v.age),
                        2 => voices.iter().enumerate().min_by(|(_, a), (_, b)| {
                            a.envelope.total_cmp(&b.envelope).then(a.age.cmp(&b.age))
                        }),
                        _ => voices
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, v)| (v.held, v.age)),
                    };
                    selected.map(|(i, _)| i)
                } else {
                    None
                };
                let Some(i) = existing.or(free).or(fallback) else {
                    return false;
                };
                let tail = if self.attack > 0 {
                    self.voices[i].last
                } else {
                    0.0
                };
                let tail_length = if tail != 0.0 { self.attack.min(64) } else { 0 };
                self.age = self.age.saturating_add(1);
                self.voices[i] = PolyVoice {
                    key: Some(key),
                    phase: 0.0,
                    frequency: 440. * cv.exp2(),
                    modulation: VoiceModulation::default(),
                    lfo_phase: 0.0,
                    velocity,
                    pressure: 0,
                    held: true,
                    physical: true,
                    sostenuto_mask: 0,
                    age: self.age,
                    envelope: if self.attack == 0 { 1.0 } else { 0.0 },
                    last: tail,
                    tail,
                    tail_left: tail_length,
                    tail_length,
                    release_step: 0.0,
                };
                true
            }
            MidiEvent::NoteOff { key, .. } => {
                let Some(voice) = self.voices[..self.limit]
                    .iter_mut()
                    .find(|v| v.key == Some(key))
                else {
                    return false;
                };
                if !voice.physical {
                    return false;
                }
                voice.physical = false;
                if voice.sostenuto_mask == 0
                    && !Self::sustained(&self.sustain, self.zone, key.channel)
                {
                    Self::release_voice(voice, self.release);
                }
                true
            }
            MidiEvent::PolyPressure { key, pressure } => {
                let Some(voice) = self.voices[..self.limit]
                    .iter_mut()
                    .find(|v| v.key == Some(key))
                else {
                    return false;
                };
                voice.pressure = pressure;
                true
            }
            MidiEvent::ChannelPressure { channel, pressure } => {
                self.channel_pressure[usize::from(channel)] = pressure;
                true
            }
            MidiEvent::PitchBend { channel, value } => {
                self.bend[usize::from(channel)] = value;
                true
            }
            MidiEvent::ControlChange {
                channel,
                controller: mode @ (120 | 123),
                ..
            } => {
                let master = self.zone.master() == Some(channel);
                let pedals = self.sustain;
                let zone = self.zone;
                let release = self.release;
                for voice in &mut self.voices[..self.limit] {
                    if let Some(key) = voice.key
                        && (key.channel == channel || master && zone.member(key.channel))
                    {
                        if mode == 120 {
                            *voice = PolyVoice::default();
                        } else if voice.held {
                            voice.physical = false;
                            if voice.sostenuto_mask == 0
                                && !Self::sustained(&pedals, zone, key.channel)
                            {
                                Self::release_voice(voice, release);
                            }
                        }
                    }
                }
                true
            }
            MidiEvent::ControlChange {
                channel,
                controller: 64,
                value,
            } => {
                self.sustain[channel as usize] = value >= 64;
                self.release_deferred();
                true
            }
            MidiEvent::ControlChange {
                channel,
                controller: 66,
                value,
            } => {
                let down = value >= 64;
                let old = self.sostenuto[channel as usize];
                let bit = 1u16 << channel;
                let zone = self.zone;
                for voice in &mut self.voices[..self.limit] {
                    if down
                        && !old
                        && voice.physical
                        && voice.key.is_some_and(|key| {
                            key.channel == channel
                                || zone.master() == Some(channel) && zone.member(key.channel)
                        })
                    {
                        voice.sostenuto_mask |= bit;
                    } else if !down {
                        voice.sostenuto_mask &= !bit;
                    }
                }
                self.sostenuto[channel as usize] = down;
                self.release_deferred();
                true
            }
            MidiEvent::ControlChange {
                channel,
                controller,
                value,
            } => {
                let ch = channel as usize;
                match self.rpn[ch].control(controller, value, self.bend_range[ch]) {
                    Ok(Some(range)) => {
                        self.bend_range[ch] = range;
                        true
                    }
                    Ok(None) => true,
                    Err(()) => false,
                }
            }
            MidiEvent::Timbre { channel, value } => {
                if self.zone == MpeZone::Off {
                    return false;
                }
                self.timbre[usize::from(channel)] = value;
                true
            }
        }
    }
    pub(crate) fn set_voice_modulation(
        &mut self,
        key: NoteId,
        modulation: VoiceModulation,
    ) -> bool {
        if !key.valid() || !modulation.valid() {
            return false;
        }
        let Some(voice) = self.voices[..self.limit]
            .iter_mut()
            .find(|v| v.key == Some(key))
        else {
            return false;
        };
        voice.modulation = modulation;
        true
    }
    pub(crate) fn sample(&mut self) -> f64 {
        let mut sum = 0.0;
        for voice in &mut self.voices[..self.limit] {
            if let Some(key) = voice.key {
                let m = voice.modulation;
                if voice.held {
                    voice.envelope = if self.attack == 0 {
                        1.0
                    } else {
                        (voice.envelope + 1.0 / f64::from(self.attack)).min(1.0)
                    };
                } else {
                    voice.envelope = (voice.envelope - voice.release_step).max(0.0);
                }
                let tail = if voice.tail_left > 0 {
                    let tail =
                        voice.tail * f64::from(voice.tail_left) / f64::from(voice.tail_length);
                    voice.tail_left -= 1;
                    tail
                } else {
                    0.0
                };
                let velocity =
                    1.0 - self.velocity_sensitivity * (1.0 - f64::from(voice.velocity) / 127.0);
                let pressure = voice
                    .pressure
                    .max(self.channel_pressure[usize::from(key.channel)])
                    .max(
                        self.zone
                            .master()
                            .map_or(0, |c| self.channel_pressure[usize::from(c)]),
                    );
                let aftertouch = 1.0 - self.pressure_depth * (1.0 - f64::from(pressure) / 127.0);
                let sine = (voice.phase * std::f64::consts::TAU).sin();
                let timbre = if self.zone == MpeZone::Off {
                    0.0
                } else {
                    f64::from(
                        self.timbre[usize::from(key.channel)].max(
                            self.zone
                                .master()
                                .map_or(0, |c| self.timbre[usize::from(c)]),
                        ),
                    ) / 127.0
                };
                let triangle = 1.0 - 4.0 * (voice.phase - 0.5).abs();
                let value = (sine * (1.0 - timbre) + triangle * timbre)
                    * m.level
                    * voice.envelope
                    * velocity
                    * aftertouch
                    + tail;
                voice.last = value;
                sum += value;
                let pitch = m.pitch_octaves
                    + (voice.lfo_phase * std::f64::consts::TAU).sin() * m.vibrato_depth
                    + bend_octaves(
                        self.bend[usize::from(key.channel)],
                        self.bend_range[usize::from(key.channel)],
                    )
                    + self.zone.master().map_or(0.0, |c| {
                        bend_octaves(self.bend[usize::from(c)], self.bend_range[usize::from(c)])
                    });
                let frequency = if pitch == 0.0 {
                    voice.frequency
                } else {
                    voice.frequency * pitch.exp2()
                };
                voice.phase = (voice.phase + (frequency / self.rate).min(0.45)).fract();
                voice.lfo_phase = (voice.lfo_phase + m.vibrato_hz / self.rate).fract();
                if !voice.held && voice.envelope <= 1e-12 && voice.tail_left == 0 {
                    *voice = PolyVoice::default();
                }
            }
        }
        (sum / self.limit as f64).clamp(-1.0, 1.0)
    }
}
#[cfg(test)]
mod poly_tests {
    use super::*;
    fn on(channel: u8, note: u8) -> MidiEvent {
        MidiEvent::NoteOn {
            key: NoteId { channel, note },
            velocity: 100,
        }
    }
    fn off(channel: u8, note: u8) -> MidiEvent {
        MidiEvent::NoteOff {
            key: NoteId { channel, note },
            velocity: 0,
        }
    }
    #[test]
    fn per_note_pitch_level_and_vibrato_are_independent() {
        let mut p = PolySynth::new(48000);
        p.set_count(2);
        p.event(on(0, 69));
        p.event(on(1, 69));
        let a = NoteId {
            channel: 0,
            note: 69,
        };
        let b = NoteId {
            channel: 1,
            note: 69,
        };
        assert!(p.set_voice_modulation(
            a,
            VoiceModulation {
                pitch_octaves: 1.0,
                ..VoiceModulation::default()
            }
        ));
        assert!(p.set_voice_modulation(
            b,
            VoiceModulation {
                level: 0.0,
                ..VoiceModulation::default()
            }
        ));
        assert!(!p.set_voice_modulation(
            a,
            VoiceModulation {
                vibrato_depth: f64::NAN,
                ..VoiceModulation::default()
            }
        ));
        p.sample();
        assert!((p.sample() - 0.5 * (880.0 / 48000.0 * std::f64::consts::TAU).sin()).abs() < 1e-12);
        assert!(p.set_voice_modulation(
            a,
            VoiceModulation {
                vibrato_hz: 7.0,
                vibrato_depth: 0.5,
                ..VoiceModulation::default()
            }
        ));
        let mut twin = p.clone();
        for _ in 0..4096 {
            assert_eq!(p.sample(), twin.sample());
        }
        assert_ne!(p.voices[0].lfo_phase, p.voices[1].lfo_phase);
    }

    #[test]
    fn release_is_bounded_and_oldest_or_releasing_voice_is_stolen() {
        let mut p = PolySynth::new(8000);
        assert!(p.set_count(2));
        assert!(p.configure_behavior(0.001, 0.002, true));
        assert!(!p.configure_behavior(f64::NAN, 0.0, true));
        p.event(on(0, 60));
        p.event(on(0, 61));
        for _ in 0..8 {
            p.sample();
        }
        let old = p.voices[0].last;
        assert!(p.event(on(0, 62)));
        assert_eq!(p.voices[0].key.unwrap().note, 62);
        assert!((p.voices[0].tail - old).abs() < 1e-12);
        assert!(!p.event(off(0, 60)));
        for _ in 0..8 {
            p.sample();
        }
        assert!(p.event(off(0, 62)));
        assert_eq!(p.active(), 2);
        assert!(p.event(on(0, 63)));
        assert_eq!(p.voices[0].key.unwrap().note, 63);
        for _ in 0..8 {
            p.sample();
        }
        assert!(p.event(off(0, 63)));
        assert!(p.event(off(0, 61)));
        for _ in 0..16 {
            assert!(p.sample().is_finite());
        }
        assert_eq!(p.active(), 0);
        assert_eq!(p.sample(), 0.0);
    }

    #[test]
    fn expression_is_independent_by_note_and_channel() {
        let mut p = PolySynth::new(48000);
        p.set_count(2);
        assert!(p.configure_expression(1.0, 1.0));
        assert!(!p.configure_expression(1.1, 0.0));
        p.event(MidiEvent::parse(&[0x90, 69, 64]).unwrap());
        p.event(MidiEvent::parse(&[0x91, 69, 127]).unwrap());
        assert!(p.event(MidiEvent::parse(&[0xa0, 69, 127]).unwrap()));
        assert!(p.event(MidiEvent::parse(&[0xd1, 0]).unwrap()));
        assert!(MidiEvent::parse(&[0xd1, 128]).is_none());
        assert!(MidiEvent::parse(&[0xa0, 128, 1]).is_none());
        p.sample();
        let y = p.sample();
        let sine = (440.0 / 48000.0 * std::f64::consts::TAU).sin();
        assert!((y - sine * 0.5 * 64.0 / 127.0).abs() < 1e-12);
        assert!(p.event(MidiEvent::parse(&[0xd1, 127]).unwrap()));
        let y = p.sample();
        let sine2 = (880.0 / 48000.0 * std::f64::consts::TAU).sin();
        assert!((y - sine2 * 0.5 * (1.0 + 64.0 / 127.0)).abs() < 1e-12);
    }

    #[test]
    fn fourteen_bit_pitch_bend_has_independent_channel_range_and_exact_endpoints() {
        assert_eq!(
            MidiEvent::parse(&[0xe3, 127, 127]),
            Some(MidiEvent::PitchBend {
                channel: 3,
                value: 16383
            })
        );
        assert_eq!(
            MidiEvent::parse(&[0xe3, 0, 64]),
            Some(MidiEvent::PitchBend {
                channel: 3,
                value: 8192
            })
        );
        assert_eq!(bend_octaves(0, 12.0), -1.0);
        assert_eq!(bend_octaves(8192, 12.0), 0.0);
        assert_eq!(bend_octaves(16383, 12.0), 1.0);
        let mut p = PolySynth::new(48000);
        p.set_count(2);
        p.event(on(0, 69));
        p.event(on(1, 69));
        assert!(p.set_bend_range(0, 12.0));
        assert!(!p.set_bend_range(16, 12.0));
        p.event(MidiEvent::parse(&[0xe0, 127, 127]).unwrap());
        p.sample();
        let want = 0.5
            * ((880.0 / 48000.0 * std::f64::consts::TAU).sin()
                + (440.0 / 48000.0 * std::f64::consts::TAU).sin());
        assert!((p.sample() - want).abs() < 1e-12);
        let mut mono = MidiMono::default();
        mono.set_bend_range(0, 12.0);
        mono.event(on(0, 69));
        mono.event(MidiEvent::parse(&[0xe0, 0, 0]).unwrap());
        assert_eq!(mono.sample(), [-1.0, 1.0]);
    }

    #[test]
    fn mpe_zone_member_expression_and_master_bend_are_independent() {
        let mut p = PolySynth::new(48000);
        p.set_count(2);
        assert!(p.set_mpe_zone(MpeZone::Lower(2)));
        assert!(!p.event(on(0, 69)));
        assert!(!p.event(on(3, 69)));
        assert!(p.event(on(1, 69)));
        assert!(p.event(on(2, 69)));
        assert!(!p.set_mpe_zone(MpeZone::Upper(2)));
        p.set_bend_range(0, 12.0);
        p.set_bend_range(1, 12.0);
        p.event(MidiEvent::parse(&[0xe0, 127, 127]).unwrap());
        p.event(MidiEvent::parse(&[0xe1, 127, 127]).unwrap());
        p.sample();
        assert!((p.voices[0].phase - 1760.0 / 48000.0).abs() < 1e-12);
        assert!((p.voices[1].phase - 880.0 / 48000.0).abs() < 1e-12);
        assert_eq!(
            MidiEvent::parse(&[0xb1, 74, 127]),
            Some(MidiEvent::Timbre {
                channel: 1,
                value: 127
            })
        );
        assert!(p.event(MidiEvent::parse(&[0xb1, 74, 127]).unwrap()));
        let want = 0.5
            * (1.0 - 4.0 * (p.voices[0].phase - 0.5).abs()
                + (p.voices[1].phase * std::f64::consts::TAU).sin());
        assert!((p.sample() - want).abs() < 1e-12);
        p.event(off(1, 69));
        p.event(off(2, 69));
        assert!(p.set_mpe_zone(MpeZone::Upper(2)));
        assert!(!p.set_mpe_zone(MpeZone::Lower(0)));
        assert!(p.event(on(13, 69)));
        assert!(!p.event(on(12, 69)));
    }

    #[test]
    fn scala_tuning_changes_active_voice_frequency_without_resetting_phase() {
        let mut p = PolySynth::new(48000);
        p.set_count(1);
        p.event(on(0, 70));
        p.sample();
        let phase = p.voices[0].phase;
        let tuning = Tuning::parse_scala(
            "Testing two degrees
2
3/2
2
",
        )
        .unwrap();
        p.set_tuning(tuning.clone());
        assert_eq!(p.voices[0].phase, phase);
        assert!((p.voices[0].frequency - 660.0).abs() < 1e-10);
        p.sample();
        assert!((p.voices[0].phase - phase - 660.0 / 48000.0).abs() < 1e-12);
        let mut mono = MidiMono::default();
        mono.event(on(0, 70));
        mono.set_tuning(tuning);
        assert!((mono.sample()[0] - 1.5_f64.log2()).abs() < 1e-12);
    }

    #[test]
    fn degree_offset_retunes_held_and_fresh_notes_without_reset() {
        let mut p = PolySynth::new(48000);
        p.event(on(0, 69));
        p.sample();
        let phase = p.voices[0].phase;
        assert!(p.tuning_control(345, 19.));
        assert!(p.tuning_control(344, 0.5));
        assert_eq!(p.voices[0].phase, phase);
        assert!((p.voices[0].frequency - 440. * (0.5_f64 / 19.).exp2()).abs() < 1e-10);
        assert!(p.event(on(1, 70)));
        assert!((p.voices[1].frequency - 440. * (1.5_f64 / 19.).exp2()).abs() < 1e-10);
        let mut m = MidiMono::default();
        assert!(m.tuning_control(345, 19.));
        m.event(on(0, 69));
        assert!(m.tuning_control(344, -0.5));
        assert!((m.sample()[0] + 0.5 / 19.).abs() < 1e-12);
        assert_eq!(m.sample()[1], 1.);
        assert!(!m.tuning_control(345, 1.5));
        assert!(!m.tuning_control(344, f64::NAN));
        assert!(!p.tuning_control(345, 129.));
    }
    #[test]
    fn allocation_and_independent_note_release() {
        let mut p = PolySynth::new(48000);
        assert!(p.set_count(2));
        assert!(p.event(on(0, 69)));
        assert!(p.event(on(1, 81)));
        assert_eq!(p.active(), 2);
        assert!(!p.event(on(2, 69)));
        assert!(!p.set_count(4));
        assert_eq!(p.sample(), 0.0);
        let expected = ((440.0 / 48000.0 * std::f64::consts::TAU).sin()
            + (880.0 / 48000.0 * std::f64::consts::TAU).sin())
            * 0.5;
        assert!((p.sample() - expected).abs() < 1e-12);
        assert!(p.event(off(1, 81)));
        assert_eq!(p.active(), 1);
        assert!(!p.event(off(1, 81)));
        assert!(p.event(on(1, 69)));
        assert_eq!(p.active(), 2);
        assert!(p.event(on(1, 69)));
        assert_eq!(p.active(), 2);
        assert!(p.event(off(0, 69)));
        assert!(p.event(off(1, 69)));
        assert_eq!(p.sample(), 0.0);
        assert!(p.set_count(16));
    }
}

#[cfg(test)]
mod mono_sustain_tests {
    use super::*;
    #[test]
    fn mono_sustain_defers_released_keys_and_pedal_up_returns_to_physically_held_note() {
        let mut m = MidiMono::default();
        let on = |n| MidiEvent::NoteOn {
            key: NoteId {
                channel: 0,
                note: n,
            },
            velocity: 100,
        };
        let off = |n| MidiEvent::NoteOff {
            key: NoteId {
                channel: 0,
                note: n,
            },
            velocity: 0,
        };
        let pedal = |channel, value| MidiEvent::ControlChange {
            channel,
            controller: 64,
            value,
        };
        assert!(m.event(on(69)));
        assert!(m.event(on(81)));
        assert!(m.event(pedal(0, 127)));
        assert!(m.event(off(81)));
        assert_eq!(m.sample(), [1., 1.]);
        assert!(!m.event(pedal(1, 0)));
        assert_eq!(m.sample(), [1., 1.]);
        assert!(m.event(pedal(0, 63)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(m.event(pedal(0, 64)));
        assert!(m.event(off(69)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(m.event(on(69)));
        assert!(m.event(pedal(0, 0)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(m.event(off(69)));
        assert_eq!(m.sample()[1], 0.);
        assert!(m.event(pedal(0, 127)));
        assert!(m.event(on(69)));
        m.recover();
        assert!(!m.sustain);
        assert_eq!(m.sample()[1], 0.);
    }
}

#[cfg(test)]
mod poly_sustain_tests {
    use super::*;
    #[test]
    fn poly_pedal_defers_only_released_channel_voices_and_mpe_master_releases_members() {
        let mut p = PolySynth::new(8000);
        let on = |channel, note| MidiEvent::NoteOn {
            key: NoteId { channel, note },
            velocity: 100,
        };
        let off = |channel, note| MidiEvent::NoteOff {
            key: NoteId { channel, note },
            velocity: 0,
        };
        let pedal = |channel, value| MidiEvent::ControlChange {
            channel,
            controller: 64,
            value,
        };
        assert!(p.event(on(0, 69)));
        assert!(p.event(on(1, 81)));
        assert!(p.event(pedal(0, 127)));
        assert!(p.event(off(0, 69)));
        assert!(p.event(off(1, 81)));
        assert_eq!(p.active(), 1);
        assert!(!p.voices[0].physical);
        assert!(p.voices[0].held);
        assert!(p.event(on(0, 69)));
        assert!(p.event(pedal(0, 0)));
        assert_eq!(p.active(), 1);
        assert!(p.voices[0].physical);
        assert!(p.event(off(0, 69)));
        assert_eq!(p.active(), 0);
        assert!(p.set_mpe_zone(MpeZone::Lower(3)));
        assert!(p.event(on(1, 69)));
        assert!(p.event(on(2, 81)));
        assert!(p.event(pedal(0, 127)));
        assert!(p.event(off(1, 69)));
        assert!(p.event(off(2, 81)));
        assert_eq!(p.active(), 2);
        assert!(p.event(pedal(2, 127)));
        assert!(p.event(pedal(0, 0)));
        assert_eq!(p.active(), 1);
        assert!(p.voices.iter().any(|v| v.key
            == Some(NoteId {
                channel: 2,
                note: 81
            })));
        assert!(p.event(pedal(2, 0)));
        assert_eq!(p.active(), 0);
        assert!(p.event(pedal(0, 127)));
        p.recover();
        assert!(p.sustain.iter().all(|v| !*v));
    }
}

#[cfg(test)]
mod channel_mode_tests {
    use super::*;
    #[test]
    fn channel_mode_distinguishes_all_notes_release_and_immediate_sound_off() {
        let mut m = MidiMono::default();
        let mut p = PolySynth::new(8000);
        let voice = |channel| MidiEvent::NoteOn {
            key: NoteId { channel, note: 69 },
            velocity: 100,
        };
        let cc = |channel, controller, value| MidiEvent::ControlChange {
            channel,
            controller,
            value,
        };
        assert!(m.event(voice(0)));
        assert!(p.event(voice(0)));
        assert!(p.event(voice(1)));
        assert!(m.event(cc(0, 64, 127)));
        assert!(p.event(cc(0, 64, 127)));
        assert!(m.event(cc(0, 123, 0)));
        assert!(p.event(cc(0, 123, 0)));
        assert_eq!(m.sample()[1], 1.);
        assert_eq!(p.active(), 2);
        assert!(m.event(cc(0, 120, 0)));
        assert!(p.event(cc(0, 120, 0)));
        assert_eq!(m.sample()[1], 0.);
        assert_eq!(p.active(), 1);
        assert!(
            p.voices
                .iter()
                .any(|v| v.key.is_some_and(|k| k.channel == 1))
        );
        assert!(!m.event(cc(1, 120, 0)));
        assert!(!p.event(cc(1, 120, 1)));
        assert!(p.configure_behavior(0., 0.01, false));
        assert!(p.event(cc(1, 123, 0)));
        assert!(p.voices.iter().any(|v| v.key.is_some() && !v.held));
        assert!(p.event(cc(1, 120, 0)));
        assert_eq!(p.active(), 0);
    }
}

#[cfg(test)]
mod sostenuto_tests {
    use super::*;
    #[test]
    fn sostenuto_captures_only_current_physical_keys_and_interacts_with_sustain() {
        let mut m = MidiMono::default();
        let mut p = PolySynth::new(8000);
        let on = |note| MidiEvent::NoteOn {
            key: NoteId { channel: 0, note },
            velocity: 100,
        };
        let off = |note| MidiEvent::NoteOff {
            key: NoteId { channel: 0, note },
            velocity: 0,
        };
        let cc = |controller, value| MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        };
        for e in [on(69), cc(66, 127), on(81), off(81)] {
            assert!(m.event(e));
            assert!(p.event(e));
        }
        assert_eq!(m.sample(), [0., 1.]);
        assert_eq!(p.active(), 1);
        for e in [off(69), cc(64, 127), cc(66, 0)] {
            assert!(m.event(e));
            assert!(p.event(e));
        }
        assert_eq!(m.sample()[1], 1.);
        assert_eq!(p.active(), 1);
        assert!(m.event(cc(64, 0)));
        assert!(p.event(cc(64, 0)));
        assert_eq!(m.sample()[1], 0.);
        assert_eq!(p.active(), 0);
        assert!(p.set_mpe_zone(MpeZone::Lower(2)));
        let note = NoteId {
            channel: 1,
            note: 69,
        };
        assert!(p.event(MidiEvent::NoteOn {
            key: note,
            velocity: 100
        }));
        assert!(p.event(cc(66, 127)));
        assert!(p.event(MidiEvent::ControlChange {
            channel: 1,
            controller: 66,
            value: 127
        }));
        assert!(p.event(MidiEvent::NoteOff {
            key: note,
            velocity: 0
        }));
        assert!(p.event(cc(66, 0)));
        assert_eq!(p.active(), 1);
        assert!(p.event(MidiEvent::ControlChange {
            channel: 1,
            controller: 66,
            value: 0
        }));
        assert_eq!(p.active(), 0);
    }
}

#[cfg(test)]
mod rpn_bend_tests {
    use super::*;
    #[test]
    fn rpn_bend_sensitivity_is_channel_local_bounded_and_null_selection_safe() {
        let mut m = MidiMono::default();
        let mut p = PolySynth::new(8000);
        let cc = |channel, controller, value| MidiEvent::ControlChange {
            channel,
            controller,
            value,
        };
        assert!(!m.event(cc(0, 6, 12)));
        assert!(!p.event(cc(1, 6, 12)));
        for (controller, value) in [(101, 0), (100, 0), (6, 12), (38, 50)] {
            assert!(m.event(cc(0, controller, value)));
            assert!(p.event(cc(1, controller, value)));
        }
        assert_eq!(m.bend_range, 12.5);
        assert_eq!(p.bend_range[1], 12.5);
        assert_eq!(p.bend_range[0], 2.);
        assert!(!m.event(cc(0, 6, 48)));
        assert!(!p.event(cc(1, 38, 100)));
        assert_eq!(m.bend_range, 12.5);
        assert_eq!(p.bend_range[1], 12.5);
        assert!(m.event(cc(0, 101, 127)));
        assert!(!m.event(cc(0, 6, 2)));
        assert_eq!(m.bend_range, 12.5);
        assert!(p.event(cc(1, 99, 0)));
        assert!(!p.event(cc(1, 6, 2)));
        p.recover();
        assert!(!p.event(cc(1, 38, 0)));
    }
}

#[cfg(test)]
mod mono_priority_tests {
    use super::*;
    #[test]
    fn mono_priority_switches_between_last_low_high_and_returns_after_release() {
        let mut m = MidiMono::default();
        let on = |note| MidiEvent::NoteOn {
            key: NoteId { channel: 0, note },
            velocity: 100,
        };
        let off = |note| MidiEvent::NoteOff {
            key: NoteId { channel: 0, note },
            velocity: 0,
        };
        for note in [81, 57, 69] {
            assert!(m.event(on(note)));
        }
        assert_eq!(m.sample(), [0., 1.]);
        assert!(m.set_priority(1.));
        assert_eq!(m.sample(), [-1., 1.]);
        assert!(m.set_priority(2.));
        assert_eq!(m.sample(), [1., 1.]);
        assert!(m.event(off(81)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(m.set_priority(1.));
        assert_eq!(m.sample(), [-1., 1.]);
        assert!(m.event(off(57)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(!m.set_priority(3.));
        assert!(!m.set_priority(1.5));
    }
}

#[cfg(test)]
mod allocation_policy_tests {
    use super::*;
    #[test]
    fn poly_steal_policies_distinguish_released_oldest_and_quietest_without_allocating() {
        let on = |note| MidiEvent::NoteOn {
            key: NoteId { channel: 0, note },
            velocity: 100,
        };
        let off = |note| MidiEvent::NoteOff {
            key: NoteId { channel: 0, note },
            velocity: 0,
        };
        let mut p = PolySynth::new(8000);
        assert!(p.set_count(2));
        assert!(p.configure_behavior(0., 0.1, true));
        assert!(p.event(on(60)));
        assert!(p.event(on(64)));
        assert!(p.event(off(64)));
        p.sample();
        let mut old = p.clone();
        let mut quiet = p.clone();
        assert!(old.allocation_control(732, 1.));
        assert!(quiet.allocation_control(732, 2.));
        for v in [&mut p, &mut old, &mut quiet] {
            assert!(v.event(on(67)));
            assert_eq!(v.active(), 2);
        }
        let has = |v: &PolySynth, note| {
            v.voices
                .iter()
                .any(|voice| voice.key.is_some_and(|k| k.note == note))
        };
        assert!(has(&p, 60) && !has(&p, 64));
        assert!(!has(&old, 60) && has(&old, 64));
        assert!(has(&quiet, 60) && !has(&quiet, 64));
        assert!(!quiet.allocation_control(734, 3.));
        assert!(quiet.allocation_control(733, 0.));
        assert!(!quiet.event(on(70)));
        assert!(!quiet.allocation_control(732, 3.));
    }
}

#[cfg(test)]
mod mono_glide_tests {
    use super::*;
    #[test]
    fn legato_glide_retargets_current_value_and_first_note_after_release_snaps() {
        let mut m = MidiMono::default();
        assert!(m.set_glide(0.001));
        let on = |note| MidiEvent::NoteOn {
            key: NoteId { channel: 0, note },
            velocity: 100,
        };
        let off = |note| MidiEvent::NoteOff {
            key: NoteId { channel: 0, note },
            velocity: 0,
        };
        assert!(m.event(on(69)));
        assert_eq!(m.sample_glide(8000.), [0., 1.]);
        assert!(m.event(on(81)));
        for i in 1..=4 {
            assert_eq!(m.sample_glide(8000.), [f64::from(i) / 8., 1.]);
        }
        assert!(m.event(on(57)));
        let expected = 0.5 - 1.5 / 8.;
        assert_eq!(m.sample_glide(8000.), [expected, 1.]);
        for _ in 0..7 {
            m.sample_glide(8000.);
        }
        assert_eq!(m.sample_glide(8000.), [-1., 1.]);
        assert!(m.event(off(57)));
        assert!(m.event(off(81)));
        assert!(m.event(off(69)));
        assert_eq!(m.sample_glide(8000.)[1], 0.);
        assert!(m.event(on(81)));
        assert_eq!(m.sample_glide(8000.), [1., 1.]);
        assert!(!m.set_glide(2.1));
        assert!(m.set_glide(0.));
    }
}

#[cfg(test)]
mod reference_midi_tests {
    use super::*;
    #[test]
    fn reference_survives_scale_changes_and_retunes_held_notes() {
        let mut m = MidiMono::default();
        assert!(m.event(MidiEvent::NoteOn {
            key: NoteId {
                channel: 0,
                note: 60
            },
            velocity: 100
        }));
        assert!(m.tuning_control(736, 60.));
        assert!(m.tuning_control(737, 880.));
        assert_eq!(m.sample(), [1., 1.]);
        assert!(m.tuning_control(345, 19.));
        assert_eq!(m.sample(), [1., 1.]);
        m.set_tuning(Tuning::parse_scala("Numeric\n2\n700.0\n2").unwrap());
        assert_eq!(m.sample(), [1., 1.]);
        assert!(!m.tuning_control(736, 60.5));
        assert!(!m.tuning_control(737, 881.));
        assert_eq!(m.sample(), [1., 1.]);
    }
}

#[cfg(test)]
mod sparse_midi_tests {
    use super::*;
    #[test]
    fn unmapped_key_does_not_steal_or_trigger_and_mapping_removes_invalid_held_notes() {
        let mut m = MidiMono::default();
        let ev = |note| MidiEvent::NoteOn {
            key: NoteId { channel: 0, note },
            velocity: 100,
        };
        assert!(m.event(ev(70)));
        assert!(m.set_key_map("0 x 2"));
        assert_eq!(m.sample()[1], 0.);
        assert!(!m.event(ev(70)));
        assert!(m.event(ev(69)));
        assert_eq!(m.sample(), [0., 1.]);
        assert!(!m.event(ev(70)));
        assert_eq!(m.sample(), [0., 1.]);
    }
}
