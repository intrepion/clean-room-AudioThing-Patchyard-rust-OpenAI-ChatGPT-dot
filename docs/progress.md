# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.173.0 — spectral freezing and release. Spectral freeze module 93, 1024-point sqrt-Hann STFT with half-hop overlap-add, retained complex magnitudes and measured prior-frame phase advance. Gate captures at next hop, 5 ms onset/10–1000 ms release controls 145/146, bounded resource budget. Held bin-centred tone energy/magnitudes and exact dry release in native/WASM; 210 DSP, 77 Node tests.

Next: v0.174.0 — stereo pitch shifter.
