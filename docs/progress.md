# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.249.0 — compiled graph memory/allocation regression at wide fan-out. Independent allocator regression at exact 256 nodes, 1,024 edges, 127-way source fanout, 44.1/96 kHz: 489 compile allocations, 208,304 retained and 209,328 peak tracked bytes each; zero allocations/frees for 16,384 rendered frames, then all released. Separate release fixture gates CI, not timing.

Next: v0.250.0 — large patch performance on at least two sample rates.
