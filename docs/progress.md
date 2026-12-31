# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.348.0 — uninstrumented spectral processing p99 block benchmark and allocation accounting. Uninstrumented actual 18-workload spectral benchmark at 48/96 kHz and 128-frame blocks: p99 3.083–104.581 µs, largest accounted state 680,120 bytes. All outputs bounded; measured results recorded in benchmark documentation.

Integration at v0.348: 516 Rust workspace tests, 18 optional CLAP tests, 218 Node tests, 160/160 muted Chromium tests on each root and Pages path, 15 editor coverage gates, 13/13 editor semantic mutants, DSP 22,112/22,424 lines (98.61%) and 4,450/5,010 branches (88.82%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 124/124 mutants.

Next: v0.349.0 — stereo phase scope with bounded in-memory vectors and channel correlation.
