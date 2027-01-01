# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.468.0 — Redo, redo invalidation on new edit, selection/cable-gesture restoration, and identity-safe history limit.. Bounded redo, restored authored graph and cursors, branching edits invalidate future. Full integration passed: 601 workspace Rust, 19 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 160/160 DSP semantic mutants, 98.53% line/88.12% branch coverage, lint, both audits.

Next: v0.469.0 — Native authored patch dirty state and explicit save/reload on caller-selected paths; refuse overwriting changed disk bytes, offer a fresh output path..
