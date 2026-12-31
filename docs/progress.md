# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.268.0 — through-zero linear frequency modulation and negative phase-step regression. Existing signed FM oscillator now supports a smoothed signed Hz offset and independent fourth-socket phase reset. Static zero/negative phase, independently held reset/FM, live smoothing, and wrong-target validation verified in Rust and WASM; muted browser patch roundtrip passed. Existing default offset and reset connection retain legacy output.

Next: v0.269.0 — bounded original/user-authored wavetable frame import and interpolation.
