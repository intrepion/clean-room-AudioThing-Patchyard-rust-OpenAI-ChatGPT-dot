# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.264.0 — band-selective harmonic exciter with wet/dry level matching. Stereo harmonic exciter (module 116), odd/even high-band residual, fixed-storage 4x/2x decimation, bounded linked wet RMS matching, and exact dry mix. Spectral projections, low-band preservation, matching, bounds, service/WASM tests, and muted browser roundtrip passed. Ten-node synthetic release benchmark added; integrated verification follows.

Next: v0.265.0 — seeded optional dither and bounded error feedback for bit reduction.

Exact v0.264 integrated verification: 358 Rust workspace tests, 18 optional CLAP tests, 135 Node tests, 82/82 muted browser tests per root and Pages path, twelve editor coverage gates, 5/5 editor semantic mutants, all 46 DSP semantic mutants, formatting, Clippy, and both dependency audits passed. DSP source coverage 98.24% lines (14,431/14,690) and 86.82% branches (2,608/3,004). The new mutation verifies wet RMS matching. The exact release benchmark is recorded in benchmarks.md. No PR or deployment.
