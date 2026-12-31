//! Independent deterministic maximum-size topology workload; no audio/device.
use signalweft_dsp::rack::{Cable, ModuleKind, Port, Rack};
use std::time::Instant;
fn main() {
    let mut rack = Rack::default();
    let ids: Vec<_> = (0..256)
        .map(|_| rack.add(ModuleKind::Mixer).unwrap())
        .collect();
    let mut edges = Vec::new();
    for dest in 1..ids.len() {
        for offset in 1..=dest.min(4) {
            edges.push((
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
    let mut serial = Vec::new();
    let mut batch = Vec::new();
    for _ in 0..7 {
        let mut a = rack.clone();
        let mut b = rack.clone();
        let start = Instant::now();
        for &(edge, gain) in &edges {
            a.connect(edge).unwrap();
            a.set_cable_gain(edge, gain).unwrap();
        }
        serial.push(start.elapsed().as_nanos());
        let start = Instant::now();
        b.connect_batch(&edges).unwrap();
        batch.push(start.elapsed().as_nanos());
        assert_eq!(a.order(), b.order());
        assert_eq!(
            a.cables().collect::<Vec<_>>(),
            b.cables().collect::<Vec<_>>()
        );
        assert!(
            edges
                .iter()
                .all(|(c, g)| a.cable_gain(*c) == Some(*g) && b.cable_gain(*c) == Some(*g))
        );
    }
    serial.sort_unstable();
    batch.sort_unstable();
    println!(
        "256 nodes / {} edges: sequential median {:.3} ms; atomic batch median {:.3} ms; {:.1}x faster",
        edges.len(),
        serial[3] as f64 / 1e6,
        batch[3] as f64 / 1e6,
        serial[3] as f64 / batch[3] as f64
    );
}
