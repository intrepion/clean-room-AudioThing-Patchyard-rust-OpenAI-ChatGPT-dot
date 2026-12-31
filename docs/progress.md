# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.309.0 — WAVE_FORMAT_EXTENSIBLE validation for supported PCM and float subformats, canonical channel masks, and bounded metadata. Strict WAVE_FORMAT_EXTENSIBLE subset, with complete PCM/float GUIDs, canonical mono/stereo speaker masks, exact 22-byte extension, valid bits equal container width, and bounded metadata. Native DSP/service, WASM/Node, and muted browser attachment passed.

Next: v0.310.0 — strict big-endian AIFF PCM parser and explicit canonical WAV conversion for local source files.
