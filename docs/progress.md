# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.265.0 — seeded optional dither and bounded error feedback for bit reduction. Existing bit reducer now exposes bit depth, hold, mix, seeded opt-in triangular dither, and bounded error feedback. Disabled settings retain exact legacy output including signed zero. Seed/hold, statistical dither, DC error feedback, overload, service/WASM, and muted roundtrip tests passed.

Next: v0.266.0 — subharmonic divider with hysteretic crossing and silence detection.
