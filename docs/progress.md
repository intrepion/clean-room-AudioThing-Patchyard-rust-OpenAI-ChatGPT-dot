# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.243.0 — plugin state serialization and restoration. Versioned fixed 20-byte checksum-protected gain state, transactional decode, exact short-stream read/write and malformed stream rejection, atomic pending CLAP load with value rescan and independent host-route restoration. Rust tests, Clippy and independent C host passed; no host audio or timeline persisted.

Next: v0.244.0 — plugin automation smoothing and gesture lifecycle.
