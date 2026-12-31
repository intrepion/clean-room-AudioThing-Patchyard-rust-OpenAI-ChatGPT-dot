# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.99.0 — native device negotiation and recovery. Native device negotiation prefers compatible stereo defaults and otherwise selects bounded supported rate/channel/format ranges. Device error wakes the idle UI, silences/drops the stream, and requires explicit retry; stale generation events cannot stop newer streams. Synthetic negotiation tests and real headless GL readback passed; no actual audio hardware accessed.

Next: v0.100.0 — native MIDI adapter.
