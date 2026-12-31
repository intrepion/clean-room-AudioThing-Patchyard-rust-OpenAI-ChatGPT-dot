# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.323.0 — gated release playback with configurable fade and deterministic interruption/retrigger. Optional falling gate release with bounded duration, exact per-frame ramp, zero-time stop, and deterministic restart/ignore behavior across ordinary and ping-pong loops; native DSP/service, WASM/Node, and muted authored patch passed.

Integration: 479 Rust tests, 18 CLAP tests, 193 Node tests, 138 muted browser checks per root/Pages layout, 12 editor coverage gates, 5/5 editor semantic mutants, DSP 20,125/20,408 lines (98.61%) and 3,960/4,470 branches (88.59%), both Clippy runs, dependency audits, and exact checkpoint verification passed. Full DSP mutation gate killed all 104/104 mutants.

Next: v0.324.0 — voltage-controlled sample scrub module with isolated region and fractional interpolation.
