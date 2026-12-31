# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.132.0 — hard sync oscillator and discontinuity smoothing. Dedicated hard-sync saw oscillator module 58, independent pitch/amplitude/sync input, rising edge resets phase, compact rate-scaled cubic correction carries previous output through reset, including retriggers. Not brickwall bandlimited. 145 DSP tests, 36 WASM Node tests, and workspace lint passed.

Next: v0.133.0 — frequency modulation with explicit Hz input.
