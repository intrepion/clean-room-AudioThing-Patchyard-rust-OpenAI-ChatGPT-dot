# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.232.0 — calibration signal generator and measurement readout. Original deterministic stereo calibration probe, disabled by default; explicit frequency, bounded peak level, and four channel/polarity modes with sample-rate clamp. Rust/patch-service and 121 Node tests passed; muted browser verified authored inverted stereo and pre-monitor level.

Next: v0.233.0 — explicit native stereo input and device permission UX.

Integrated verification: 308 Rust workspace tests, 9 optional CLAP tests, 121 Node tests, 72/72 muted browser checks on each root and Pages path, all nine editor coverage gates, and 37/37 DSP semantic mutants passed. DSP source 98.17% line (13,332/13,581) and 86.47% branch (2,352/2,720) coverage, formatting, Clippy, dependency audits, and exact milestone metadata passed. The prior v0.229 run also completed 35/35 mutants. No PR, deployment, release, physical device access, recording, or external music.
