# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.146.0 — loopable envelope and retrigger policy. Multi-segment loop mode follows held gate and finishes current cycle after release, starts each loop from preceding endpoint, zero-duration loops bounded to one cycle/frame. Retrigger policies 0 reset, 1 continue from current, 2 ignore while active; restart-only controls 41/42. 166 DSP and 50 WASM Node tests.

Next: v0.147.0 — exponential attack and release control.
