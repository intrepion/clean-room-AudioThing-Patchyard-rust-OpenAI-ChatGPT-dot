//! Release benchmark for preallocated spectral/control paths, using deterministic
//! synthetic numeric samples and no host audio device.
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
    println!("workload,rate,block_frames,bounded_bytes,p50_ns,p95_ns,p99_ns,max_ns,wall_ms");
    for rate in [48000, 96000] {
        for (label, kind) in [
            ("band", StereoSpectralBand),
            ("gate", StereoSpectralGate),
            ("morph", StereoSpectralMorph),
            ("hold", StereoSpectralHold),
            ("shift", StereoSpectralShift),
            ("delay", StereoSpectralDelay),
            ("vocoder", StereoVocoder),
            ("flux", SpectralFlux),
            ("alignment", StereoLatencyAlign),
        ] {
            let mut r = Rack::default();
            let input = r.add(StereoInput).unwrap();
            let effect = r.add(kind).unwrap();
            let sink = r.add(StereoOutput).unwrap();
            connect(&mut r, input, 0, effect, 0);
            if kind != SpectralFlux {
                connect(&mut r, input, 1, effect, 1);
            }
            match kind {
                StereoSpectralMorph => {
                    connect(&mut r, input, 1, effect, 2);
                    connect(&mut r, input, 0, effect, 3);
                }
                StereoSpectralHold | StereoVocoder => {
                    connect(&mut r, input, 0, effect, 2);
                }
                _ => {}
            }
            for channel in 0..2 {
                connect(&mut r, effect, channel, sink, channel);
            }
            let mut p = RenderPlan::compile(&r, rate).unwrap();
            assert!(p.set_monitor(0.1));
            match kind {
                StereoSpectralBand => {
                    assert!(p.set_spectral_band_control(effect, 604, 200.));
                    assert!(p.set_spectral_band_control(effect, 605, 4000.));
                }
                StereoSpectralGate => {
                    assert!(p.set_spectral_gate_control(effect, 609, -30.));
                }
                StereoSpectralMorph => {
                    assert!(p.set_spectral_morph_control(effect, 614, 0.5));
                }
                StereoSpectralShift => {
                    assert!(p.set_spectral_shift_control(effect, 628, 5.));
                }
                StereoSpectralDelay => {
                    for (id, v) in [
                        (632, 2.),
                        (633, 4.),
                        (634, 8.),
                        (635, 0.4),
                        (636, -0.3),
                        (637, 0.2),
                    ] {
                        assert!(p.set_spectral_delay_control(effect, id, v));
                    }
                }
                StereoVocoder => {
                    assert!(p.set_vocoder_control(effect, 617, 1.));
                }
                _ => {}
            }
            let bounded = p.graph_budget().bounded_state_bytes;
            let mut input = [[0.; 2]; 128];
            let mut output = [[0.; 2]; 128];
            let mut seed = 1_u32;
            let mut fill = |buf: &mut [[f32; 2]]| {
                for x in buf {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let v = (seed >> 16) as f32 / 65536. - 0.5;
                    *x = [
                        if kind == StereoSpectralHold {
                            v + 0.25
                        } else {
                            v
                        },
                        -v * 0.75,
                    ];
                }
            };
            // Hold gate is driven by a bounded numeric edge pattern; no microphone.
            for _ in 0..512 {
                fill(&mut input);
                assert!(p.render_stereo_input(&input, &mut output));
            }
            let mut times = Vec::with_capacity(4096);
            let mut peak = 0.0_f32;
            let started = Instant::now();
            for _ in 0..4096 {
                fill(&mut input);
                let now = Instant::now();
                assert!(p.render_stereo_input(black_box(&input), black_box(&mut output)));
                times.push(now.elapsed().as_nanos());
                peak = output.iter().flatten().fold(peak, |a, b| a.max(b.abs()));
            }
            let wall = started.elapsed().as_secs_f64() * 1000.;
            times.sort_unstable();
            assert!(peak.is_finite() && peak <= 0.1);
            if kind != SpectralFlux {
                assert!(peak > 0.);
            }
            println!(
                "{label},{rate},128,{bounded},{},{},{},{},{wall:.3}",
                times[2047], times[3891], times[4055], times[4095]
            );
        }
    }
}
