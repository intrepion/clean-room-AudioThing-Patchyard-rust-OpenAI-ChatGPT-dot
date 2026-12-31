# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.368.0 — explicit paired alignment application with shared stale guards and atomic undo. Complementary known routes grouped by exact matching frame count; reviewed atomic apply and undo. Rust, service, and WASM tests passed.

Integration at v0.368: 532 Rust workspace tests, 18 optional CLAP tests, 235 Node tests, 176/176 muted Chromium tests on each root and Pages path, 16 editor coverage gates, 16/16 editor semantic mutants, DSP 22,506/22,824 lines (98.61%) and 4,552/5,118 branches (88.94%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 133/133 mutants.

Next: v0.369.0 — reference-rate comparison for fixed-frame versus rate-dependent buffering.
