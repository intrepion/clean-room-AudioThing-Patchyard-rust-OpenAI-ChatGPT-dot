# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.289.0 — clocked burst generator with exact pulse count, sample spacing, and reset cancellation. Triggered pulse burst (138) with exact sampled spacing and count, optional retrigger restart, cancel priority, and remaining-pulses output. Four-rate independent reference, strict service/WASM tests, and muted browser roundtrip passed. Full integration follows.

Next: v0.290.0 — trigger delay with bounded pending event queue and explicit cancellation.
