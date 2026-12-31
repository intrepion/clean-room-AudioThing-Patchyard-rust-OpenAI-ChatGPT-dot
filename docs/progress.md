# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.344.0 — frequency-selective spectral delay with capped history and per-band feedback. Three independently authored integer-hop delays, bounded signed feedback, preallocated history, and impulse alignment. Focused Rust, service, WASM, and browser tests passed.

Integration at v0.344: 509 Rust workspace tests, 18 optional CLAP tests, 215 Node tests, 158/158 muted Chromium tests on each root and Pages path, 15 editor coverage gates, 13/13 editor semantic mutants, DSP 21,874/22,183 lines (98.61%) and 4,398/4,954 branches (88.78%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 122/122 mutants.

Next: v0.345.0 — spectral flux feature detector for control routing, with validity and threshold test fixtures.
