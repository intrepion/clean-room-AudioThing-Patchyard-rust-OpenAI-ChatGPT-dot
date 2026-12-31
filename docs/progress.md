# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.159.0 — multiband dynamics. Multiband dynamics module 82 splits complementary low/mid/high bands via serial crossovers, independent compressor envelopes, thresholds and ratios, shared attack/release, live crossover and wet/dry controls 84–94. Unity-ratio default reconstructs input; independent low-band compression matches reference and dry ramp reaches exact endpoint. 186 DSP, 63 WASM Node tests.

Next: v0.160.0 — transient shaper.
