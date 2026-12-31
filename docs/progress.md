# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.187.0 — sample playback reverse and retrigger. Reverse source traversal with fractional-rate interpolation, crossfaded reverse loops, and selectable rising-edge restart, ignore-while-active, or toggle playback. PCM attachment preserves all controls. 232 DSP tests, 13 service tests, 85 Node tests, and explicit offline graph capture browser regression passed.

Next: v0.188.0 — sample waveform trim and normalize preview.

Integrated verification: 266 workspace Rust tests, 9 optional CLAP tests, 85 Node tests, 44 muted browser checks each on root and Pages paths, 18/18 focused semantic mutants, DSP source 98.25% line / 85.89% branch including embedded test bodies, formatting, Clippy, and dependency audits passed. New capture duration label required exact existing WAV render test locators; both complete suites reran successfully. Five-node dynamics chain p99 with cubic peak estimate 0.047 ms at 48 kHz/128 frames.
