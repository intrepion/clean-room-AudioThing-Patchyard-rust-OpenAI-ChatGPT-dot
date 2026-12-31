# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.238.0 — native keyboard and assistive-control regression. Reverse and first/last keyboard selection, descriptive focus and exact port counts/pending cable in titles, F1 keyboard help, and non-repeating structural commands. Twenty-three synthetic desktop tests and Clippy passed; full OS accessibility tree not claimed.

Next: v0.239.0 — native iOS audio interruption and route change handling.

Integrated verification: 321 Rust workspace tests (including 23 synthetic desktop tests), 9 optional CLAP tests, 121 Node tests, 72/72 muted browser tests on each root and Pages path, all nine editor coverage gates, formatting, Clippy, and both dependency audits passed. DSP source coverage is unchanged at 98.17% line and 86.47% branch; the previous 37/37 mutation result is carried forward after proving DSP source, properties, and mutation script are byte-identical to b2b8cd5. Windows x64, Windows ARM64, and macOS ARM64 desktop cross-target type checks passed on Omarchy; the Linux headless GPU render passed with GL and six distinct colors. No live audio input/output or MIDI devices were opened by the tests; no physical Windows/macOS verification or full accessibility tree is claimed. No PR, deployment, or release.
