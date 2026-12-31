# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.203.0 — MIDI channel filtering and mapping. Per-node incoming channel bitmask and preserve/remap destination, including note, pressure, bend, timbre, and CC packets. Route changes silence old held voices and reset CC state; existing mono channel explicitly editable. Incoming panic maps through the same route. Exact event-family mapping native tests passed.

Next: v0.204.0 — polyphonic expression lane editor.
