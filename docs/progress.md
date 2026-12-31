# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.305.0 — strict 24-bit integer PCM WAV import preserving decoded precision, including odd-byte chunk padding. Strict little-endian signed PCM24 WAV import preserving source precision, mono duplication, odd-byte padding, exact stride and rate validation, bounded frames, explicit PCM16 edit, and unchanged original fingerprints. Native DSP/service, WASM/Node, and muted browser attachment passed.

Next: v0.306.0 — strict 32-bit integer PCM WAV import and signed extrema validation.
