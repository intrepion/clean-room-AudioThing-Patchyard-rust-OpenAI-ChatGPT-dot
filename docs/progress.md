# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.341.0 — multi-band envelope vocoder with independent carrier and modulator routing. Stereo carrier/mono modulator envelope vocoder with 8/16 logarithmic bands, adjustable range, Q, attack, release, and smoothed wet gain; focused Rust, service, WASM, and browser tests passed.

Integration at v0.341: 502 Rust workspace tests, 18 optional CLAP tests, 212 Node tests, 155/155 muted Chromium tests on each root and Pages path, 15 editor coverage gates, 13/13 editor semantic mutants, DSP 21,425/21,729 lines (98.60%) and 4,279/4,826 branches (88.67%). Formatting, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 119/119 mutants.

Next: v0.342.0 — selective frequency-range spectral hold with live low/high boundary controls.
