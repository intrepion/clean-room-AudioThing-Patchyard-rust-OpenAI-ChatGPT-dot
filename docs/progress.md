# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.189.0 — sampler polyphony and voice limits. Polyphonic WAV sampler module 102: immutable shared PCM buffer, fixed 16-voice maximum, configurable 1–16 voices, rising-edge overlap, deterministic oldest-voice stealing, and live fixed-headroom level. Shared per-plan sample budget includes mono and poly players. Exact overlap, voice stealing, rate conversion, and bounds passed.

Next: v0.190.0 — slice trigger and pitch mapping.
