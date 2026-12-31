# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.360.0 — multi-rate physical-model partition invariance and uninstrumented block benchmark. Four physical models preserve exact stream output across unequal blocks at four rates; 16 uninstrumented release workloads measured and documented.

Integration at v0.360: 529 Rust workspace tests, 18 optional CLAP tests, 229 Node tests, 171/171 muted Chromium tests on each root and Pages path, 16 editor coverage gates, 16/16 editor semantic mutants, DSP 22,410/22,724 lines (98.62%) and 4,537/5,102 branches (88.93%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 131/131 mutants.

Next: v0.361.0 — shared rate-aware lookahead buffering metadata and impulse verification.
