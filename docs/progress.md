# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.317.0 — bounded sample-rate conversion with a documented deterministic interpolation policy. Bounded 8–192 kHz offline rate conversion with integer coordinates, linear upsampling and exact area-weighted reduction, output-rate frame count/fades; native DSP/service, WASM/Node, and muted browser copy passed. Integrated verification: 471 Rust workspace tests, 18 optional CLAP tests, 189 Node tests, 134/134 muted browser checks at both URL layouts, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 98.62% line and 88.66% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 100/100 semantic mutants killed.

Next: v0.318.0 — optional higher-quality sample playback interpolation, including polyphonic sampler and loop boundaries.
