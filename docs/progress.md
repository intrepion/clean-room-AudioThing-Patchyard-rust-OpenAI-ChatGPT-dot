# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.299.0 — linked stereo parametric peaking equalizer with independently editable frequency, Q, and gain. Stereo parametric peaking EQ (148), shared normalized TPT band, signed gain delta with exact center dB, live center/Q/gain/mix, neutral dry and bounded octave CV. Four-rate independent references, exact WASM center energy ratio, strict service validation, and muted browser roundtrip passed. Full integration passed: 449 Rust workspace tests, 18 optional CLAP tests, 170 Node tests, 117 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.55% and branch 88.60%, formatting, both Clippy configurations, security audits, and checkpoint metadata. Expanded 82-case DSP mutation suite running in isolated disk-backed scratch.

Next: v0.300.0 — stereo dual-shelf equalizer with independent crossover frequencies and signed shelf gain.
