//! Uninstrumented local synthetic packet parser and dense event dispatch timing.
//! No audio device, third-party recording, or musical material.
use signalweft_dsp::{
    midi::MidiEvent,
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
    smf::parse_smf,
    tuning::Tuning,
};
use std::{hint::black_box, time::Instant};
fn fixture() -> Vec<u8> {
    let mut bytes = b"MThd".to_vec();
    bytes.extend(6u32.to_be_bytes());
    bytes.extend(1u16.to_be_bytes());
    bytes.extend(16u16.to_be_bytes());
    bytes.extend(480u16.to_be_bytes());
    for t in 0..16 {
        let mut track = Vec::new();
        if t == 0 {
            track.extend([0, 0xff, 0x51, 3, 7, 0xa1, 0x20]);
        } else {
            for i in 0..255u16 {
                track.extend([1, 0xb0 | (t as u8 & 15), 7, (i & 127) as u8]);
            }
        }
        track.extend([0, 0xff, 0x2f, 0]);
        bytes.extend(b"MTrk");
        bytes.extend((track.len() as u32).to_be_bytes());
        bytes.extend(track);
    }
    bytes
}
fn percentiles(mut times: Vec<u128>) -> (u128, u128, u128, u128) {
    times.sort_unstable();
    let n = times.len();
    (
        times[n / 2 - 1],
        times[n * 95 / 100 - 1],
        times[n * 99 / 100 - 1],
        times[n - 1],
    )
}
fn main() {
    let data = fixture();
    let reference = parse_smf(&data).unwrap().timed().unwrap();
    assert_eq!(reference.packets.len(), 3825);
    println!("workload,rate,events,iterations,p50_ns,p95_ns,p99_ns,max_ns,checksum");
    let mut times = Vec::with_capacity(512);
    let mut checksum = 0u64;
    for i in 0..576 {
        let start = Instant::now();
        let actual = parse_smf(black_box(&data)).unwrap().timed().unwrap();
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(actual, reference);
        checksum = checksum.wrapping_add(actual.duration.micros().unwrap());
        if i >= 64 {
            times.push(elapsed);
        }
    }
    let (p50, p95, p99, max) = percentiles(times);
    println!("SMF parse and rational conversion,0,3825,512,{p50},{p95},{p99},{max},{checksum}");
    for rate in [48_000, 96_000] {
        for kind in [ModuleKind::MidiMono, ModuleKind::PolySynth] {
            let mut rack = Rack::default();
            let m = rack.add(kind).unwrap();
            let o = rack.add(ModuleKind::StereoOutput).unwrap();
            rack.connect(Cable {
                source: Port {
                    node: m,
                    index: if kind == ModuleKind::MidiMono { 1 } else { 0 },
                },
                destination: Port { node: o, index: 0 },
            })
            .unwrap();
            let mut base = RenderPlan::compile(&rack, rate).unwrap();
            assert!(base.set_monitor(0.1));
            assert!(base.set_midi_tuning(
                m,
                Tuning::parse_scala("Numeric fixture\n2\n700.0\n2").unwrap()
            ));
            assert!(base.set_midi_tuning_control(m, 737, 330.));
            assert!(base.set_midi_key_map(m, "0 x 1"));
            for i in 0..128u64 {
                let channel = if kind == ModuleKind::MidiMono {
                    0
                } else {
                    ((i / 8) % 16) as u8
                };
                let raw = match i % 8 {
                    0 => [0x90 | channel, 69, 100],
                    1 => [0xb0 | channel, 64, 127],
                    2 => [0xe0 | channel, 0, 64],
                    3 => [0x80 | channel, 69, 0],
                    4 => [0xb0 | channel, 64, 0],
                    5 => [0x90 | channel, 69, 100],
                    6 => [0x80 | channel, 69, 0],
                    _ => [0xb0 | channel, 120, 0],
                };
                assert!(base.schedule_midi_event(m, i, MidiEvent::parse(&raw).unwrap()));
            }
            let mut expected = [[0.; 2]; 128];
            base.clone().render_stereo(&mut expected);
            assert!(expected.iter().flatten().all(|v| v.is_finite()));
            let mut times = Vec::with_capacity(4096);
            let mut checksum = 0u64;
            for i in 0..4352 {
                let mut plan = base.clone();
                let mut output = [[0.; 2]; 128];
                let start = Instant::now();
                plan.render_stereo(black_box(&mut output));
                let elapsed = start.elapsed().as_nanos();
                assert_eq!(output, expected);
                if i >= 256 {
                    times.push(elapsed);
                }
                checksum = checksum.wrapping_add(
                    output
                        .iter()
                        .flatten()
                        .fold(0u64, |a, v| a.rotate_left(5) ^ u64::from(v.to_bits())),
                );
            }
            let (p50, p95, p99, max) = percentiles(times);
            let label = if kind == ModuleKind::MidiMono {
                "mono dense dispatch"
            } else {
                "poly dense dispatch"
            };
            println!("{label},{rate},128,4096,{p50},{p95},{p99},{max},{checksum}");
        }
    }
}
