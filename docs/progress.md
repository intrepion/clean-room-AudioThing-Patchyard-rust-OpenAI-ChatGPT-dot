# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.448.0 — integrated previous-offline upgrade, portable authored timeline/scale, MIDI note-state recovery, deterministic exact numerical replay, and full cross-layout acceptance. Exact prior v0.432 offline update in both URL layouts, portable tuning and controller timeline persistence, and deterministic local export. Full integration passed: 577 workspace Rust, 19 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 158/158 DSP semantic mutants, 98.41% line/87.99% branch coverage, lint, and both audits.

Next: v0.449.0 — shared strict portable patch format.
