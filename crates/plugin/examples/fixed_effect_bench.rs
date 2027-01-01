//! Uninstrumented fixed-effect benchmark with independent numerical buffers.
//! No CLAP host application, audio device, MIDI device, or media is involved.
use signalweft_plugin::PluginCore;
use std::{hint::black_box, time::Instant};
fn main() {
    for rate in [44_100., 48_000., 96_000.] {
        for frames in [64usize, 128, 512, 1024] {
            let mut core = PluginCore::default();
            assert!(
                core.init()
                    && core.activate(rate, 1, frames as u32)
                    && core.set_gain(0.13)
                    && core.start()
            );
            let input = vec![[0.35, -0.2]; frames];
            let mut output = vec![[0.; 2]; frames];
            for _ in 0..64 {
                assert!(core.process(&input, &mut output));
            }
            let mut samples = [0.; 512];
            let mut digest = 0.0;
            for sample in &mut samples {
                let start = Instant::now();
                assert!(core.process(black_box(&input), black_box(&mut output)));
                *sample = start.elapsed().as_secs_f64() * 1_000_000.;
                digest += f64::from(output[frames - 1][0]) + f64::from(output[frames - 1][1]);
            }
            samples.sort_by(f64::total_cmp);
            assert!(digest.is_finite() && digest > 0.);
            let budget = frames as f64 / rate * 1_000_000.;
            println!(
                "fixed effect rate={rate:.0} block={frames} p50_us={:.3} p95_us={:.3} p99_us={:.3} max_us={:.3} deadline_us={budget:.3} digest={digest:.8}",
                samples[255], samples[486], samples[506], samples[511]
            );
            assert!(core.stop() && core.deactivate());
        }
    }
}
