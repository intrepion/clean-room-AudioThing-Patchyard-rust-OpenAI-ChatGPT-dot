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
