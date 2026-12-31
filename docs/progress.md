# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.190.0 — slice trigger and pitch mapping. Polyphonic sampler adds up to 64 equal source slices, normalized slice control/CV, and semitone plus octave CV pitch latched per rising edge. Per-voice 16-bit fractional source step, clamped ±4 octave traversal, no interpolation across slice end, and existing voice limit. Exact reverse-free slice/pitch/rate fixtures passed.

Next: v0.191.0 — sample asset reference integrity and missing-file handling.
