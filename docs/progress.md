# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.136.0 — sample-rate-aware oversampling quality mode. Restart-only waveshaper/folder controls 17–19: opt-in 4x through 48 kHz, 2x through 96 kHz, bypass above; interpolated input and unity-DC 65/33-tap symmetric FIR decimation. No render allocations; eight-base-frame FIR delay. Measured >80% folded harmonic reduction at 44.1/96 kHz while retaining >70% fundamental power. 151 DSP, 40 WASM Node, and service validation passed.

Next: v0.137.0 — sub oscillator and octave control.
