# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.125.0 — DSP property and mutation coverage hardening. DSP property tests exercise every module at three sample rates, generated graph transactions and invalid control dispatch. Actual LLVM DSP source summaries including embedded unit tests improved 94.60%→97.11% line and 72.84%→80.34% branch; 10/10 focused semantic mutants killed. Pinned future CI coverage and mutation gate.

Next: v0.126.0 — release-build real-time and package benchmarks.
