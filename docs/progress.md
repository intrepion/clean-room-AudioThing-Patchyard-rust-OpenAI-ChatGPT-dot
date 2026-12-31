# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.420.0 — per-step nonnegative micro-delay bounded by rate and next-clock cancellation, gate only after scheduled delay, deterministic reset/overlap behavior; never anticipate clock. Exact nonnegative gate onset and cancellation on later clock; Rust, service, WASM, 269 Node tests, and browser authoring passed. Four semantic mutations added for exact direction, shuffle, rest and gate timing.

Next: v0.421.0 — original sample-clock swing division module or control; alternation avoids accumulated rounding and returns to exact two-step duration.
