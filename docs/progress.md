# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.139.0 — multi-voice unison detune and gain normalization. New unison oscillator 63 with 1–7 voices (symmetric fractional pair fades) and 0–100 cents detune. Dormant voices advance, per-frame weighted normalization bounds peak, ratio cache avoids repeated exponentiation at steady controls, and 5 ms ramps keep phases continuous. 155 DSP, 43 WASM Node, and patch validation tests passed.

Next: v0.140.0 — stereo width and mid/side matrix.
