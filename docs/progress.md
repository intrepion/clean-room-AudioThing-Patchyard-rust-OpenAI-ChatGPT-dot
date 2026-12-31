# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.329.0 — explicit PCM24 edited-copy export with exact signed quantization and source retention. Selectable edited-copy PCM24 precision with exact signed scaling and RIFF format, default PCM16 compatibility, and source retention. Native DSP/service, WASM/Node, and muted bundle export passed.

Integration: 490 Rust tests, 18 optional CLAP tests, 199 Node tests, 144 muted browser checks per root/Pages layout, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 20,619/20,913 lines (98.59%) and 4,083/4,606 branches (88.65%), both Clippy runs, dependency audits, and exact checkpoint verification passed. Full DSP mutation gate killed all 110/110 mutants.

Next: v0.330.0 — explicit float32 edited-copy export with finite and bounded format validation.
