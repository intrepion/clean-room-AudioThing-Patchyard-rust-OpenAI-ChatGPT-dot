# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.150.0 — transient detector and holdoff. Transient detector 71 computes positive difference between 1 ms and 20 ms absolute-amplitude followers, rising novelty threshold, separate pulse and novelty outputs, controls 59–61 threshold/holdoff/pulse duration. Seed-free polarity-independent burst fixtures at 8/48/384 kHz, exact two-pulse holdoff, steady-state and malformed input tests. 172 DSP and 54 WASM Node tests.

Next: v0.151.0 — peak detector and RMS smoothing.
