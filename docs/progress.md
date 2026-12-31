# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.181.0 — stereo compressor sidechain opt-in. Linked stereo compressor module 97 uses a shared peak detector, stereo-preserving gain, and explicit opt-in third sidechain input. Restart-only threshold, ratio, attack, release, makeup, and source. 222 DSP unit/integration tests, 12 patch-service tests, and 82 exact WASM Node tests.

Next: v0.182.0 — multiband limiter and intersample peak estimate.

Integrated verification: 255 workspace Rust tests, 9 optional CLAP tests, 82 Node tests, 43 muted browser checks on each of root and Pages paths (42-suite plus new targeted regression), 14/14 focused semantic mutants, DSP source 98.20% line / 85.75% branch coverage including embedded test bodies, formatting, Clippy, and dependency audits passed. Dense six-node room chain uninstrumented 48 kHz/128-frame p99 0.054 ms. Project-only debug incremental cache removed, with 26 GiB free and private packages retained.
