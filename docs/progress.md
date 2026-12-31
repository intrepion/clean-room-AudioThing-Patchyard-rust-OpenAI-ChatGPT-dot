# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.144.0 — random trigger source with rate and reproducibility. Random trigger module 68 samples independent seeded Bernoulli opportunities at 0.01–40 Hz, chance 0–1, and 1–20 ms duration. Stable controls 28–31, integer restart-only seed, live rate ramp/next-event chance and width. Exact high/low sample counts at 8/48/384 kHz; 162 DSP, 48 WASM Node, and service validation.

Next: v0.145.0 — multi-segment envelopes with bounded authored points.
