# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.338.0 — frequency-domain stereo band isolation with authored pass/reject range and latency-aligned wet mix. Stereo spectral pass/reject module with precomputed conjugate-bin weights, exact dry/wet 1024-frame latency alignment, bounded graph storage and local controls. Native DSP/service, WASM/Node, and muted authoring passed.

Integration: 496 Rust tests, 18 optional CLAP tests, 209 Node tests, 152 muted browser checks per root/Pages layout, 15 editor coverage gates, 13/13 editor semantic mutants, DSP 21,030/21,328 lines (98.60%) and 4,170/4,704 branches (88.65%), both Clippy runs, dependency audits, and exact checkpoint verification passed. Full DSP mutation gate killed all 116/116 mutants. Sample workflow release p99: 6.041–51.208µs per 128-frame block across 48/96 kHz, measured serially on Omarchy.

Next: v0.339.0 — bin-adaptive spectral gate with independently bounded threshold, gain floor, and smoothing.
