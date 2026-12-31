# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.408.0 — explicit per-conflict keep or unique rename resolution. Requires explicit reviewed unique rename or keep choice; atomic preservation of local conflicting entries. Replaced an equivalent diagnostic mutant with a real incorrect keep path and verified 31/31 editor mutants. Full integration passed: 540 Rust, 19 optional CLAP, 257 Node, 199 browser tests per URL layout, 31/31 editor semantic mutants, 135/135 DSP mutants, per-component coverage, lint, and both audits.

Next: v0.409.0 — checked previous valid preset recovery and explicit unreadable-current replacement.
