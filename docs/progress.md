# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.427.0 — MIDI CC64 sustain behavior in mono note/gate, separate physical held/deferred states, retrigger and pedal release, channel reset. Separate physical-key and sounding priority state, deferred release and pedal-up, recovery, synthetic WASM event timings.

Next: v0.428.0 — polyphonic sustain behavior with per-channel deferred voice releases and deterministic stealing; actual MIDI parser/synthetic packet integration.
