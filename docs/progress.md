# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.257.0 — linked stereo downward expander with adjustable soft knee and sidechain. New linked stereo expander (module 109) with bounded soft knee, linked peak, independent mono sidechain, attenuation cap, and sample-rate-scaled open/close times. Rust DSP/property and document tests, WASM numerical tests, and muted editor roundtrip passed. Integrated verification follows.

Next: v0.258.0 — stereo frequency-selective de-esser with gain-reduction metering.

Exact v0.257 integrated verification: 337 Rust workspace tests, 18 optional CLAP tests, 128 Node tests, 75/75 muted browser tests on each root and Pages scope, twelve editor coverage gates, 5/5 editor semantic mutants, formatting, Clippy, and both dependency audits passed. DSP source coverage 98.17% lines (13,475/13,726) and 86.51% branches (2,386/2,758). A fresh 39-case DSP mutant run is underway, including a new expander attenuation cap mutation. The preceding v0.256 full suite killed all 38 prior mutants. No PR or deployment.
