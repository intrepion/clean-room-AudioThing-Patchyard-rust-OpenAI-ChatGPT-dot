# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.369.0 — reference-rate comparison for fixed-frame versus rate-dependent buffering. Explicit stopped 44.1/48/96 kHz comparison preserves graph and exposes fixed-frame mismatch. Rust, service, and WASM tests passed.

Next: v0.370.0 — explicit aggregate-only latency comparison report with stale invalidation.
