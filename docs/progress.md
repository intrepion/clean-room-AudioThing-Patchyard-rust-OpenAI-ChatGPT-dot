# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.100.0 — native MIDI adapter. Explicit native MIDI lease with port listing/selection, bounded atomic SPSC handoff to the shared polyphonic engine, channel-specific all-notes-off, overflow and close fail silent, and no device opening during tests. Synthetic MIDI note-on/off and capacity checks plus headless GL verified.

Next: v0.101.0 — native patch editor.
