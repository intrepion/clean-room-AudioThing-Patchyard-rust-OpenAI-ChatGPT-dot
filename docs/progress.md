# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.251.0 — numerical DSP regression and sample-block partition invariance for all modules. Shared caller-owned stereo input block rendering, atomic invalid length rejection, exact all-109-module nonzero/invalid stimulus partition equivalence at 8, 44.1, 48, 96, and 384 kHz, independent meter/transport/frame counts. Fourteen deterministic properties and Clippy passed; new external input block mutant scheduled.

Next: v0.252.0 — deterministic corruption/property tests for patch and preset import.
