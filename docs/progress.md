# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.314.0 — channel operation preview/export for swap, left/right extraction, and mono mix. Shared stereo channel transformations, swap, left/right duplication, and average-to-mono before fades and normalization. Native DSP/service, WASM/Node, and muted private bundle roundtrip passed. Integrated verification: 468 Rust workspace tests, 18 optional CLAP tests, 186 Node tests, 131/131 muted browser checks at both URL layouts, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 98.60% line and 88.71% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 97/97 semantic mutants killed.

Next: v0.315.0 — sample DC offset measurement and explicit bounded correction in the local editor.
