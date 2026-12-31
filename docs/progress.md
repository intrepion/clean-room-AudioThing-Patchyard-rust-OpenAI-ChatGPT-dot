# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.200.0 — sample-accurate host tempo changes. Bounded 128-event absolute-render-frame tempo queue consumed before the target sample. Preserves integer phase, supports sorted insertion and explicit clearing, rejects past/duplicate events and invalid BPM. Optional patch transport timeline with initial tempo, play state, and millisecond events compiled to actual sample rate; exact native integration test passed.

Next: v0.201.0 — MIDI clock/start/stop/continue decode.
