# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.444.0 — explicit mapping of selected imported event lanes to existing MIDI nodes, clipped/capped time window and atomic undo, no silent cross-channel broadcast. Single reviewed target and channel, exact rational event timestamps, bounded cutoff, atomic undo and portable patch validation; no automatic playback. Full integration passed: 573 workspace Rust, 19 optional CLAP, 293 Node, 226 browser checks per URL layout, 38/38 editor mutations, 157/157 DSP semantic mutants, 98.41% line/87.97% branch coverage, lint, and both audits.

Next: v0.445.0 — explicit local SMF export of caller-authored events, deterministic tick/tempo and note-off handling; no built-in musical sequences.
