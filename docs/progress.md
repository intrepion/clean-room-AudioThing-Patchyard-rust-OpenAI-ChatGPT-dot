# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.195.0 — ratchets with deterministic sample events. Per-step 1–8 ratchets divide an authored gate time at exact integer sample boundaries, with at least one low frame between repeated pulses and deterministic reduction when too short. Early clock or reset cancels prior burst. Accented non-rest gate now always crosses shared Schmitt threshold (0.6–1.0). Exact odd-length and short ratchet fixtures passed.

Next: v0.196.0 — per-step conditional gates and probability.
