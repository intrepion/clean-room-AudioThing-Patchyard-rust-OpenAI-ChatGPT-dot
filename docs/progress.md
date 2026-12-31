# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.145.0 — multi-segment envelopes with bounded authored points. Multi-segment envelope 69: one to four authored duration/target pairs, stable restart-only controls 32–40, bounded 0–30 s and 0–1 target, exact linear endpoints, rising edge restart, zero-duration segments safely skipped. 164 DSP, 49 WASM Node and patch service tests.

Next: v0.146.0 — loopable envelope and retrigger policy.
