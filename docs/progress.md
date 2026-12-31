# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.169.0 — multi-tap delay with independent tap levels. Multi-tap delay module 90: four independent 1–2000 ms fractional taps and signed levels, common mix, 5 ms ramps. Shared two-second line counted in 32 MiB plan budget; sum preserves overlapping polarity, exact impulse and fractional-delay tests, dry endpoint. 203 DSP and 73 WASM Node tests plus native control/budget coverage.

Next: v0.170.0 — tempo-synced delay subdivisions.
