# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.428.0 — polyphonic sustain behavior with per-channel deferred voice releases and deterministic stealing; actual MIDI parser/synthetic packet integration. Per-channel and MPE master/member pedal retention, bounded stealing/retrigger, recovery, independently authored numeric WASM event fixtures.

Next: v0.429.0 — distinguish channel All Notes Off and All Sound Off at MIDI input, bounded targeted cleanup and no cross-channel state corruption. Review existing special recovery behavior first.
