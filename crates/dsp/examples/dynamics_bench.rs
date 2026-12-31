//! Uninstrumented deterministic graph render; no file or device input.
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
    for estimated in [false, true] {
        let mut rack = Rack::default();
        let noise = rack.add(ModuleKind::Noise).unwrap();
        let limiter = rack.add(ModuleKind::MultibandLimiter).unwrap();
        let gate = rack.add(ModuleKind::NoiseGate).unwrap();
        let balance = rack.add(ModuleKind::StereoBalance).unwrap();
        let out = rack.add(ModuleKind::StereoOutput).unwrap();
        edge(&mut rack, noise, 0, limiter, 0);
        edge(&mut rack, limiter, 0, gate, 0);
        for c in 0..2 {
            edge(&mut rack, gate, 0, balance, c);
            edge(&mut rack, balance, c, out, c);
        }
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_noise_seed(noise, 12345));
        assert!(plan.set_monitor(0.1));
        for (p, v) in [
            (179, 0.2),
            (180, 0.3),
            (181, 0.4),
            (182, 0.6),
            (184, f64::from(u8::from(estimated))),
        ] {
            assert!(plan.set_multiband_limiter_control(limiter, p, v));
        }
        assert!(plan.set_noise_gate_control(gate, 185, 0.08));
        assert!(plan.set_stereo_balance_control(balance, 193, 1.));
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
            "5-node dynamics chain, estimate={estimated}, 48 kHz/128 frames: p50={} ns p95={} ns p99={} ns max={} ns wall={:.3} ms",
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
