# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.161.0 — soft saturation modes with transfer-curve tests. Soft waveshaper now supports tanh, rational, smooth cubic, and normalized arctan curves via restart-only integer control 98; all odd and monotonic, unity small-signal slope, bounded output, same optional rate-aware oversampling. Existing tanh default unchanged. 189 DSP, 65 WASM Node tests.

Next: v0.162.0 — diode-inspired asymmetric shaping.
