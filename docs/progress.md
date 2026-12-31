# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.281.0 — dual-output hysteretic window comparator with distinct entry and exit boundaries. Hysteretic window comparator (130) with inclusive symmetric entry, wider exit while inside, complementary gate outputs, live center/half-width/margin, and independent center input. Native boundary and invalid input tests, service and exact WASM validation, and muted browser roundtrip passed. Full integration passed: 410 Rust workspace tests, 18 optional CLAP tests, 152 Node tests, 99 browser tests per root/Pages layout, 12 editor coverage gates, 5/5 editor mutations, DSP line 98.42% and branch 87.49%, formatting, Clippy in both configurations, security audits, and checkpoint metadata. The mutation harness detected an ambiguous legacy gate anchor after 40 successful kills; both gate anchors now target their own hold path, and the corrected expanded suite killed 64/64 mutants.

Next: v0.282.0 — asymmetric linear/exponential slew with editable rise and fall times.
