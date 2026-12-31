# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.352.0 — integrated spectral signal chain, offline reproduction receipt, and exact cross-layout rehearsal. Exact imported numeric spectral chain rendered byte-identical offline PCM16 and receipt across reload; new isolated spectral inspection helpers reached 100% line and branch coverage. Actual v0.336 → v0.352 offline worker upgrade passed at both root and Pages paths, preserving exact draft slots, preset, and PCM16/PCM24 private bundle bytes.

Integration at v0.352: 516 Rust workspace tests, 18 optional CLAP tests, 222 Node tests, 164/164 muted Chromium tests on each root and Pages path, 16 editor coverage gates including 100% spectral inspection helpers, 16/16 editor semantic mutants, DSP 22,112/22,424 lines (98.61%) and 4,450/5,010 branches (88.82%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 124/124 mutants.

Next: v0.353.0 — differential string pickup position and depth without changing feedback loop.
