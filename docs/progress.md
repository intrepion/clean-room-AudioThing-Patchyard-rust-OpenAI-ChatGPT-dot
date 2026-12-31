# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.165.0 — user-supplied impulse response convolution. WAV impulse convolver 87 uses caller-selected PCM16 stereo/mono impulse response, direct independent L/R convolution, fractional-time tap resampling, per-channel L1 normalization, 2,048-tap per-kernel/4,096-tap plan cap, 111 live mix and bypass without IR. Local WAV picker and offline/live session-only attachment; 195 DSP and 69 Node tests using synthetic impulses.

Next: v0.166.0 — partitioned convolution performance.
