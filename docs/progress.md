# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.290.0 — trigger delay with bounded pending event queue and explicit cancellation. Queued trigger delay (139), fixed 16-event FIFO, sample-accurate deadlines, zero-delay bypass, drop-new overflow indication, and cancellation priority. Native deadline/overflow/wrap reference, strict service/WASM validation, and muted browser roundtrip passed. Full integration follows.

Next: v0.291.0 — pulse width and period measurement with validity and missing-clock expiry.
