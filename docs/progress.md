# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.372.0 — browser WASM snapshot integration and exact individual-query parity. Explicit WASM snapshot copies stable node IDs and agrees with individual queries after control edits. Rust, service, and WASM tests passed.

Integration at v0.372: 533 Rust workspace tests, 18 optional CLAP tests, 238 Node tests, 178/178 muted Chromium tests on each root and Pages path, 16 editor coverage gates, 16/16 editor semantic mutants, DSP 22,515/22,833 lines (98.61%) and 4,552/5,118 branches (88.94%). Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 133/133 mutants.

Next: v0.373.0 — native stopped-only selected-module buffering inspector.
