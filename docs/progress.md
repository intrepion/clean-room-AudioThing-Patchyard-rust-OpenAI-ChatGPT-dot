# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.326.0 — sample playback velocity control with deterministic per-voice gain. Optional fourth sample voice velocity input and latched 0.25–4 response exponent without changing disconnected playback. Native DSP/service, WASM/Node, and muted authoring passed.

Integration: 485 Rust tests, 18 optional CLAP tests, 196 Node tests, 141 muted browser checks per root/Pages layout, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 20,349/20,634 lines (98.62%) and 4,018/4,534 branches (88.62%), both Clippy runs, dependency audits, and exact checkpoint verification passed. Full DSP mutation gate killed all 107/107 mutants.

Next: v0.327.0 — per-voice stereo positioning with reproducible spread and explicit gain policy.
