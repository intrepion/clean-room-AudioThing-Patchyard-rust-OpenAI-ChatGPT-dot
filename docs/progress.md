# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.429.0 — distinguish channel All Notes Off and All Sound Off at MIDI input, bounded targeted cleanup and no cross-channel state corruption. Review existing special recovery behavior first. Typed CC120 and CC123 share native and Rust/WASM event dispatch with distinct sustain, envelope, and channel recovery semantics.

Next: v0.430.0 — optional sostenuto CC66, capture currently held keys only, independently release with sustain interaction and recovery.
