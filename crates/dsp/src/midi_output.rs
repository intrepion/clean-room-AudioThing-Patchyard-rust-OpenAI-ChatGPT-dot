//! Software-only MIDI packet capture. No device selection, transmission, or I/O.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiOutputPacket {
    pub frame: u64,
    pub bytes: [u8; 3],
}
const CAPACITY: usize = 128;
#[derive(Debug, Clone)]
pub(crate) struct MidiOutput {
    packets: [Option<MidiOutputPacket>; CAPACITY],
    head: usize,
    len: usize,
    channel: u8,
    velocity: u8,
    held: Option<u8>,
    panic: Option<MidiOutputPacket>,
    blocked: bool,
}
impl Default for MidiOutput {
    fn default() -> Self {
        Self {
            packets: [None; CAPACITY],
            head: 0,
            len: 0,
            channel: 0,
            velocity: 100,
            held: None,
            panic: None,
            blocked: false,
        }
    }
}
impl MidiOutput {
    pub(crate) fn control(&mut self, parameter: u32, value: f64) -> bool {
        if self.held.is_some() || self.len != 0 || self.blocked || value.fract() != 0. {
            return false;
        }
        match parameter {
            348 if (0.0..=15.0).contains(&value) => self.channel = value as u8,
            349 if (1.0..=127.0).contains(&value) => self.velocity = value as u8,
            _ => return false,
        }
        true
    }
    pub(crate) fn peek(&self) -> Option<MidiOutputPacket> {
        self.panic
            .or_else(|| (self.len > 0).then(|| self.packets[self.head]).flatten())
    }
    pub(crate) fn pop(&mut self) -> Option<MidiOutputPacket> {
        if let Some(panic) = self.panic.take() {
            return Some(panic);
        }
        if self.len == 0 {
            return None;
        }
        let packet = self.packets[self.head].take();
        self.head = (self.head + 1) % CAPACITY;
        self.len -= 1;
        packet
    }
    pub(crate) fn fail_closed(&mut self, frame: u64) {
        self.head = 0;
        self.len = 0;
        self.held = None;
        self.blocked = true;
        self.panic = Some(MidiOutputPacket {
            frame,
            bytes: [0xb0 | self.channel, 123, 0],
        });
    }
    fn push(&mut self, frame: u64, bytes: [u8; 3]) {
        self.packets[(self.head + self.len) % CAPACITY] = Some(MidiOutputPacket { frame, bytes });
        self.len += 1;
    }
    pub(crate) fn sample(&mut self, frame: u64, pitch: f64, gate: f64) {
        let high = gate.is_finite() && gate >= 0.5 && pitch.is_finite();
        if self.blocked {
            if !high && self.panic.is_none() {
                self.blocked = false;
            }
            return;
        }
        let note = high.then(|| (69. + pitch * 12.).round().clamp(0., 127.) as u8);
        if note == self.held {
            return;
        }
        let needed = usize::from(self.held.is_some()) + usize::from(note.is_some());
        if self.len + needed > CAPACITY {
            self.fail_closed(frame);
            return;
        }
        if let Some(old) = self.held {
            self.push(frame, [0x80 | self.channel, old, 0]);
        }
        if let Some(new) = note {
            self.push(frame, [0x90 | self.channel, new, self.velocity]);
        }
        self.held = note;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_edges_and_retune_order_and_ring_wrap() {
        let mut q = MidiOutput::default();
        assert!(q.control(348, 2.));
        assert!(q.control(349, 80.));
        assert!(!q.control(349, 0.));
        assert!(!q.control(348, 16.));
        q.sample(0, 0., 0.);
        assert_eq!(q.pop(), None);
        q.sample(1, 0., 1.);
        assert_eq!(
            q.peek(),
            Some(MidiOutputPacket {
                frame: 1,
                bytes: [0x92, 69, 80]
            })
        );
        assert_eq!(
            q.pop(),
            Some(MidiOutputPacket {
                frame: 1,
                bytes: [0x92, 69, 80]
            })
        );
        q.sample(2, 0., 1.);
        assert_eq!(q.pop(), None);
        assert!(!q.control(348, 3.));
        for i in 0..200 {
            let frame = 3 + i;
            let note = 70 - (i % 2) as u8;
            q.sample(frame, (f64::from(note) - 69.) / 12., 1.);
            assert_eq!(
                q.pop().unwrap(),
                MidiOutputPacket {
                    frame,
                    bytes: [0x82, 139 - note, 0]
                }
            );
            assert_eq!(
                q.pop().unwrap(),
                MidiOutputPacket {
                    frame,
                    bytes: [0x92, note, 80]
                }
            );
        }
        q.sample(203, 0., 0.);
        assert_eq!(q.pop().unwrap().bytes, [0x82, 69, 0]);
        assert_eq!(q.pop(), None);
    }
    #[test]
    fn overflow_is_atomic_and_requires_low_gate_after_panic_consumption() {
        let mut q = MidiOutput::default();
        for i in 0..128 {
            q.sample(i, 0., f64::from(i % 2 == 0));
        }
        q.sample(128, 0., 1.);
        assert_eq!(
            q.peek(),
            Some(MidiOutputPacket {
                frame: 128,
                bytes: [0xb0, 123, 0]
            })
        );
        q.sample(129, 0., 0.);
        assert_eq!(q.pop().unwrap().bytes, [0xb0, 123, 0]);
        q.sample(130, 0., 1.);
        assert_eq!(q.pop(), None);
        q.sample(131, 0., 0.);
        q.sample(132, 0., 1.);
        assert_eq!(q.pop().unwrap().bytes, [0x90, 69, 100]);
    }
}
