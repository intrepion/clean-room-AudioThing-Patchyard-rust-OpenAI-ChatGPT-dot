# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.293.0 — clocked three-way sequential signal switch with deterministic direction and wrap. Clocked sequential switch (142), selectable initial lane, forward/reverse wrap, Schmitt clock, shared sample-count transition smoothing, and normalized active-lane CV. Native exact direction and amplitude reference, strict service/WASM checks, and muted browser roundtrip passed. Full integration passed: 434 Rust workspace tests, 18 optional CLAP tests, 164 Node tests, 111 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.50% and branch 88.18%, formatting, both Clippy configurations, security audits, and checkpoint metadata. Expanded 76-case DSP mutation suite running in isolated disk-backed scratch.

Next: v0.294.0 — attack-hold-release envelope with gated hold, curvature, and explicit retrigger policy.
