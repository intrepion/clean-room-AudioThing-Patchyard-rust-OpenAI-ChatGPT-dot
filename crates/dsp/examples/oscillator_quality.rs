//! Uninstrumented mixed oscillator/nonlinear quality benchmark; synthetic only.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{hint::black_box, time::Instant};

fn edge(from: NodeId, out: u8, to: NodeId, input: u8) -> Cable {
    Cable {
        source: Port {
            node: from,
            index: out,
        },
        destination: Port {
            node: to,
            index: input,
        },
    }
}
fn main() {
    let mut rack = Rack::default();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    let mut modules = Vec::new();
    let mut cables = Vec::new();
    for i in 0..16 {
        let source = rack
            .add(if i % 2 == 0 {
                ModuleKind::Unison
            } else {
                ModuleKind::Additive
            })
            .unwrap();
        let shape = rack
            .add(if i % 2 == 0 {
                ModuleKind::Waveshape
            } else {
                ModuleKind::Wavefold
            })
            .unwrap();
        modules.push((source, shape));
        cables.push((edge(source, 0, shape, 0), 1.0));
        cables.push((edge(shape, 0, out, 0), 1.0 / 16.0));
        cables.push((edge(shape, 0, out, 1), 1.0 / 16.0));
    }
    rack.connect_batch(&cables).unwrap();
    for rate in [48000, 96000] {
        for quality in [0.0, 1.0] {
            let mut plan = RenderPlan::compile(&rack, rate).unwrap();
            assert!(plan.set_monitor(0.1));
            for (i, &(source, shape)) in modules.iter().enumerate() {
                assert!(plan.set_frequency(source, 220.0 + i as f64 * 17.0));
                if i % 2 == 0 {
                    assert!(plan.set_unison_control(source, 22, 7.0));
                    assert!(plan.set_unison_control(source, 23, 60.0));
                } else {
                    assert!(plan.set_partials(source, 16.0));
                }
                assert!(plan.set_shaper_control(shape, 17, quality));
                assert!(plan.set_shaper_control(shape, 18, 4.0));
            }
            let mut frames = [[0.0; 2]; 128];
            for _ in 0..64 {
                plan.render_stereo(&mut frames);
            }
            let mut times = Vec::with_capacity(1000);
            for _ in 0..1000 {
                let start = Instant::now();
                plan.render_stereo(black_box(&mut frames));
                black_box(&frames);
                times.push(start.elapsed().as_nanos());
            }
            times.sort_unstable();
            assert!(
                frames
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 0.1)
            );
            println!(
                "33 nodes/48 edges, {rate} Hz, quality {quality}, 128 frames/1000 blocks: p50={} ns p95={} ns p99={} ns max={} ns",
                times[499], times[949], times[989], times[999]
            );
        }
    }
}
