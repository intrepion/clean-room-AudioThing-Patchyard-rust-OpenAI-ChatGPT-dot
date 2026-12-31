# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.245.0 — host latency reporting and bounded compensation. Accurate zero-latency reporting for the current fixed CLAP route and first-party host, bounded preallocated stereo path compensation up to 16,384 samples, cross-block impulse alignment and invalid block/reset tests. Rust, Clippy, and independent C ABI passed.

Next: v0.246.0 — plugin sandbox/failure containment verification with synthetic fixtures.
