# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.250.0 — large patch performance on at least two sample rates. Uninstrumented max-size wide graph benchmark, three serial 500-block runs each at 44.1 and 96 kHz; worst p99 427.625 and 442.834 microseconds, stable output checksum, CPU/RSS recorded separately. Linux CI reports timings; no cross-machine timing assertion.

Next: v0.251.0 — numerical DSP regression and sample-block partition invariance for all modules.
