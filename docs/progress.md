# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.138.0 — phase-aligned oscillator reset. Added backward-compatible third reset input to sine, sub, and additive oscillators; stable control 21 selects 0–1 cycles (1 wraps to 0). Rising threshold 0.5, held gates do not repeat, phase target changes wait for a new edge, malformed gates fail safely. Updated modulation preview, service validation, 153 DSP and 42 WASM Node tests.

Next: v0.139.0 — multi-voice unison detune and gain normalization.
