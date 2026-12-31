# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.441.0 — bounded Standard MIDI File import parser for caller-provided bytes; type 0 and type 1 scope, VLQ/channel/running-status strictness, no playback or external data. Strict format 0/1 PPQ parser, bounded caller-owned byte input, no metadata text retention, synthetic controller-only regression fixtures.

Next: v0.442.0 — exact PPQ tempo event conversion to absolute time; reject unsupported SMPTE/ambiguous forms clearly, sample partition invariance and event caps.
