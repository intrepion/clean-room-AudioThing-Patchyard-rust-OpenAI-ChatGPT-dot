# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.290.0 — trigger delay with bounded pending event queue and explicit cancellation. Queued trigger delay (139), fixed 16-event FIFO, sample-accurate deadlines, zero-delay bypass, drop-new overflow indication, and cancellation priority. Native deadline/overflow/wrap reference, strict service/WASM validation, and muted browser roundtrip passed. Full integration passed: 428 Rust workspace tests, 18 optional CLAP tests, 161 Node tests, 108 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.48% and branch 88.05%, formatting, both Clippy configurations, security audits, and checkpoint metadata. Expanded 73-case DSP mutation suite running with incremental compilation in isolated disk-backed scratch.

Next: v0.291.0 — pulse width and period measurement with validity and missing-clock expiry.
