# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.182.0 — multiband limiter and intersample peak estimate. Multiband lookahead limiter module 98: complementary low/mid/high splits, three independent five-ms band windows, final five-ms output limiter, optional four-point cubic quarter-frame overshoot estimation, and bounded storage. Exact 10 ms latency, low-level unity, and known 1.25 intersample estimate verified; not a certified true-peak meter.

Next: v0.183.0 — noise gate with hysteresis and hold.
