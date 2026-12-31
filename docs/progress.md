# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.311.0 — web/private bundle AIFF conversion workflow with original retained and conversion fingerprint verification. Explicit browser AIFF conversion, separate download/attachment actions, original source unchanged, source and canonical WAV fingerprints, and verified local private bundle restoration containing converted bytes only. Native DSP/service, WASM/Node bundle, and muted browser conversion/download/attach/restore passed. Integrated verification: 465 Rust workspace tests, 18 optional CLAP tests, 182 Node tests, 128/128 muted browser checks at both URL layouts, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 98.58% line and 88.74% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 94/94 semantic mutants killed.

Next: v0.312.0 — non-destructive sample edit fade-in/fade-out with exact sample boundaries and preview parity.
