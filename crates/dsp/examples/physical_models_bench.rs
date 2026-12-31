//! Deterministic numeric input workloads, with no device or musical material.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use std::{hint::black_box, time::Instant};
fn connect(r: &mut Rack, from: NodeId, out: u8, to: NodeId, input: u8) {
    r.connect(Cable {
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
    use ModuleKind::*;
    println!(
        "workload,variant,rate,block_frames,bounded_bytes,p50_ns,p95_ns,p99_ns,max_ns,wall_ms,checksum"
    );
    for rate in [48000, 96000] {
        for (label, kind) in [
            ("plucked-string", PluckedString),
            ("driven-waveguide", DrivenWaveguide),
            ("modal-percussion", ModalPercussion),
            ("coupled-strings", CoupledStrings),
        ] {
            for enhanced in [false, true] {
                let mut r = Rack::default();
                let input = r.add(StereoInput).unwrap();
                let model = r.add(kind).unwrap();
                let sink = r.add(StereoOutput).unwrap();
                connect(&mut r, input, 0, model, 0);
                connect(&mut r, input, 1, model, 1);
                if enhanced {
                    connect(&mut r, input, 1, model, 2);
                }
                if kind == ModalPercussion && enhanced {
                    connect(&mut r, input, 1, model, 3);
                }
                connect(&mut r, model, 0, sink, 0);
                connect(
                    &mut r,
                    model,
                    if kind == CoupledStrings { 1 } else { 0 },
                    sink,
                    1,
                );
                let mut p = RenderPlan::compile(&r, rate).unwrap();
                assert!(p.set_monitor(0.1));
                if enhanced {
                    match kind {
                        PluckedString => {
                            for (id, v) in [(642, 0.35), (643, 0.8), (644, 0.7)] {
                                assert!(p.set_plucked_string_control(model, id, v));
                            }
                        }
                        DrivenWaveguide => assert!(p.set_driven_waveguide_control(model, 645, 25.)),
                        CoupledStrings => {
                            for (id, v) in [(649, 0.4), (651, 1.), (652, 2.), (653, 0.3)] {
                                assert!(p.set_coupled_strings_control(model, id, v));
                            }
                        }
                        _ => {}
                    }
                }
                let bounded = p.graph_budget().bounded_state_bytes;
                let mut output = [[0.; 2]; 128];
                let input_frames: [[f32; 2]; 128] = std::array::from_fn(|i| {
                    [
                        if i == 0 { 0.125 } else { 0. },
                        if enhanced {
                            (i as f32 / 128.) * 0.8
                        } else if i < 17 {
                            0.7
                        } else {
                            0.
                        },
                    ]
                });
                for _ in 0..512 {
                    assert!(p.render_stereo_input(&input_frames, &mut output));
                }
                let mut times = Vec::with_capacity(4096);
                let mut peak = 0.0_f32;
                let started = Instant::now();
                for _ in 0..4096 {
                    let now = Instant::now();
                    assert!(
                        p.render_stereo_input(black_box(&input_frames), black_box(&mut output))
                    );
                    times.push(now.elapsed().as_nanos());
                    assert!(output.iter().flatten().all(|v| v.is_finite()));
                    peak = output.iter().flatten().fold(peak, |a, b| a.max(b.abs()));
                }
                let wall = started.elapsed().as_secs_f64() * 1000.;
                times.sort_unstable();
                assert!(peak > 0. && peak <= 0.1);
                let checksum = output
                    .iter()
                    .flatten()
                    .fold(0_u64, |h, v| h.rotate_left(5) ^ u64::from(v.to_bits()));
                println!(
                    "{label},{},{rate},128,{bounded},{},{},{},{},{wall:.3},{checksum:016x}",
                    if enhanced { "enhanced-cv" } else { "fixed" },
                    times[2047],
                    times[3891],
                    times[4055],
                    times[4095]
                );
            }
        }
    }
}
