# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.296.0 — stereo precedence microdelay with independent dry channels and mono-compatibility blend. Stereo precedence microdelay (145), signed late-channel offset including sub-sample interpolation, independent dry input, optional mono anchor, and exact bounded delay allocation. Native signed impulse, fractional and budget references, strict service/WASM checks, and muted browser roundtrip passed. Full integration passed: 442 Rust workspace tests, 18 optional CLAP tests, 167 Node tests, 114 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.52% and branch 88.43%, formatting, both Clippy configurations, security audits, and checkpoint metadata. Expanded 79-case DSP mutation suite running in isolated disk-backed scratch.

Next: v0.297.0 — stereo through-comb flanger with fractional delay modulation and signed feedback.
