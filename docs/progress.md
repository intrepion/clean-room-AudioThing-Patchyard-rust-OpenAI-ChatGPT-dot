# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.242.0 — host transport adapter and tempo timeline. Validated optional signed host position, bar/time signature, loop, recording and preroll metadata; atomic timeline snapshots coexist with timed tempo/gain and are cleared on reset/deactivate. Rust plugin tests, Clippy and independent CLAP C host verified malformed metadata rejects the whole block.

Next: v0.243.0 — plugin state serialization and restoration.
