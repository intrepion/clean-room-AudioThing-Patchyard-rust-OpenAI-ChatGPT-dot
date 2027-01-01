//! Synthetic PCM and sample-clock gates; no user media or audio device.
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
    let n = 16384_u32;
    let mut bytes = Vec::with_capacity(44 + n as usize * 4);
    bytes.extend(b"RIFF");
    bytes.extend((36 + n * 4).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(48000_u32.to_le_bytes());
    bytes.extend(192000_u32.to_le_bytes());
    bytes.extend(4_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((n * 4).to_le_bytes());
    for i in 0..n {
        let v = (i % 127) as i16 * 200 - 12600;
        bytes.extend(v.to_le_bytes());
        bytes.extend((-v).to_le_bytes());
    }
    SampleBuffer::from_wav(&bytes).unwrap()
}
fn main() {
    let sample = fixture();
    for voices in [1., 16.] {
        let mut rack = Rack::default();
        let pulse = rack.add(ModuleKind::Pulse).unwrap();
        let sampler = rack.add(ModuleKind::PolySample).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, pulse, 0, sampler, 0);
        for c in 0..2 {
            connect(&mut rack, sampler, c, out, c);
        }
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_frequency(pulse, 500.));
        assert!(plan.set_poly_sample_control(sampler, 200, voices));
        assert!(plan.set_poly_sample_control(sampler, 202, 8.));
        assert!(plan.set_poly_sample_control(sampler, 204, 0.5));
        assert!(plan.set_sample_buffer(sampler, sample.clone()));
        assert!(plan.set_monitor(0.1));
        let mut frames = [[0.; 2]; 128];
        for _ in 0..512 {
            plan.render_stereo(&mut frames);
        }
        let mut times = Vec::with_capacity(10000);
        let start = Instant::now();
        for _ in 0..10000 {
            let now = Instant::now();
            plan.render_stereo(black_box(&mut frames));
            times.push(now.elapsed().as_nanos());
            black_box(&frames);
        }
        let elapsed = start.elapsed();
        times.sort_unstable();
        println!(
            "Poly sampler, voices={voices}, 48 kHz/128 frames: p50={} ns p95={} ns p99={} ns max={} ns wall={:.3} ms",
            times[4999],
            times[9499],
            times[9899],
            times[9999],
            elapsed.as_secs_f64() * 1000.
        );
        assert!(frames.iter().flatten().any(|x| x.abs() > 0.001));
        assert!(
            frames
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 0.1)
        );
    }
}
