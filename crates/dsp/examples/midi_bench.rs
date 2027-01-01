//! Repeated synthetic note-edge packets, without musical content or device access.
use signalweft_dsp::{
    midi::MidiEvent,
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
};
use std::{hint::black_box, time::Instant};
fn main() {
    for layers in [1, 16] {
        let mut rack = Rack::default();
        let mut outputs = Vec::new();
        for _ in 0..layers {
            let source = rack.add(ModuleKind::MidiMono).unwrap();
            let dest = rack.add(ModuleKind::MidiOutput).unwrap();
            for index in 0..2 {
                rack.connect(Cable {
                    source: Port {
                        node: source,
                        index,
                    },
                    destination: Port { node: dest, index },
                })
                .unwrap();
            }
            outputs.push(dest);
        }
        let mut p = RenderPlan::compile(&rack, 48000).unwrap();
        let on = MidiEvent::parse(&[0x90, 69, 100]).unwrap();
        let off = MidiEvent::parse(&[0x80, 69, 0]).unwrap();
        let mut times = Vec::with_capacity(10000);
        let mut frames = [[0.; 2]; 128];
        let start = Instant::now();
        for block in 0..10512 {
            let now = Instant::now();
            let event = if block % 2 == 0 { on } else { off };
            assert_eq!(p.broadcast_midi_event(event), layers);
            p.render_stereo(black_box(&mut frames));
            for &dest in &outputs {
                let packet = p.pop_midi_output(dest).unwrap();
                assert_eq!(packet.frame, block * 128);
                assert_eq!(
                    packet.bytes,
                    if block % 2 == 0 {
                        [0x90, 69, 100]
                    } else {
                        [0x80, 69, 0]
                    }
                );
                assert!(p.pop_midi_output(dest).is_none());
            }
            if block >= 512 {
                times.push(now.elapsed().as_nanos());
            }
        }
        let total = start.elapsed().as_secs_f64();
        times.sort_unstable();
        println!(
            "layers={layers} p50={} ns p95={} ns p99={} ns max={} ns total={total:.3} s",
            times[4999], times[9499], times[9899], times[9999]
        );
    }
}
