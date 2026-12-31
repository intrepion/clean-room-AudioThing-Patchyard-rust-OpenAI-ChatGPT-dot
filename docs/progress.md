# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.156.0 — resonator bank and damping. Resonator bank module 79 uses four unity-peak bandpass filters with independent frequencies 74–77, shared damping-to-Q mapping 78 and normalized wet/dry mix 79, sample-clock 5 ms ramps. Reference parallel sum, damping-tail energy, and exact dry endpoint tested; 182 DSP and 60 WASM Node tests.

Next: v0.157.0 — formant filter and original vowel presets.
