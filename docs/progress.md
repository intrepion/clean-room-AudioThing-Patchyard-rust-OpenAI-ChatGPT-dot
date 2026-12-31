# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.166.0 — partitioned convolution performance. Hybrid convolution: direct head 128 taps with partitioned 256-point FFT overlap-add tail scheduled one 128-frame block ahead, no extra block latency, short IRs remain direct. Per-kernel limit 16,384 and plan 32,768 resampled taps. Tests match direct every sample incl. 16k, actual WASM tail positions; benchmark 8192 stereo taps p99 1.020ms direct versus 0.076ms hybrid rack, max f32 error 0. 197 DSP/70 Node tests.

Next: v0.167.0 — stereo cabinet-style filtering without proprietary IR.
