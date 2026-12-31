# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.208.0 — all-notes-off and device reconnect recovery. Target-scoped disconnect recovery preserves authored settings and unrelated schedules, clears held/expression/CC/clock state, emits software-output panic, and requires a fresh source. Workspace Rust and 97 Node tests passed; desktop queue reconnection verified with synthetic packets.

Next: v0.209.0 — cable gain and polarity inline control.

Integrated verification: 293 workspace Rust tests, 9 optional CLAP tests, 97 Node tests, 49 muted browser checks each at root and Pages paths, 32/32 focused semantic mutants, DSP source 98.03% line / 86.06% branch including embedded tests, formatting, Clippy, and dependency audits passed. Synthetic 16-layer packet output benchmark p99 42.042 µs per 128-frame block; no hardware device opened or MIDI transmitted. No PR, deployment, or release.
