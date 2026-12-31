# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.305.0 — strict 24-bit integer PCM WAV import preserving decoded precision, including odd-byte chunk padding. Strict little-endian signed PCM24 WAV import preserving source precision, mono duplication, odd-byte padding, exact stride and rate validation, bounded frames, explicit PCM16 edit, and unchanged original fingerprints. Native DSP/service, WASM/Node, and muted browser attachment passed. Integrated verification: 460 Rust workspace tests, 18 optional CLAP tests, 176 Node tests, 123/123 muted browser checks at both URL layouts, 12 editor coverage gates, 5/5 editor semantic mutants, 98.59% DSP line and 88.92% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 88/88 semantic mutants killed.

Next: v0.306.0 — strict 32-bit integer PCM WAV import and signed extrema validation.
