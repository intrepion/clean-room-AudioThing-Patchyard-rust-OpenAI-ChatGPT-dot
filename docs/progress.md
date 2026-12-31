# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.258.0 — stereo frequency-selective de-esser with gain-reduction metering. Linked stereo frequency-selective de-esser with latest per-module gain reduction metering in shared Rust, WASM, and web playback. Rate-scaled high-pass extraction, linked bounded removal, six preparation-only controls, dry bypass, and no extra audio buffer. Focused native, service, WASM numerical, and muted browser playback tests passed. Full integration follows.

Next: v0.259.0 — envelope-controlled dynamic equalizer with independent attack/release.
