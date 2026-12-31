# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.306.0 — strict 32-bit integer PCM WAV import and signed extrema validation. Strict signed little-endian PCM32 WAV: normalized f32 rounding, exact small signed values, extrema, mono/stereo, exact alignment, rate and frame bounds. Native DSP/service, WASM/Node, and muted browser attachment passed.

Next: v0.307.0 — unsigned 8-bit PCM WAV import with exact zero midpoint and mono duplication.
