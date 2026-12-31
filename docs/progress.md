# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.419.0 — explicit per-step rest mask (separate from probability and pitch lane), portable bank copy/swap/clear, exact gate/pitch semantics. Independent authored rest flags suppress gate while preserving pitch/accent, including reverse, copy/swap/clear and portable fields.

Next: v0.420.0 — per-step nonnegative micro-delay bounded by rate and next-clock cancellation, gate only after scheduled delay, deterministic reset/overlap behavior; never anticipate clock.
