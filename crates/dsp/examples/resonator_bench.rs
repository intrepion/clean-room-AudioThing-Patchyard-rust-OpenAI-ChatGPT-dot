//! Uninstrumented numeric input workload; no sound device, recording, or music.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{hint::black_box, time::Instant};

fn connect(rack: &mut Rack, from: NodeId, src: u8, to: NodeId, dst: u8) {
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
    for rate in [48_000, 96_000] {
        let mut rack = Rack::default();
        let input = rack.add(ModuleKind::StereoInput).unwrap();
        let string = rack.add(ModuleKind::PluckedString).unwrap();
        let driven = rack.add(ModuleKind::DrivenWaveguide).unwrap();
        let modal = rack.add(ModuleKind::ModalPercussion).unwrap();
        let expander = rack.add(ModuleKind::StereoExpander).unwrap();
        let deesser = rack.add(ModuleKind::StereoDeEsser).unwrap();
        let eq = rack.add(ModuleKind::DynamicEq).unwrap();
        let diffuse = rack.add(ModuleKind::StereoDiffusion).unwrap();
        let exciter = rack.add(ModuleKind::StereoExciter).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        for kind in [string, driven, modal] {
            connect(&mut rack, input, 0, kind, 0);
            connect(&mut rack, input, 1, kind, 1);
        }
        connect(&mut rack, string, 0, expander, 0);
        connect(&mut rack, driven, 0, expander, 1);
        connect(&mut rack, modal, 0, expander, 0);
        for channel in 0..2 {
            for (from, to) in [
                (expander, deesser),
                (deesser, eq),
                (eq, diffuse),
                (diffuse, exciter),
                (exciter, out),
            ] {
                connect(&mut rack, from, channel, to, channel);
            }
        }
        let mut plan = RenderPlan::compile(&rack, rate).unwrap();
        assert!(plan.set_monitor(0.1));
        let input_frames: [[f32; 2]; 128] = std::array::from_fn(|i| {
            [
                if i == 0 { 0.125 } else { 0. },
                if i < 17 { 0.7 } else { 0. },
            ]
        });
        let mut frames = [[0.; 2]; 128];
        for _ in 0..512 {
            assert!(plan.render_stereo_input(&input_frames, &mut frames));
        }
        let mut times = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let now = Instant::now();
            assert!(plan.render_stereo_input(black_box(&input_frames), black_box(&mut frames)));
            times.push(now.elapsed().as_nanos());
            black_box(&frames);
        }
        times.sort_unstable();
        assert!(
            frames
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 0.1)
        );
        let checksum = frames
            .iter()
            .flatten()
            .fold(0_u64, |h, v| h.rotate_left(5) ^ u64::from(v.to_bits()));
        println!(
            "{} Hz, 10 nodes, 128-frame blocks: p50={} ns p95={} ns p99={} ns max={} ns checksum={checksum:016x}, bounded buffers={} bytes",
            rate,
            times[499],
            times[949],
            times[989],
            times[999],
            plan.graph_budget().bounded_state_bytes
        );
    }
}
