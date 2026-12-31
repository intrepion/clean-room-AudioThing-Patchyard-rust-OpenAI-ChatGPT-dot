# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.400.0 — actual large rack browser workload and before/after DOM and timing comparison. Exact v0.394/v0.400 measured comparison: visible cable rows limited to 24 instead of 512 or 1,024, with 95.2% and 97.6% fewer cable-list descendants; see benchmarks.md for actual import and query timings; disposable muted Chromium, 128 and 256 synthetic nodes, 512 and 1,024 cables. Full integration passed: 540 Rust, 19 optional CLAP, 249 Node, 191 browser tests per URL layout, 26/26 editor semantic mutants, 135/135 DSP mutants, per-component coverage, lint, and both audits.

Next: v0.401.0 — unique preset rename retaining authored content, favorites, and recent references.
