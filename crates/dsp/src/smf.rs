//! Strict local Standard MIDI File subset: format 0/1 and PPQ only.
//! No playback, external sources, metadata text retention, or device I/O.
//! See https://midi.org/standard-midi-files for the interoperability overview.
use crate::midi::MidiEvent;
pub const MAX_SMF_BYTES: usize = 1024 * 1024;
pub const MAX_SMF_EVENTS: usize = 4096;
pub const MAX_SMF_TRACKS: u16 = 32;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfError {
    Size,
    Truncated,
    InvalidHeader,
    UnsupportedFormat,
    UnsupportedDivision,
    InvalidTrack,
    InvalidVlq,
    InvalidEvent,
    MissingEnd,
    EventLimit,
    AmbiguousTempo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    pub track: u16,
    pub tick: u64,
    pub status: u8,
    pub a: u8,
    pub b: u8,
    pub length: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tempo {
    pub tick: u64,
    pub micros_per_quarter: u32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smf {
    pub format: u16,
    pub tracks: u16,
    pub ppq: u16,
    pub packets: Vec<Packet>,
    pub tempos: Vec<Tempo>,
    pub ignored: usize,
    pub end_tick: u64,
}
fn take<'a>(src: &mut &'a [u8], n: usize) -> Result<&'a [u8], SmfError> {
    let (a, b) = src.split_at_checked(n).ok_or(SmfError::Truncated)?;
    *src = b;
    Ok(a)
}
fn byte(src: &mut &[u8]) -> Result<u8, SmfError> {
    Ok(take(src, 1)?[0])
}
fn u16be(src: &mut &[u8]) -> Result<u16, SmfError> {
    Ok(u16::from_be_bytes(take(src, 2)?.try_into().unwrap()))
}
fn u32be(src: &mut &[u8]) -> Result<u32, SmfError> {
    Ok(u32::from_be_bytes(take(src, 4)?.try_into().unwrap()))
}
fn vlq(src: &mut &[u8]) -> Result<u32, SmfError> {
    let mut value = 0;
    for _ in 0..4 {
        let b = byte(src)?;
        value = (value << 7) | u32::from(b & 127);
        if b < 128 {
            return Ok(value);
        }
    }
    Err(SmfError::InvalidVlq)
}
pub fn parse_smf(mut bytes: &[u8]) -> Result<Smf, SmfError> {
    if bytes.len() > MAX_SMF_BYTES {
        return Err(SmfError::Size);
    }
    if take(&mut bytes, 4)? != b"MThd" || u32be(&mut bytes)? != 6 {
        return Err(SmfError::InvalidHeader);
    }
    let format = u16be(&mut bytes)?;
    let tracks = u16be(&mut bytes)?;
    let ppq = u16be(&mut bytes)?;
    if format > 1 {
        return Err(SmfError::UnsupportedFormat);
    }
    if tracks == 0 || tracks > MAX_SMF_TRACKS || (format == 0 && tracks != 1) {
        return Err(SmfError::InvalidHeader);
    }
    if ppq == 0 || ppq & 0x8000 != 0 {
        return Err(SmfError::UnsupportedDivision);
    }
    let mut result = Smf {
        format,
        tracks,
        ppq,
        packets: Vec::new(),
        tempos: Vec::new(),
        ignored: 0,
        end_tick: 0,
    };
    let mut total = 0;
    for track in 0..tracks {
        if take(&mut bytes, 4)? != b"MTrk" {
            return Err(SmfError::InvalidTrack);
        }
        let length = u32be(&mut bytes)? as usize;
        let mut data = take(&mut bytes, length)?;
        let mut tick = 0_u64;
        let mut running = None;
        let mut ended = false;
        while !data.is_empty() {
            total += 1;
            if total > MAX_SMF_EVENTS {
                return Err(SmfError::EventLimit);
            }
            tick = tick
                .checked_add(u64::from(vlq(&mut data)?))
                .ok_or(SmfError::InvalidVlq)?;
            let first = byte(&mut data)?;
            let status = if first < 128 {
                running.ok_or(SmfError::InvalidEvent)?
            } else {
                first
            };
            match status {
                0x80..=0xef => {
                    running = Some(status);
                    let a = if first < 128 { first } else { byte(&mut data)? };
                    let length = if matches!(status & 0xf0, 0xc0 | 0xd0) {
                        2
                    } else {
                        3
                    };
                    let b = if length == 3 { byte(&mut data)? } else { 0 };
                    if a >= 128 || b >= 128 {
                        return Err(SmfError::InvalidEvent);
                    }
                    let raw = [status, a, b];
                    if MidiEvent::parse(&raw[..usize::from(length)]).is_some() {
                        result.packets.push(Packet {
                            track,
                            tick,
                            status,
                            a,
                            b,
                            length,
                        });
                    } else {
                        result.ignored += 1;
                    }
                }
                0xff => {
                    running = None;
                    let kind = byte(&mut data)?;
                    if kind >= 128 {
                        return Err(SmfError::InvalidEvent);
                    }
                    let length = vlq(&mut data)? as usize;
                    let value = take(&mut data, length)?;
                    match kind {
                        0x2f => {
                            if !value.is_empty() || !data.is_empty() {
                                return Err(SmfError::InvalidEvent);
                            }
                            ended = true;
                        }
                        0x51 => {
                            if value.len() != 3 {
                                return Err(SmfError::InvalidEvent);
                            }
                            let tempo = u32::from_be_bytes([0, value[0], value[1], value[2]]);
                            if tempo == 0 {
                                return Err(SmfError::InvalidEvent);
                            }
                            if format == 1 && track != 0 {
                                return Err(SmfError::AmbiguousTempo);
                            }
                            result.tempos.push(Tempo {
                                tick,
                                micros_per_quarter: tempo,
                            });
                        }
                        _ => result.ignored += 1,
                    }
                }
                0xf0 | 0xf7 => {
                    running = None;
                    let length = vlq(&mut data)? as usize;
                    take(&mut data, length)?;
                    result.ignored += 1;
                }
                _ => return Err(SmfError::InvalidEvent),
            }
        }
        if !ended {
            return Err(SmfError::MissingEnd);
        }
        result.end_tick = result.end_tick.max(tick);
    }
    if !bytes.is_empty() {
        return Err(SmfError::InvalidTrack);
    }
    if result
        .tempos
        .windows(2)
        .any(|w| w[0].tick == w[1].tick && w[0].micros_per_quarter != w[1].micros_per_quarter)
    {
        return Err(SmfError::AmbiguousTempo);
    }
    result.tempos.dedup();
    result.packets.sort_by_key(|p| (p.tick, p.track)); // stable order within track and tick
    Ok(result)
}

