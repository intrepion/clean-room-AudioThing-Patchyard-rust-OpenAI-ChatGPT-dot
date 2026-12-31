//! Synthetic impulse benchmark. Compares a straightforward independent stereo
//! direct reference with the production zero-block-latency partitioned rack.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
    sample::SampleBuffer,
};
use std::{hint::black_box, time::Instant};
fn main() {
    const LENGTH: usize = 8192;
    const BLOCK: usize = 128;
    const BLOCKS: usize = 256;
    let frames: Vec<[i16; 2]> = (0..LENGTH)
        .map(|i| {
            let t = i as f64 / LENGTH as f64;
            [
                (1500.0 * (-4.0 * t).exp() * (i as f64 * 0.31).sin()) as i16,
                (1400.0 * (-4.0 * t).exp() * (i as f64 * 0.17).cos()) as i16,
            ]
        })
        .collect();
    let bytes = (frames.len() * 4) as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(48000_u32.to_le_bytes());
    wav.extend(192000_u32.to_le_bytes());
    wav.extend(4_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    for f in &frames {
        for v in f {
            wav.extend(v.to_le_bytes());
        }
    }
    let mut taps: Vec<_> = frames
        .iter()
        .map(|f| f.map(|v| f64::from(v) / 32768.0))
        .collect();
    let norm = [0, 1].map(|c| taps.iter().map(|t| t[c].abs()).sum::<f64>().max(1.0));
    for t in &mut taps {
        for c in 0..2 {
            t[c] /= norm[c];
        }
    }
    let mut rack = Rack::default();
    let input = rack.add(ModuleKind::StereoInput).unwrap();
    let conv = rack.add(ModuleKind::Convolver).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    for index in 0..2 {
        for (a, b) in [(input, conv), (conv, out)] {
            rack.connect(Cable {
                source: Port { node: a, index },
                destination: Port { node: b, index },
            })
            .unwrap();
        }
    }
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    assert!(plan.set_sample_buffer(conv, SampleBuffer::from_wav(&wav).unwrap()));
    assert!(plan.set_monitor(0.1));
    for _ in 0..8192 {
        plan.sample_stereo_input([0.0; 2]);
    }
    let input_frames: Vec<_> = (0..BLOCK * BLOCKS)
        .map(|i| {
            [
                (i as f64 * 0.09).sin() as f32 * 0.4,
                (i as f64 * 0.13).cos() as f32 * 0.4,
            ]
        })
        .collect();
    let mut direct_outputs = Vec::with_capacity(input_frames.len());
    let mut history = vec![[0.0_f64; 2]; LENGTH];
    let mut next = 0;
    let mut direct_times = Vec::new();
    for block in input_frames.as_chunks::<BLOCK>().0 {
        let start = Instant::now();
        for &x in block {
            history[next] = x.map(f64::from);
            let mut at = next;
            let mut y = [0.0; 2];
            for tap in &taps {
                for c in 0..2 {
                    y[c] += history[at][c] * tap[c];
                }
                at = if at == 0 { LENGTH - 1 } else { at - 1 };
            }
            next = (next + 1) % LENGTH;
            direct_outputs.push(black_box(y.map(|v| (v * 0.1) as f32)));
        }
        direct_times.push(start.elapsed().as_nanos());
    }
    let mut partition_times = Vec::new();
    let mut max_error = 0.0_f32;
    for (block, expected) in input_frames
        .as_chunks::<BLOCK>()
        .0
        .iter()
        .zip(direct_outputs.as_chunks::<BLOCK>().0.iter())
    {
        let start = Instant::now();
        for (&x, &reference) in block.iter().zip(expected) {
            let y = black_box(plan.sample_stereo_input(x));
            max_error = max_error
                .max((y[0] - reference[0]).abs())
                .max((y[1] - reference[1]).abs());
        }
        partition_times.push(start.elapsed().as_nanos());
    }
    assert!(max_error < 1e-6);
    direct_times.sort_unstable();
    partition_times.sort_unstable();
    let p99 = BLOCKS * 99 / 100 - 1;
    println!(
        "{LENGTH} stereo taps, 48 kHz, {BLOCKS}×{BLOCK} frames: direct p50={} ns p99={} ns, hybrid rack p50={} ns p99={} ns; max abs sample error {max_error}",
        direct_times[BLOCKS / 2],
        direct_times[p99],
        partition_times[BLOCKS / 2],
        partition_times[p99]
    );
}
