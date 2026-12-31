# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.287.0 — hysteretic bipolar logic module with selectable AND, OR, XOR, and NAND. Hysteretic bipolar logic (136), independent comparison states, live threshold/deadband, four signed-output Boolean operations, and complement. Exact truth tables, Schmitt persistence, strict service/WASM tests, and muted browser roundtrip passed. Full integration passed: 422 Rust workspace tests, 18 optional CLAP tests, 158 Node tests, 105 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.46% and branch 87.79%, formatting, both Clippy configurations, security audits, and checkpoint metadata. An isolated eight-mutant compiler pilot killed 8/8 in both modes (29.530 s without incremental, 22.963 s with incremental, 22.2% faster); the expanded 70-case DSP suite is running with incremental compilation in disk-backed scratch. The pilot is documented separately from the full gate.

Next: v0.288.0 — dual-output stereo peak/RMS follower with independent envelope times and linked mode.
