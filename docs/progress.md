# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.246.0 — plugin sandbox/failure containment verification with synthetic fixtures. First-party route failure latch silences subsequent blocks until explicit reset, preserves peer processing, and cancels a pending gesture safely. Only the owned synthetic test process is spawned, verified timeout and child exit containment, external candidates remain refused. Eighteen plugin tests and Clippy passed; no OS sandbox or external plugin hosting claimed.

Next: v0.247.0 — portable patch service import/export conflicts and validation.
