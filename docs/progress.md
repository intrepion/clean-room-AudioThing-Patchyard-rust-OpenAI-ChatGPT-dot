# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.320.0 — exact offline compatibility rehearsal for old PCM16 bundles and new-format private attachments. Exact two-tree offline source compatibility rehearsal configured with real v0.302 PCM16 bundle and current PCM24 private bundle; both root and Pages-path exact offline upgrades passed: old PCM16 and new PCM24 private bundle bytes, prior draft/preset preservation, and new WASM hash verified. Integrated verification: 473 Rust workspace tests, 18 optional CLAP tests, 190 Node tests, 135/135 muted browser checks at both URL layouts, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 98.61% line and 88.56% branch coverage, both Clippy configurations, and Rust/npm dependency audits passed. Full DSP mutation suite: 101/101 semantic mutants killed. v0.319 uninstrumented media benchmark p99: decode 0.190–0.238 ms, full edit 0.256–0.378 ms, AIFF conversion 0.375 ms (32,768 stereo frames).

Next: v0.321.0 — one-shot and loop player fractional semitone varispeed with exact neutral and fixed-point phase.
