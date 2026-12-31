# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.325.0 — polyphonic sample voice envelopes with independent attack/release and bounded stealing. Optional per-voice attack and natural-end fade, bounded 0–2000ms; pitched remaining source frames determine the exact endpoint. Native DSP/service, WASM/Node, and muted authoring tests passed.

Next: v0.326.0 — sample playback velocity control with deterministic per-voice gain.
