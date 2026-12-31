# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.135.0 — additive partial oscillator with bounded partial count. Appended additive oscillator 61 and partial count control 16 (1–16, fractional fade, normalized 1/n harmonic weights). Single sine/cosine recurrence, sample-rate-aware fade from 40–45% of rate, 5 ms count ramp, independent partial-sum and band-boundary tests. 149 DSP, 39 WASM Node, and server control/macro tests passed.

Next: v0.136.0 — sample-rate-aware oversampling quality mode.
