//! Fixed mathematical noise workload for the granular-to-stereo effects chain.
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
    for dense in [false, true] {
        let mut rack = Rack::default();
        let noise = rack.add(ModuleKind::Noise).unwrap();
        let granular = rack.add(ModuleKind::Granular).unwrap();
        let room = rack.add(ModuleKind::Reverb).unwrap();
        let spring = rack.add(ModuleKind::Spring).unwrap();
        let compressor = rack.add(ModuleKind::StereoCompressor).unwrap();
        let output = rack.add(ModuleKind::StereoOutput).unwrap();
        edge(&mut rack, noise, 0, granular, 0);
        for c in 0..2 {
            edge(&mut rack, granular, 0, room, c);
            edge(&mut rack, room, c, spring, c);
            edge(&mut rack, spring, c, compressor, c);
            edge(&mut rack, compressor, c, output, c);
        }
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_monitor(0.1));
        if dense {
            for (p, v) in [(152, 60.), (153, 7.), (155, 2.)] {
                assert!(plan.set_granular_control(granular, p, v));
            }
            for (p, v) in [
                (158, 0.7),
                (159, 0.4),
                (160, 20.),
                (163, 0.8),
                (164, 4.),
                (165, 0.3),
            ] {
                assert!(plan.set_reverb_control(room, p, v));
            }
        }
        let mut frames = [[0.; 2]; 128];
        for _ in 0..512 {
            plan.render_stereo(&mut frames);
        }
        let mut times = Vec::with_capacity(10000);
        let start = Instant::now();
        for _ in 0..10000 {
            let begin = Instant::now();
            plan.render_stereo(black_box(&mut frames));
            times.push(begin.elapsed().as_nanos());
            black_box(&frames);
        }
        let elapsed = start.elapsed();
        times.sort_unstable();
        println!(
            "6-node room chain, dense={dense}, 48 kHz/128 frames: p50={} ns p95={} ns p99={} ns max={} ns wall={:.3} ms",
            times[4999],
            times[9499],
            times[9899],
            times[9999],
            elapsed.as_secs_f64() * 1000.
        );
        assert!(
            frames
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 0.1)
        );
    }
}
