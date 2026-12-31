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
}
fn decode(bytes: &[u8]) -> Option<Message> {
    MidiRealtime::parse(bytes)
        .map(Message::Realtime)
        .or_else(|| MidiEvent::parse(bytes).map(Message::Event))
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortChoice {
    id: String,
    name: String,
}
impl PortChoice {
    pub fn title(&self) -> String {
        self.name
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect()
    }
}
/// Reconnect to the selected identity, never the same ordinal in a changed list.
/// Some backends use transient IDs, so both ID and name must still match.
fn resolve_port(
    ports: &[PortChoice],
    selected: Option<&PortChoice>,
    index: Option<usize>,
) -> Result<usize> {
    if ports.len() > 256 {
        return Err("Too many MIDI inputs (limit 256)".into());
    }
    if let Some(selected) = selected {
        let mut matches = ports.iter().enumerate().filter(|(_, p)| *p == selected);
        let chosen = matches
            .next()
            .ok_or("Selected MIDI input is unavailable; press P to select again")?
            .0;
        if matches.next().is_some() {
            return Err("Ambiguous MIDI identity; select a unique port".into());
        }
        return Ok(chosen);
    }
    match (index, ports.len()) {
        (Some(i), len) if i < len => Ok(i),
        (Some(_), _) => Err("Invalid MIDI port index".into()),
        (None, 1) => Ok(0),
        (None, 0) => Err("No MIDI inputs found".into()),
        _ => Err("Multiple MIDI inputs: press P to select a port".into()),
    }
}
pub fn next_choice(ports: &[PortChoice], previous: Option<&PortChoice>) -> Result<PortChoice> {
    if ports.is_empty() {
        return Err("No MIDI inputs found".into());
    }
    if ports.len() > 256 {
        return Err("Too many MIDI inputs (limit 256)".into());
    }
    let mut next = previous
        .and_then(|p| ports.iter().position(|v| v == p))
        .map_or(0, |i| (i + 1) % ports.len());
    // An exact duplicate identity cannot be distinguished safely.
    for _ in 0..ports.len() {
        let candidate = &ports[next];
        if ports.iter().filter(|p| *p == candidate).count() == 1 {
            return Ok(candidate.clone());
        }
        next = (next + 1) % ports.len();
    }
    Err("No uniquely identifiable MIDI input".into())
}
pub struct MidiLease {
    _connection: MidiInputConnection<()>,
    pub choice: PortChoice,
}
fn descriptors(input: &MidiInput, ports: &[midir::MidiInputPort]) -> Result<Vec<PortChoice>> {
    if ports.len() > 256 {
        return Err("Too many MIDI inputs (limit 256)".into());
    }
    Ok(ports
        .iter()
        .map(|p| PortChoice {
            id: p.id(),
            name: input
                .port_name(p)
                .unwrap_or_else(|_| "Unnamed MIDI port".into()),
        })
        .collect())
}
impl MidiLease {
    // Caller must obtain an explicit user action before enumeration or connection.
    pub fn choices() -> Result<Vec<PortChoice>> {
        let input = MidiInput::new("Signalweft MIDI")?;
        descriptors(&input, &input.ports())
    }
    pub fn list() -> Result<Vec<String>> {
        Ok(Self::choices()?.iter().map(PortChoice::title).collect())
    }
    pub fn open(selected: Option<&PortChoice>, index: Option<usize>) -> Result<(Self, MidiReader)> {
        let mut input = MidiInput::new("Signalweft MIDI")?;
        // Explicitly retain realtime clock messages; unsupported packets are ignored by decode().
        input.ignore(Ignore::Sysex | Ignore::ActiveSense);
        let ports = input.ports();
        let choices = descriptors(&input, &ports)?;
        let position = resolve_port(&choices, selected, index)?;
        let choice = choices[position].clone();
        // Check uniqueness for initial index selection as well as reconnect.
        resolve_port(&choices, Some(&choice), None)?;
        let (mut writer, reader) = queue();
        let connection = input
            .connect(
                &ports[position],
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
                choice,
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
    fn explicit_port_choice_survives_reordering_and_rejects_missing_or_reused_identity() {
        let port = |id: &str, name: &str| PortChoice {
            id: id.into(),
            name: name.into(),
        };
        let a = port("1", "Keyboard");
        let b = port("2", "Keyboard");
        let c = port("3", "Pad");
        assert_eq!(
            resolve_port(&[a.clone(), b.clone()], None, None)
                .unwrap_err()
                .to_string(),
            "Multiple MIDI inputs: press P to select a port"
        );
        assert_eq!(
            resolve_port(&[a.clone(), b.clone()], None, Some(1)).unwrap(),
            1
        );
        assert_eq!(
            resolve_port(&[b.clone(), a.clone(), c.clone()], Some(&a), None).unwrap(),
            1
        );
        assert!(resolve_port(&[b.clone(), c.clone()], Some(&a), Some(0)).is_err());
        assert!(resolve_port(&[port("1", "Different device")], Some(&a), None).is_err());
        assert!(resolve_port(&[a.clone(), a.clone()], Some(&a), None).is_err());
        assert_eq!(next_choice(&[a.clone(), b.clone()], None).unwrap(), a);
        assert_eq!(next_choice(&[a.clone(), b.clone()], Some(&a)).unwrap(), b);
        assert_eq!(next_choice(&[a.clone(), b.clone()], Some(&b)).unwrap(), a);
        assert_eq!(next_choice(std::slice::from_ref(&b), Some(&a)).unwrap(), b);
        assert!(next_choice(&[a.clone(), a.clone()], None).is_err());
        assert!(next_choice(&[], None).is_err());
        assert!(resolve_port(&[], None, None).is_err());
        assert_eq!(port("4", "Device\nName").title(), "DeviceName");
    }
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
    fn channel_modes_follow_sustain_and_leave_other_channels_sounding() {
        let mut rack = Rack::default();
        let id = rack.add(ModuleKind::PolySynth).unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        let (mut writer, mut reader) = queue();
        for packet in [
            [0x90, 69, 100],
            [0x91, 70, 100],
            [0xb0, 64, 127],
            [0xb0, 123, 0],
        ] {
            assert!(writer.push(&packet));
        }
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(2));
        assert!(!writer.push(&[0xb0, 123, 1]));
        assert!(writer.push(&[0xb0, 120, 0]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(1));
        assert!(writer.push(&[0xb1, 120, 0]));
        assert!(reader.drain(&mut plan, id));
        assert_eq!(plan.active_voices(id), Some(0));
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
