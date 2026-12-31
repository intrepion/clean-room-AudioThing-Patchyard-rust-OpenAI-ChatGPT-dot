# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.302.0 — stereo DC removal with independently measurable mid/side response and dry bypass. Stereo mid-side DC removal (151), independent live poles, L/R and M/S partial modes, linked wet mix, exact unaffected component and dry endpoints. Four-rate step response, strict service/WASM checks, and muted browser roundtrip passed. Integrated verification: 455 Rust workspace tests, 18 optional CLAP tests, 173 Node tests, 120/120 muted Chromium checks at both root and Pages paths, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 98.57% line and 88.73% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 85/85 semantic mutants killed.

Next: v0.303.0 — frequency-selective mid/side width processor with exact neutral response.
