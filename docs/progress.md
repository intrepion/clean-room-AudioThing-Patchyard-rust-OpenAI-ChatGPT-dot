# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.147.0 — exponential attack and release control. Existing ADSR adds independently authored normalized exponential attack/release curve blends (43/44) and restart-only stage time/sustain controls (45–48). Linear default preserves existing samples; exact rate-scaled endpoints, release/retrigger from current state, and curve direction verified at 8/48/384 kHz. 167 DSP and 51 WASM Node tests.

Next: v0.148.0 — dual envelope with independent outputs.
