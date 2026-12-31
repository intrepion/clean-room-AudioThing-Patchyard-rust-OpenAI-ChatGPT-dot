//! Uninstrumented deterministic large-rack block benchmark; no devices or files.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
};
use std::{hint::black_box, time::Instant};
fn main() {
    let mut rack = Rack::default();
    let source = rack.add(ModuleKind::StereoInput).unwrap();
    let mut ids = vec![source];
    for _ in 0..254 {
        ids.push(rack.add(ModuleKind::Mixer).unwrap());
    }
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    let mut cables = Vec::new();
    for dest in 1..ids.len() {
        for offset in 1..=dest.min(4) {
            cables.push((
                Cable {
                    source: Port {
                        node: ids[dest - offset],
                        index: 0,
                    },
                    destination: Port {
                        node: ids[dest],
                        index: (offset - 1) as u8,
                    },
                },
                0.25,
            ));
        }
    }
    for index in 0..2 {
        cables.push((
            Cable {
                source: Port {
                    node: *ids.last().unwrap(),
                    index,
                },
                destination: Port { node: out, index },
            },
            1.0,
        ));
    }
    rack.connect_batch(&cables).unwrap();
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    plan.set_monitor(0.1);
    let mut buffer = [[0.0; 2]; 128];
    let mut render = |block: &mut [[f32; 2]; 128]| {
        for frame in block.iter_mut() {
            *frame = plan.sample_stereo_input(black_box([0.25, -0.125]));
        }
        black_box(block);
    };
    for _ in 0..64 {
        render(&mut buffer);
    }
    let mut durations = Vec::with_capacity(1000);
    let all = Instant::now();
    for _ in 0..1000 {
        let start = Instant::now();
        render(black_box(&mut buffer));
        durations.push(start.elapsed().as_nanos());
    }
    let elapsed = all.elapsed();
    durations.sort_unstable();
    assert!(
        buffer
            .iter()
            .flatten()
            .all(|v| v.is_finite() && v.abs() <= 0.1)
    );
    println!(
        "256 nodes / {} edges, 48 kHz, 128 frames, 1000 blocks: p50={} ns p95={} ns p99={} ns max={} ns total={:.3} ms",
        cables.len(),
        durations[499],
        durations[949],
        durations[989],
        durations[999],
        elapsed.as_secs_f64() * 1000.0
    );
}
