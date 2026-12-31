# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.258.0 — stereo frequency-selective de-esser with gain-reduction metering. Linked stereo frequency-selective de-esser with latest per-module gain reduction metering in shared Rust, WASM, and web playback. Rate-scaled high-pass extraction, linked bounded removal, six preparation-only controls, dry bypass, and no extra audio buffer. Focused native, service, WASM numerical, and muted browser playback tests passed. Full integration follows.

Next: v0.259.0 — envelope-controlled dynamic equalizer with independent attack/release.

Exact v0.258 integrated verification: 339 Rust workspace tests, 18 optional CLAP tests, 129 Node tests, 76/76 muted browser tests on each root and Pages path, twelve editor coverage gates, 5/5 editor semantic mutants, all 40 focused DSP semantic mutants, formatting, Clippy, and both dependency audits passed. DSP source coverage is 98.13% lines (13,596/13,855) and 86.43% branches (2,408/2,786). The new mutation verifies high-band subtraction; muted browser playback verifies the real meter and stop reset. No PR or deployment.
