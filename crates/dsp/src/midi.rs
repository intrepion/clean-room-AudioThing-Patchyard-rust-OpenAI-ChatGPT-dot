//! Host-independent MIDI events. This module never opens devices or sends external messages.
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
    NoteOn { key: NoteId, velocity: u8 },
    NoteOff { key: NoteId, velocity: u8 },
}
impl MidiEvent {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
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
            _ => None,
        }
    }
    pub fn valid(self) -> bool {
        match self {
            Self::NoteOn { key, velocity } => key.valid() && (1..128).contains(&velocity),
            Self::NoteOff { key, velocity } => key.valid() && velocity < 128,
        }
    }
}
/// Last-note priority, bounded held notes on a selected channel.
#[derive(Debug, Clone)]
pub(crate) struct MidiMono {
    channel: u8,
    held: [u8; 128],
    len: usize,
    pitch: f64,
}
impl Default for MidiMono {
    fn default() -> Self {
        Self {
            channel: 0,
            held: [0; 128],
            len: 0,
            pitch: 0.0,
        }
    }
}
impl MidiMono {
    pub(crate) fn set_channel(&mut self, channel: u8) -> bool {
        if channel >= 16 {
            return false;
        }
        self.channel = channel;
        self.len = 0;
        self.pitch = 0.0;
        true
    }
    pub(crate) fn event(&mut self, event: MidiEvent) -> bool {
        if !event.valid() {
            return false;
        }
        let key = match event {
            MidiEvent::NoteOn { key, .. } | MidiEvent::NoteOff { key, .. } => key,
        };
        if key.channel != self.channel {
            return false;
        }
        if let Some(index) = self.held[..self.len].iter().position(|&v| v == key.note) {
            self.held.copy_within(index + 1..self.len, index);
            self.len -= 1;
        }
        if matches!(event, MidiEvent::NoteOn { .. }) {
            self.held[self.len] = key.note;
            self.len += 1;
        }
        if self.len > 0 {
            self.pitch = NoteId {
                channel: self.channel,
                note: self.held[self.len - 1],
            }
            .octave_cv();
        }
        true
    }
    pub(crate) fn sample(&self) -> [f64; 2] {
        [self.pitch, f64::from(self.len > 0)]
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
