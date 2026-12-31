# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.428.0 — polyphonic sustain behavior with per-channel deferred voice releases and deterministic stealing; actual MIDI parser/synthetic packet integration. Per-channel and MPE master/member pedal retention, bounded stealing/retrigger, recovery, independently authored numeric WASM event fixtures. Full integration passed: 554 workspace Rust, 19 optional CLAP, 277 Node, 216 browser checks per URL layout, 33/33 editor mutations, 146/146 DSP semantic mutants, 98.57% line/88.68% branch coverage, lint, and both audits.

Next: v0.429.0 — distinguish channel All Notes Off and All Sound Off at MIDI input, bounded targeted cleanup and no cross-channel state corruption. Review existing special recovery behavior first.
