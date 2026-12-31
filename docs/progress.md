# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.250.0 — large patch performance on at least two sample rates. Uninstrumented max-size wide graph benchmark, three serial 500-block runs each at 44.1 and 96 kHz; worst p99 427.625 and 442.834 microseconds, stable output checksum, CPU/RSS recorded separately. Linux CI reports timings; no cross-machine timing assertion.

Next: v0.251.0 — numerical DSP regression and sample-block partition invariance for all modules.

Integrated verification: 332 Rust workspace tests, 18 optional CLAP tests, 123 Node tests, 74/74 muted browser tests on each root and Pages path, all nine editor coverage gates, formatting, Clippy, and both dependency audits passed. DSP source remains 98.17% line and 86.47% branch coverage; prior 37/37 DSP mutants remain valid after exact unchanged source, properties, and mutation script verification. Independent CLAP ABI, actual local loopback transfer including 512 KiB exact input and SQLite restart, and allocation gate on the exact v0.250 tree passed. The uninstrumented three-run max-size wide-fanout benchmark recorded worst p99 427.625 µs (44.1 kHz) and 442.834 µs (96 kHz); 208,304 retained compile bytes and zero render allocations in the separate allocator fixture. No external plugin loading, physical audio/MIDI access, PR, deployment, or release.
