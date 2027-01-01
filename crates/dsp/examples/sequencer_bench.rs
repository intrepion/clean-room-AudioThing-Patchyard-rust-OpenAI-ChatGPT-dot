//! Synthetic gate and grid workload; no music, audio device, or media files.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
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
fn main() {
    for hz in [40., 2000.] {
        let mut rack = Rack::default();
        let clock = rack.add(ModuleKind::Pulse).unwrap();
        let pattern = rack.add(ModuleKind::PatternSequencer).unwrap();
        let grid = rack.add(ModuleKind::Cellular).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        connect(&mut rack, clock, 0, pattern, 0);
        connect(&mut rack, clock, 0, grid, 0);
        connect(&mut rack, pattern, 1, out, 0);
        connect(&mut rack, grid, 1, out, 1);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_frequency(clock, hz));
        assert!(plan.set_monitor(0.1));
        for (id, v) in [
            (205, 8.),
            (263, 5.),
            (264, 3.),
            (265, 2.),
            (267, 2.),
            (268, 2.),
        ] {
            assert!(plan.set_pattern_control(pattern, id, v));
        }
        for i in 0..8 {
            for (id, v) in [
                (214 + i, 1.),
                (222 + i, 0.001),
                (238 + i, 8.),
                (246 + i, 50.),
                (278 + i, 0.5),
                (286 + i, 0.002),
                (302 + i, 6.),
            ] {
                assert!(plan.set_pattern_control(pattern, id, v));
            }
        }
        for (id, v) in [(328, 8.), (329, 8.), (330, 8.), (334, 3.), (336, 1.)] {
            assert!(plan.set_cellular_control(grid, id, v));
        }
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
        times.sort_unstable();
        println!(
            "4 nodes, clock={hz} Hz, 48 kHz/128 frames: p50={} ns p95={} ns p99={} ns max={} ns wall={:.3} ms",
            times[4999],
            times[9499],
            times[9899],
            times[9999],
            start.elapsed().as_secs_f64() * 1000.
        );
        assert!(
            frames
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 0.1)
        );
    }
}
