# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.388.0 — authored group anchor alignment with one atomic layout undo. Detached alignment checks bounds and collapsed groups, and exact browser acceptance confirms a single layout undo with unchanged routing. Full integration: 540 Rust, 19 optional CLAP, 241 Node, 181 browser checks per URL layout, 18 editor components (new selection and layout both 100% line/branch), 18/18 editor semantic mutants, 98.61% DSP line/88.95% branch, 135/135 DSP mutations, lint, and both audits.

Next: v0.389.0 — deterministic group anchor distribution preserving endpoints.
