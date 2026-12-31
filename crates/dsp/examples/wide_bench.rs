//! Uninstrumented release timing, mathematical stereo input only.
#[path = "support/wide.rs"]
mod wide;
use signalweft_dsp::plan::RenderPlan;
use std::{hint::black_box, time::Instant};
fn main() {
    let rack = wide::rack();
    for rate in [44100, 96000] {
        let mut plan = RenderPlan::compile(&rack, rate).unwrap();
        assert!(plan.set_monitor(0.1));
        let mut output = [[0.; 2]; 128];
        let mut timings = Vec::with_capacity(500);
        let mut render = |buffer: &mut [[f32; 2]; 128]| {
            for frame in buffer.iter_mut() {
                *frame = plan.sample_stereo_input(black_box([0.25, -0.125]));
            }
            black_box(buffer);
        };
        for _ in 0..64 {
            render(&mut output);
        }
        for _ in 0..500 {
            let start = Instant::now();
            render(black_box(&mut output));
            timings.push(start.elapsed().as_nanos());
        }
        timings.sort_unstable();
        assert!(
            output
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 0.1)
        );
        let checksum = output.iter().flatten().fold(0u64, |h, x| {
            h.wrapping_mul(1099511628211) ^ u64::from(x.to_bits())
        });
        println!(
            "{rate} Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50={} ns p95={} ns p99={} ns max={} ns deadline={:.0} ns checksum={checksum:016x}",
            timings[249],
            timings[474],
            timings[494],
            timings[499],
            128e9 / f64::from(rate)
        );
    }
}
