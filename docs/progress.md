# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.255.0 — cross-platform release candidate rehearsal with explicit unsupported-platform report. Private v0.254 rehearsal: exact extracted Linux ARM64 desktop and CLAP archives, headless GPU and independent C ABI, three desktop cross-target checks, four mobile Rust archive/symbol checks, six Swift/Kotlin bridge smokes, explicit unsupported native SDK/DAW/device report. No publication.

Next: v0.256.0 — v0.256 internal integration, audit, and documented comparison (no PR).

Integrated verification on v0.255: 334 Rust workspace tests, 18 optional CLAP tests, 127 Node tests, 74/74 muted browser tests on each root and Pages scope, twelve per-component editor coverage gates, 5/5 editor semantic mutants, formatting, Clippy, and both dependency audits passed. DSP source 98.15% line (13,343/13,594) and 86.46% branch (2,357/2,726). The full 38-case DSP mutation rerun is in progress, including the new external-input block traversal mutation. See rehearsal-255.md for exact private package, architecture, and unavailable-platform evidence. v0.256 internal integration awaits the final mutation result and exact-version verification. No PR, deployment, release, device audio/MIDI access, or external music.
