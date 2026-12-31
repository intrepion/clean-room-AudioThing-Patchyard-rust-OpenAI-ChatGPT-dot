//! Explicit native MIDI input lease. The audio callback consumes bounded SPSC events
//! from atomics; no heap allocation, mutex, or device enumeration on that callback.
use midir::{Ignore, MidiInput, MidiInputConnection};
use signalweft_dsp::{
    midi::{MidiEvent, MidiRealtime},
    plan::RenderPlan,
    rack::NodeId,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const CAPACITY: usize = 256;
struct Queue {
    slots: [AtomicU32; CAPACITY],
    head: AtomicUsize,
    tail: AtomicUsize,
    failed: AtomicBool,
    closed: AtomicBool,
}
pub struct MidiWriter(Arc<Queue>);
pub struct MidiReader(Arc<Queue>);
enum Message {
    Event(MidiEvent),
    Realtime(MidiRealtime),
    Silence(u8),
}
fn decode(bytes: &[u8]) -> Option<Message> {
    if bytes.len() == 3
        && bytes[0] & 0xf0 == 0xb0
        && matches!(bytes[1], 120 | 123)
        && bytes[2] < 128
    {
        Some(Message::Silence(bytes[0] & 15))
    } else {
        MidiRealtime::parse(bytes)
            .map(Message::Realtime)
            .or_else(|| MidiEvent::parse(bytes).map(Message::Event))
    }
}
pub fn queue() -> (MidiWriter, MidiReader) {
    let inner = Arc::new(Queue {
        slots: std::array::from_fn(|_| AtomicU32::new(0)),
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
        failed: AtomicBool::new(false),
        closed: AtomicBool::new(false),
    });
    (MidiWriter(inner.clone()), MidiReader(inner))
}
impl MidiWriter {
    pub fn push(&mut self, bytes: &[u8]) -> bool {
        if decode(bytes).is_none() {
            return false;
        }
        let q = &self.0;
        if q.failed.load(Ordering::Acquire) {
            return false;
        }
        let head = q.head.load(Ordering::Relaxed);
        let tail = q.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= CAPACITY {
            q.failed.store(true, Ordering::Release);
            return false;
        }
        let packed = (bytes.len() as u32) << 24
            | u32::from(bytes[0])
            | u32::from(*bytes.get(1).unwrap_or(&0)) << 8
            | u32::from(*bytes.get(2).unwrap_or(&0)) << 16;
        q.slots[head % CAPACITY].store(packed, Ordering::Relaxed);
        q.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }
}
impl Drop for MidiWriter {
    fn drop(&mut self) {
        self.0.closed.store(true, Ordering::Release);
    }
}
impl MidiReader {
    pub fn drain(&mut self, plan: &mut RenderPlan, target: NodeId) -> bool {
        let q = &self.0;
        if q.failed.load(Ordering::Acquire) || q.closed.load(Ordering::Acquire) {
            plan.recover_midi_target(target);
            return false;
        }
        let mut tail = q.tail.load(Ordering::Relaxed);
        let head = q.head.load(Ordering::Acquire);
        for _ in 0..head.wrapping_sub(tail).min(CAPACITY) {
            let word = q.slots[tail % CAPACITY].load(Ordering::Relaxed);
            let bytes = word.to_le_bytes();
            match decode(&bytes[..usize::from(bytes[3])]) {
                Some(Message::Event(event)) => {
                    plan.midi_event(target, event);
                }
                Some(Message::Realtime(event)) => {
                    plan.midi_realtime_event(target, event);
                }
                Some(Message::Silence(channel)) => {
                    plan.silence_midi_channel(target, channel);
                }
                None => {}
            }
            tail = tail.wrapping_add(1);
        }
        q.tail.store(tail, Ordering::Release);
        let healthy = !q.failed.load(Ordering::Acquire) && !q.closed.load(Ordering::Acquire);
        if !healthy {
            plan.recover_midi_target(target);
        }
        healthy
    }
}
pub struct MidiLease {
    _connection: MidiInputConnection<()>,
    pub name: String,
}
impl MidiLease {
    // Caller must obtain an explicit user action before calling either host method.
    pub fn list() -> Result<Vec<String>> {
        let input = MidiInput::new("Signalweft MIDI")?;
        Ok(input
            .ports()
            .iter()
            .map(|p| {
                input
                    .port_name(p)
                    .unwrap_or_else(|_| "Unnamed MIDI port".into())
            })
            .collect())
    }
    pub fn open(index: Option<usize>) -> Result<(Self, MidiReader)> {
        let mut input = MidiInput::new("Signalweft MIDI")?;
        input.ignore(Ignore::All);
        let ports = input.ports();
        let chosen = match (index, ports.len()) {
            (Some(i), _) => ports.get(i).ok_or("Invalid MIDI port index")?,
            (None, 1) => &ports[0],
            (None, 0) => return Err("No MIDI inputs found".into()),
            (None, _) => {
                return Err(
                    "Multiple MIDI inputs: run --list-midi and select --midi-port INDEX".into(),
                );
            }
        };
        let name = input.port_name(chosen)?;
        let (mut writer, reader) = queue();
        let connection = input
            .connect(
                chosen,
                "Signalweft input",
                move |_, bytes, _| {
                    writer.push(bytes);
                },
                (),
            )
            .map_err(|e| e.to_string())?;
        Ok((
            Self {
                _connection: connection,
                name,
            },
            reader,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use signalweft_dsp::rack::{ModuleKind, Rack};
    #[test]
    fn realtime_single_bytes_survive_bounded_queue_without_device() {
        let mut rack = Rack::default();
        let id = rack.add(ModuleKind::MidiClock).unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let (mut writer, mut reader) = queue();
        for status in [0xfa, 0xf8, 0xfc, 0xfb, 0xf8] {
            assert!(writer.push(&[status]));
            assert!(reader.drain(&mut plan, id));
            plan.sample_stereo();
        }
        assert!(!writer.push(&[0xfe]));
    }
    #[test]
    fn ordered_synthetic_midi_and_overflow_fail_closed() {
        let mut rack = Rack::default();
        let id = rack.add(ModuleKind::PolySynth).unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let (mut writer, mut reader) = queue();
        assert!(writer.push(&[0xf8]));
        assert!(writer.push(&[0x90, 69, 100]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(1));
        assert!(writer.push(&[0x90, 69, 0]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(0));
        assert!(writer.push(&[0x90, 60, 60]));
        assert!(writer.push(&[0xb0, 123, 0]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(0));
        for _ in 0..CAPACITY {
            assert!(writer.push(&[0x90, 60, 60]));
        }
        assert!(!writer.push(&[0x80, 60, 0]));
        assert!(!reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(0));
        let (mut writer, mut reader) = queue();
        assert!(writer.push(&[0x90, 69, 100]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(1));
        assert!(writer.push(&[0x90, 70, 100]));
        drop(writer);
        assert!(!reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(0));
        let (mut writer, mut reader) = queue();
        assert!(writer.push(&[0x90, 71, 100]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(1));
    }
}
