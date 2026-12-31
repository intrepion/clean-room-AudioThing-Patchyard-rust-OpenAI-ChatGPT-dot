# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.175.0 — single-sideband frequency shifter. Single-sideband frequency shifter module 95 uses a 127-tap Hann-windowed FIR Hilbert transformer and signed quadrature Hz translation (-2000..2000), controls 150/151 with live ramps. 63-sample wet delay, finite-bandwidth approximation; synthetic 2 kHz ±500 Hz shows opposite image power below -40 dB, zero shift exact delayed unity. 214 DSP, 79 Node tests.

Next: v0.176.0 — granular pitch and density control.
