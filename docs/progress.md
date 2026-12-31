# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.151.0 — peak detector and RMS smoothing. Peak and RMS detector 72, independent 0–1 peak decay and mean-square-to-RMS outputs, controls 62/63 (1–1000 ms). Instantaneous peak attack, exact exponential decay/RMS step at 8–384 kHz, known sine RMS, malformed input and bounded level. 174 DSP, 55 WASM Node tests.

Next: v0.152.0 — CV rectifier and comparator.
