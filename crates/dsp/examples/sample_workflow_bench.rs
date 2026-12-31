//! Offline fixed numerical source, no devices or external media.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
    sample::SampleBuffer,
};
use std::{hint::black_box, time::Instant};
fn connect(rack: &mut Rack, from: NodeId, out: u8, to: NodeId, input: u8) {
    rack.connect(Cable {
        source: Port {
            node: from,
            index: out,
        },
        destination: Port {
            node: to,
            index: input,
        },
    })
    .unwrap();
}
fn fixture() -> SampleBuffer {
    let n = 32768_u32;
    let mut b = Vec::with_capacity(44 + n as usize * 4);
    b.extend(b"RIFF");
    b.extend((36 + n * 4).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16_u32.to_le_bytes());
    b.extend(1_u16.to_le_bytes());
    b.extend(2_u16.to_le_bytes());
    b.extend(48000_u32.to_le_bytes());
    b.extend(192000_u32.to_le_bytes());
    b.extend(4_u16.to_le_bytes());
    b.extend(16_u16.to_le_bytes());
    b.extend(b"data");
    b.extend((n * 4).to_le_bytes());
    for i in 0..n {
        let x = ((i.wrapping_mul(1664525).wrapping_add(1013904223) >> 20) as i16) - 2048;
        b.extend(x.to_le_bytes());
        b.extend((-x).to_le_bytes());
    }
    SampleBuffer::from_wav(&b).unwrap()
}
fn main() {
    let b = fixture();
    println!("workload,rate,frames,logical_sample_bytes,p50_ns,p95_ns,p99_ns,max_ns,wall_ms");
    for rate in [48000, 96000] {
        for (label, kind, cubic) in [
            ("poly-linear", ModuleKind::PolySample, false),
            ("poly-cubic", ModuleKind::PolySample, true),
            ("scrub", ModuleKind::SampleScrub, true),
            ("granular", ModuleKind::SampleCloud, false),
        ] {
            let mut rack = Rack::default();
            let pulse = rack.add(ModuleKind::Pulse).unwrap();
            let sample = rack.add(kind).unwrap();
            let out = rack.add(ModuleKind::StereoOutput).unwrap();
            if kind == ModuleKind::PolySample || kind == ModuleKind::SampleScrub {
                connect(&mut rack, pulse, 0, sample, 0);
            }
            for c in 0..2 {
                connect(&mut rack, sample, c, out, c);
            }
            let mut plan = RenderPlan::compile(&rack, rate).unwrap();
            assert!(plan.set_frequency(pulse, 500.));
            match kind {
                ModuleKind::PolySample => {
                    for (p, v) in [
                        (200, 16.),
                        (202, 8.),
                        (203, -7.),
                        (581, if cubic { 1. } else { 0. }),
                        (592, 5.),
                        (593, 10.),
                        (596, 0.5),
                    ] {
                        assert!(plan.set_poly_sample_control(sample, p, v));
                    }
                }
                ModuleKind::SampleScrub => {
                    assert!(plan.set_sample_scrub_control(sample, 591, 1.));
                    assert!(plan.set_sample_scrub_control(sample, 586, 0.25));
                    assert!(plan.set_sample_scrub_control(sample, 587, 0.5));
                }
                ModuleKind::SampleCloud => {
                    for (p, v) in [
                        (597, 100.),
                        (598, 160.),
                        (599, 0.2),
                        (600, 0.1),
                        (601, -7.),
                        (603, 42.),
                    ] {
                        assert!(plan.set_sample_cloud_control(sample, p, v));
                    }
                }
                _ => unreachable!(),
            }
            assert!(plan.set_sample_buffer(sample, b.clone()));
            assert!(plan.set_monitor(0.1));
            let budget = plan.graph_budget();
            assert_eq!(budget.sample_frames, b.frames());
            let mut block = [[0.; 2]; 128];
            for _ in 0..512 {
                plan.render_stereo(&mut block);
            }
            let mut times = Vec::with_capacity(4096);
            let started = Instant::now();
            let mut peak = 0.0_f32;
            for _ in 0..4096 {
                let now = Instant::now();
                plan.render_stereo(black_box(&mut block));
                times.push(now.elapsed().as_nanos());
                peak = block.iter().flatten().fold(peak, |p, x| p.max(x.abs()));
            }
            let wall = started.elapsed().as_secs_f64() * 1000.;
            times.sort_unstable();
            assert!(peak.is_finite() && peak > 0. && peak <= 0.1);
            println!(
                "{label},{rate},128,{},{},{},{},{},{wall:.3}",
                budget.sample_frames * 8,
                times[2047],
                times[3891],
                times[4055],
                times[4095]
            );
        }
    }
}
