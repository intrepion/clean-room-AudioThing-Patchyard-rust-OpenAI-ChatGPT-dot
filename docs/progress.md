# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.188.0 — sample waveform trim and normalize preview. Sample waveform preview uses strict shared Rust PCM decoder, selected half-open source-frame range, up to 512 stereo min/max bins, and shared peak normalization with silence-safe gain; canonical stereo WAV copy at original rate. Explicit Apply replaces session attachment only, source bytes unchanged. Native, WASM, and muted browser preview/edit regressions passed.

Next: v0.189.0 — sampler polyphony and voice limits.
