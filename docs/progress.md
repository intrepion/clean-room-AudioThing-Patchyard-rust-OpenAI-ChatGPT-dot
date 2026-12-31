# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.436.0 — portable validated per-node authored tuning specification with backward-compatible old patch imports and shared native/WASM application. Optional strict bounded MIDI tuning in authored patch, shared Rust validation, exact numerical WASM application, portable save and undo. Full integration passed: 562 workspace Rust, 19 optional CLAP, 285 Node, 221 browser checks per URL layout, 35/35 editor mutations, 152/152 DSP semantic mutants, 98.50% line/88.27% branch coverage, lint, and both audits.

Next: v0.437.0 — explicit tuning reference note/Hz and out-of-range policy, exact ratio-to-CV mapping; preserve A4 default.
