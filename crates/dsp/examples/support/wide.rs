use signalweft_dsp::rack::{Cable, ModuleKind, NodeId, Port, Rack};
pub fn rack() -> Rack {
    let mut rack = Rack::default();
    let source = rack.add(ModuleKind::StereoInput).unwrap();
    let a: Vec<_> = (0..127)
        .map(|_| rack.add(ModuleKind::Through).unwrap())
        .collect();
    let b: Vec<_> = (0..127)
        .map(|_| rack.add(ModuleKind::Through).unwrap())
        .collect();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    let edge = |from: NodeId, output: u8, to: NodeId, input: u8, gain: f64| {
        (
            Cable {
                source: Port {
                    node: from,
                    index: output,
                },
                destination: Port {
                    node: to,
                    index: input,
                },
            },
            gain,
        )
    };
    let mut edges = Vec::with_capacity(1024);
    for (i, &id) in a.iter().enumerate() {
        edges.push(edge(source, (i % 2) as u8, id, 0, 1.));
    }
    for (i, &id) in b.iter().enumerate() {
        for j in 0..(6 + usize::from(i < 8)) {
            edges.push(edge(a[(i + j) % 127], 0, id, 0, 0.125));
        }
        edges.push(edge(id, 0, out, (i % 2) as u8, 1. / 64.));
    }
    assert_eq!(edges.len(), 1024);
    rack.connect_batch(&edges).unwrap();
    assert_eq!(rack.nodes().count(), 256);
    rack
}
