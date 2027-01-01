//! Explicit diagnostic traversal benchmark; no audio is rendered or captured.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{hint::black_box, time::Instant};
fn connect(r: &mut Rack, from: NodeId, to: NodeId) {
    r.connect(Cable {
        source: Port {
            node: from,
            index: 0,
        },
        destination: Port { node: to, index: 0 },
    })
    .unwrap();
}
fn main() {
    for rate in [44100, 48000, 96000] {
        let mut rack = Rack::default();
        let source = rack.add(ModuleKind::Sine).unwrap();
        let mut sinks = Vec::new();
        for _ in 0..127 {
            let fx = rack.add(ModuleKind::Limiter).unwrap();
            let sink = rack.add(ModuleKind::StereoOutput).unwrap();
            connect(&mut rack, source, fx);
            connect(&mut rack, fx, sink);
            sinks.push(sink);
        }
        let sink = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, source, sink);
        sinks.push(sink);
        let p = RenderPlan::compile(&rack, rate).unwrap();
        let repeated = || {
            sinks
                .iter()
                .map(|&id| (id, p.declared_path_latency(id).unwrap()))
                .collect::<Vec<_>>()
        };
        let expected = repeated();
        let once = p.declared_latency_snapshot();
        for e in &expected {
            assert!(once.contains(e));
        }
        let mut query_times = Vec::new();
        let mut batch_times = Vec::new();
        for _ in 0..16 {
            black_box(repeated());
            black_box(p.declared_latency_snapshot());
        }
        for _ in 0..101 {
            let start = Instant::now();
            black_box(repeated());
            query_times.push(start.elapsed().as_nanos());
            let start = Instant::now();
            black_box(p.declared_latency_snapshot());
            batch_times.push(start.elapsed().as_nanos());
        }
        query_times.sort_unstable();
        batch_times.sort_unstable();
        println!(
            "rate={rate},nodes=256,monitors=128,repeated_p50_ns={},repeated_p95_ns={},repeated_p99_ns={},batch_p50_ns={},batch_p95_ns={},batch_p99_ns={}",
            query_times[50],
            query_times[95],
            query_times[99],
            batch_times[50],
            batch_times[95],
            batch_times[99]
        );
    }
}