/// Absolute time, exact numerator in quarter-note microseconds / PPQ.
/// Use the same rational at each sample rate; never accumulate rounded deltas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfTime {
    numerator: u128,
    ppq: u16,
}
impl SmfTime {
    pub fn numerator(self) -> u128 {
        self.numerator
    }
    pub fn denominator(self) -> u16 {
        self.ppq
    }
    pub fn micros(self) -> Option<u64> {
        u64::try_from(self.numerator / u128::from(self.ppq)).ok()
    }
    pub fn frame(self, rate: u32) -> Option<u64> {
        if !(8000..=384000).contains(&rate) {
            return None;
        }
        let denominator = u128::from(self.ppq) * 1_000_000;
        let rounded = self
            .numerator
            .checked_mul(u128::from(rate))?
            .checked_add(denominator / 2)?
            / denominator;
        u64::try_from(rounded).ok()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedPacket {
    pub packet: Packet,
    pub time: SmfTime,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedSmf {
    pub packets: Vec<TimedPacket>,
    pub duration: SmfTime,
}
impl Smf {
    pub fn timed(&self) -> Option<TimedSmf> {
        if self.ppq == 0
            || self.ppq & 0x8000 != 0
            || self.packets.len() + self.tempos.len() > MAX_SMF_EVENTS
        {
            return None;
        }
        let mut tick = 0u64;
        let mut numerator = 0u128;
        let mut rate = 500_000u32;
        let mut tempo = 0usize;
        let mut advance = |target: u64| -> Option<SmfTime> {
            if target < tick {
                return None;
            }
            while let Some(change) = self.tempos.get(tempo).filter(|t| t.tick <= target) {
                if change.tick < tick
                    || change.micros_per_quarter == 0
                    || change.micros_per_quarter > 0xff_ffff
                {
                    return None;
                }
                numerator =
                    numerator.checked_add(u128::from(change.tick - tick) * u128::from(rate))?;
                tick = change.tick;
                rate = change.micros_per_quarter;
                tempo += 1;
            }
            numerator = numerator.checked_add(u128::from(target - tick) * u128::from(rate))?;
            tick = target;
            Some(SmfTime {
                numerator,
                ppq: self.ppq,
            })
        };
        let mut packets = Vec::with_capacity(self.packets.len());
        for &packet in &self.packets {
            packets.push(TimedPacket {
                packet,
                time: advance(packet.tick)?,
            });
        }
        let duration = advance(self.end_tick)?;
        if tempo != self.tempos.len() {
            return None;
        }
        Some(TimedSmf { packets, duration })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn file(format: u16, ppq: u16, tracks: &[&[u8]]) -> Vec<u8> {
        let mut b = b"MThd".to_vec();
        b.extend(6_u32.to_be_bytes());
        b.extend(format.to_be_bytes());
        b.extend((tracks.len() as u16).to_be_bytes());
        b.extend(ppq.to_be_bytes());
        for t in tracks {
            b.extend(b"MTrk");
            b.extend((t.len() as u32).to_be_bytes());
            b.extend(*t);
        }
        b
    }
    const END: [u8; 4] = [0, 0xff, 0x2f, 0];
    #[test]
    fn bounded_numeric_packets_running_status_and_type_one_order() {
        let tempo = [0, 0xff, 0x51, 3, 7, 0xa1, 0x20, 0, 0xff, 0x2f, 0];
        let a = [0, 0xb2, 7, 40, 0x81, 0, 7, 0, 0, 0xc2, 2, 0, 0xff, 0x2f, 0];
        let b = [0, 0xe1, 0, 64, 0, 0xff, 0x2f, 0];
        let bytes = file(1, 480, &[&tempo, &a, &b]);
        let f = parse_smf(&bytes).unwrap();
        assert_eq!(f.ppq, 480);
        assert_eq!(f.tracks, 3);
        assert_eq!(f.end_tick, 128);
        assert_eq!(f.ignored, 1);
        assert_eq!(
            f.tempos,
            vec![Tempo {
                tick: 0,
                micros_per_quarter: 500_000
            }]
        );
        assert_eq!(
            f.packets
                .iter()
                .map(|p| (p.track, p.tick, p.status, p.a, p.b))
                .collect::<Vec<_>>(),
            vec![
                (1, 0, 0xb2, 7, 40),
                (2, 0, 0xe1, 0, 64),
                (1, 128, 0xb2, 7, 0)
            ]
        );
        for i in 0..bytes.len() {
            assert!(parse_smf(&bytes[..i]).is_err(), "{i}");
        }
        assert!(parse_smf(&file(0, 96, &[&END])).is_ok());
    }
    #[test]
    fn malformed_smf_is_rejected_and_payloads_are_never_retained() {
        for track in [
            vec![0, 1, 2, 0, 0xff, 0x2f, 0],
            vec![0x81, 0x81, 0x81, 0x81, 0],
            vec![0, 0xb0, 1, 128],
            vec![0, 0xf1, 0],
            vec![0, 0xb0, 7, 0],
            vec![0, 0xff, 0x2f, 1, 0],
            vec![0, 0xff, 0x2f, 0, 0],
            vec![0, 0xff, 0x51, 3, 0, 0, 0],
            vec![0, 0xff, 0x51, 2, 7, 1],
            vec![0, 0xff, 0x90, 0],
            vec![0, 0xb0, 7, 1, 0, 0xff, 1, 1, 42, 0, 7, 0],
        ] {
            assert!(parse_smf(&file(0, 96, &[&track])).is_err(), "{track:?}");
        }
        assert_eq!(
            parse_smf(&file(2, 96, &[&END])),
            Err(SmfError::UnsupportedFormat)
        );
        assert_eq!(
            parse_smf(&file(0, 0x8000, &[&END])),
            Err(SmfError::UnsupportedDivision)
        );
        assert_eq!(
            parse_smf(&file(0, 96, &[&END, &END])),
            Err(SmfError::InvalidHeader)
        );
        assert_eq!(parse_smf(&vec![0; MAX_SMF_BYTES + 1]), Err(SmfError::Size));
        let mut track = [0, 0xff, 0x01, 2, 1, 2, 0, 0xf0, 2, 1, 2, 0, 0xf7, 0].to_vec();
        track.extend(END);
        let f = parse_smf(&file(0, 96, &[&track])).unwrap();
        assert_eq!(f.ignored, 3);
        assert!(f.packets.is_empty());
        let mut long = [0, 0xb0, 1, 0].repeat(MAX_SMF_EVENTS);
        long.extend(END);
        assert_eq!(parse_smf(&file(0, 96, &[&long])), Err(SmfError::EventLimit));
    }
}

#[cfg(test)]
mod timed_tests {
    use super::*;
    fn packet(tick: u64) -> Packet {
        Packet {
            track: 0,
            tick,
            status: 0xb0,
            a: 7,
            b: 0,
            length: 3,
        }
    }
    #[test]
    fn tempo_boundaries_have_exact_rational_time_and_no_accumulating_roundoff() {
        let source = Smf {
            format: 0,
            tracks: 1,
            ppq: 480,
            packets: vec![packet(0), packet(1), packet(480), packet(481), packet(960)],
            tempos: vec![Tempo {
                tick: 480,
                micros_per_quarter: 250_000,
            }],
            ignored: 0,
            end_tick: 960,
        };
        let t = source.timed().unwrap();
        assert_eq!(
            t.packets
                .iter()
                .map(|p| p.time.numerator())
                .collect::<Vec<_>>(),
            vec![0, 500_000, 240_000_000, 240_250_000, 360_000_000]
        );
        assert_eq!(t.duration.micros(), Some(750_000));
        assert_eq!(t.duration.denominator(), 480);
        for rate in [8000, 44100, 48000, 96000, 384000] {
            assert_eq!(t.duration.frame(rate), Some(u64::from(rate) * 3 / 4));
        }
        assert_eq!(t.packets[1].time.frame(48000), Some(50));
        assert_eq!(t.packets[3].time.frame(48000), Some(24025));
        assert_eq!(t.duration.frame(0), None);
        let mut dense = source.clone();
        dense.ppq = 3;
        dense.tempos.clear();
        dense.end_tick = 300;
        dense.packets = (0..=300).map(packet).collect();
        let time = dense.timed().unwrap();
        assert_eq!(time.duration.frame(44100), Some(2_205_000));
        assert_eq!(time.packets[1].time.frame(44100), Some(7350));
        dense.end_tick = 299;
        assert!(dense.timed().is_none());
        dense.end_tick = 300;
        dense.packets.swap(0, 1);
        assert!(dense.timed().is_none());
        dense.packets.clear();
        dense.tempos = vec![Tempo {
            tick: 0,
            micros_per_quarter: 0,
        }];
        assert!(dense.timed().is_none());
        dense.tempos.clear();
        dense.ppq = 0;
        assert!(dense.timed().is_none());
    }
}

#[cfg(test)]
mod absolute_rounding_tests {
    use super::*;
    #[test]
    fn a_fractional_microsecond_timestamp_rounds_once_at_requested_rate() {
        let t = SmfTime {
            numerator: 500_000,
            ppq: 96,
        };
        assert_eq!(t.frame(8000), Some(42));
        assert_eq!(t.frame(44100), Some(230));
        assert_eq!(t.micros(), Some(5208));
    }
    #[test]
    fn independently_authored_format_one_tempo_track_controls_cross_boundary() {
        // Original hand-authored protocol data, only CC1 controller values.
        // Format 1: 96 PPQ, tempo 400001 us/quarter at tick 96 on track 0.
        let raw: [u8; 61] = [
            77, 84, 104, 100, 0, 0, 0, 6, 0, 1, 0, 2, 0, 96, 77, 84, 114, 107, 0, 0, 0, 11, 96,
            255, 81, 3, 6, 26, 129, 0, 255, 47, 0, 77, 84, 114, 107, 0, 0, 0, 20, 95, 177, 1, 1, 1,
            177, 1, 2, 1, 177, 1, 3, 95, 177, 1, 4, 0, 255, 47, 0,
        ];
        let parsed = parse_smf(&raw).unwrap();
        assert_eq!((parsed.format, parsed.tracks, parsed.ppq), (1, 2, 96));
        let timed = parsed.timed().unwrap();
        let events = timed
            .packets
            .iter()
            .map(|e| {
                (
                    e.packet.track,
                    e.packet.tick,
                    e.packet.status,
                    e.packet.a,
                    e.packet.b,
                    e.time.numerator(),
                    e.time.frame(44100).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            events,
            vec![
                (1, 95, 177, 1, 1, 47_500_000, 21_820),
                (1, 96, 177, 1, 2, 48_000_000, 22_050),
                (1, 97, 177, 1, 3, 48_400_001, 22_234),
                (1, 192, 177, 1, 4, 86_400_096, 39_690)
            ]
        );
        assert_eq!(timed.duration.numerator(), 86_400_096);
        assert_eq!(timed.duration.denominator(), 96);
    }
}

pub const EXPORT_PPQ: u16 = 30_000;
pub const EXPORT_TEMPO: u32 = 500_000;
pub const MAX_EXPORT_PACKETS: usize = 128;
impl SmfTime {
    pub fn from_micros_ratio(numerator: u64, ppq: u16) -> Option<Self> {
        if ppq == 0 || ppq & 0x8000 != 0 || numerator > 600_000_000 * u64::from(ppq) {
            return None;
        }
        Some(Self {
            numerator: u128::from(numerator),
            ppq,
        })
    }
    /// Quantize once to the fixed export grid (120 BPM, 30,000 PPQ).
    pub fn export_tick(self) -> Option<u32> {
        let denominator = u128::from(self.ppq) * u128::from(EXPORT_TEMPO);
        u32::try_from(
            (self
                .numerator
                .checked_mul(u128::from(EXPORT_PPQ))?
                .checked_add(denominator / 2)?)
                / denominator,
        )
        .ok()
    }
}
fn write_vlq(out: &mut Vec<u8>, n: u32) -> Option<()> {
    if n > 0x0fff_ffff {
        return None;
    }
    let mut buf = [0u8; 4];
    let mut i = 3;
    buf[i] = (n & 127) as u8;
    let mut rest = n >> 7;
    while rest > 0 {
        i -= 1;
        buf[i] = ((rest & 127) as u8) | 128;
        rest >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
    Some(())
}
/// Export only caller-supplied, ordered channel packets; no synthetic melody or missing-event reconstruction.
pub fn export_smf_type0(events: &[TimedPacket]) -> Option<Vec<u8>> {
    if events.is_empty() || events.len() > MAX_EXPORT_PACKETS {
        return None;
    }
    let mut track = vec![0, 0xff, 0x51, 3, 7, 0xa1, 0x20];
    let mut last = 0u32;
    let mut prior = None::<SmfTime>;
    for e in events {
        if e.time.numerator > 600_000_000 * u128::from(e.time.ppq) || e.time.ppq == 0 {
            return None;
        }
        if prior.is_some_and(|p| {
            e.time.numerator * u128::from(p.ppq) < p.numerator * u128::from(e.time.ppq)
        }) {
            return None;
        }
        prior = Some(e.time);
        let tick = e.time.export_tick()?;
        let p = e.packet;
        let raw = [p.status, p.a, p.b];
        if !(2..=3).contains(&p.length)
            || p.length == 2 && p.b != 0
            || MidiEvent::parse(&raw[..usize::from(p.length)]).is_none()
        {
            return None;
        }
        write_vlq(&mut track, tick.checked_sub(last)?)?;
        track.extend_from_slice(&raw[..usize::from(p.length)]);
        last = tick;
    }
    track.extend([0, 0xff, 0x2f, 0]);
    let mut output = b"MThd".to_vec();
    output.extend(6u32.to_be_bytes());
    output.extend(0u16.to_be_bytes());
    output.extend(1u16.to_be_bytes());
    output.extend(EXPORT_PPQ.to_be_bytes());
    output.extend(b"MTrk");
    output.extend((track.len() as u32).to_be_bytes());
    output.extend(track);
    Some(output)
}
#[cfg(test)]
mod export_tests {
    use super::*;
    fn point(us: u64, status: u8, a: u8, b: u8) -> TimedPacket {
        TimedPacket {
            packet: Packet {
                track: 0,
                tick: 0,
                status,
                a,
                b,
                length: 3,
            },
            time: SmfTime::from_micros_ratio(us, 1).unwrap(),
        }
    }
    #[test]
    fn numeric_channel_packet_roundtrip_and_fixed_tempo_are_deterministic() {
        let events = [
            point(0, 0xb2, 7, 40),
            point(133333, 0xb2, 7, 0),
            point(600_000_000, 0x82, 60, 0),
        ];
        let bytes = export_smf_type0(&events).unwrap();
        assert_eq!(bytes, export_smf_type0(&events).unwrap());
        let parsed = parse_smf(&bytes).unwrap();
        assert_eq!(parsed.ppq, EXPORT_PPQ);
        assert_eq!(parsed.tempos[0].micros_per_quarter, EXPORT_TEMPO);
        assert_eq!(parsed.packets[2].status, 0x82);
        assert_eq!(parsed.packets[1].tick, 8000);
        assert_eq!(parsed.timed().unwrap().duration.micros(), Some(600_000_000));
        assert!(export_smf_type0(&[]).is_none());
        assert!(export_smf_type0(&[events[1], events[0]]).is_none());
        assert!(export_smf_type0(&[point(0, 0xb2, 7, 128)]).is_none());
        assert!(export_smf_type0(&[events[0]; 129]).is_none());
        assert!(SmfTime::from_micros_ratio(600_000_001, 1).is_none());
        assert!(SmfTime::from_micros_ratio(1, 0).is_none());
        assert!(SmfTime::from_micros_ratio(1, 32768).is_none());
    }
}
#[cfg(test)]
mod export_rounding_tests {
    use super::*;
    #[test]
    fn nearest_export_tick_is_checked_on_both_sides_of_half_tick() {
        assert_eq!(
            SmfTime::from_micros_ratio(8, 1).unwrap().export_tick(),
            Some(0)
        );
        assert_eq!(
            SmfTime::from_micros_ratio(9, 1).unwrap().export_tick(),
            Some(1)
        );
    }
}

#[cfg(test)]
mod interop_tests {
    use super::*;
    #[test]
    fn independent_standard_bytes_and_vlq_boundaries_are_exact() {
        let time = |n| SmfTime::from_micros_ratio(n, 30000).unwrap();
        let packet = |t, b| TimedPacket {
            packet: Packet {
                track: 0,
                tick: 0,
                status: 0xb2,
                a: 7,
                b,
                length: 3,
            },
            time: t,
        };
        let events = [packet(time(0), 40), packet(time(64_000_000), 0)];
        let expected = [
            77, 84, 104, 100, 0, 0, 0, 6, 0, 0, 0, 1, 117, 48, 77, 84, 114, 107, 0, 0, 0, 20, 0,
            255, 81, 3, 7, 161, 32, 0, 178, 7, 40, 129, 0, 178, 7, 0, 0, 255, 47, 0,
        ];
        assert_eq!(export_smf_type0(&events).unwrap(), expected);
        let m = parse_smf(&expected).unwrap();
        assert_eq!(m.ppq, 30000);
        assert_eq!(m.packets[1].tick, 128);
        assert_eq!(m.timed().unwrap().packets[1].time.numerator(), 64_000_000);
        for (n, expected) in [
            (0, vec![0]),
            (127, vec![127]),
            (128, vec![129, 0]),
            (16383, vec![255, 127]),
            (16384, vec![129, 128, 0]),
            (0x0fff_ffff, vec![255, 255, 255, 127]),
        ] {
            let mut b = Vec::new();
            assert!(write_vlq(&mut b, n).is_some());
            assert_eq!(b, expected);
            let mut part = b.as_slice();
            assert_eq!(vlq(&mut part), Ok(n));
            assert!(part.is_empty());
        }
        let mut b = Vec::new();
        assert!(write_vlq(&mut b, 0x1000_0000).is_none());
        assert!(b.is_empty());
    }
    #[test]
    fn two_byte_channel_pressure_and_velocity_zero_note_release_are_retained() {
        let time = SmfTime::from_micros_ratio(0, 1).unwrap();
        let events = [
            TimedPacket {
                packet: Packet {
                    track: 0,
                    tick: 0,
                    status: 0xd5,
                    a: 42,
                    b: 0,
                    length: 2,
                },
                time,
            },
            TimedPacket {
                packet: Packet {
                    track: 0,
                    tick: 0,
                    status: 0x95,
                    a: 60,
                    b: 0,
                    length: 3,
                },
                time,
            },
        ];
        let decoded = parse_smf(&export_smf_type0(&events).unwrap()).unwrap();
        assert_eq!(decoded.packets, events.map(|e| e.packet));
        let mut invalid = events;
        invalid[0].packet.b = 1;
        assert!(export_smf_type0(&invalid).is_none());
    }
}
