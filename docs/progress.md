# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.308.0 — bounded IEEE float32 WAV import with explicit nonfinite and out-of-range rejection. Strict normalized IEEE float32 WAV with accepted base/zero-extension headers, optional exact fact frame count, finite normalized samples, and atomic rejection of nonfinite or out-of-range media. Native DSP/service, WASM/Node, and muted browser attachment/rejection passed.

Next: v0.309.0 — WAVE_FORMAT_EXTENSIBLE validation for supported PCM and float subformats, canonical channel masks, and bounded metadata.
