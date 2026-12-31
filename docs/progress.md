# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.149.0 — envelope gate threshold and hysteresis. Normalized Schmitt gate thresholds for single, dual, and multi-segment envelopes. Controls 55–58 independently select rising threshold and fall hysteresis; minimum fall threshold ensures gate zero releases, default 0.5/0 preserves behavior, nonfinite is low. Noisy ramp, loop release and independent dual WASM gates; 170 DSP, 53 Node tests and service control validation.

Next: v0.150.0 — transient detector and holdoff.
