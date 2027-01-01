//! Fixed synthetic workload; no audio devices or files are used.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{hint::black_box, time::Instant};
fn edge(rack: &mut Rack, from: NodeId, src: u8, to: NodeId, dst: u8) {
    rack.connect(Cable {
        source: Port {
            node: from,
            index: src,
        },
        destination: Port {
            node: to,
            index: dst,
        },
    })
    .unwrap();
}
fn main() {
    let mut rack = Rack::default();
    let mixer = rack.add(ModuleKind::Mixer).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    for port in 0..2 {
        edge(&mut rack, mixer, port, out, port);
    }
    let mut controls = Vec::new();
    for (channel, kind) in [
        ModuleKind::Sine,
        ModuleKind::Saw,
        ModuleKind::Triangle,
        ModuleKind::Pulse,
    ]
    .into_iter()
    .enumerate()
    {
        let source = rack.add(kind).unwrap();
        let cv = rack.add(ModuleKind::Lfo).unwrap();
        let filter = rack.add(ModuleKind::LowPass).unwrap();
        edge(&mut rack, source, 0, filter, 0);
        edge(&mut rack, cv, 0, filter, 1);
        edge(&mut rack, filter, 0, mixer, channel as u8);
        controls.push((source, cv, filter));
    }
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    for (channel, (source, cv, filter)) in controls.into_iter().enumerate() {
        plan.set_frequency(source, 440.0);
        plan.set_lfo(cv, 2.0, 0.5);
        plan.set_filter_cutoff(filter, 1500.0);
        plan.set_mixer_channel(
            mixer,
            channel,
            0.15,
            if channel % 2 == 0 { -0.5 } else { 0.5 },
        );
    }
    plan.set_monitor(0.1);
    let mut frames = [[0.0; 2]; 128];
    for _ in 0..256 {
        plan.render_stereo(&mut frames);
    }
    let mut timings = Vec::with_capacity(10000);
    let all = Instant::now();
    for _ in 0..10000 {
        let start = Instant::now();
        plan.render_stereo(black_box(&mut frames));
        let ns = start.elapsed().as_nanos();
        black_box(&frames);
        timings.push(ns);
    }
    let elapsed = all.elapsed();
    timings.sort_unstable();
    println!(
        "14 nodes, 48 kHz, 128 frames, 10000 blocks: p50={} ns p95={} ns p99={} ns max={} ns total={:.3} ms",
        timings[4999],
        timings[9499],
        timings[9899],
        timings[9999],
        elapsed.as_secs_f64() * 1000.0
    );
}
