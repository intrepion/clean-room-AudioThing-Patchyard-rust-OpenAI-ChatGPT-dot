# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.201.0 — MIDI clock/start/stop/continue decode. MIDI realtime clock module 105: exact complete F8/FA/FB/FC decoding, 24 PPQN phase, start reset, stop suppresses pending pulses, continue preserves position. Host and WASM event entry points and safe native single-byte queue packing verified synthetically. Native device timing reception remains disabled by default; no MIDI device opened.

Next: v0.202.0 — MIDI CC learn and parameter assignment.
