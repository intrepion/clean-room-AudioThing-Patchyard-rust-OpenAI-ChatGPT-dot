# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.449.0 — Extract the already-tested strict Rust patch document validator into a small shared format crate with only DSP + existing serde/serde_json; retain patch-service re-export and byte/schema behavior. Verify lockfile and no server runtime dependency in native clients.. Extract existing bounded validator into an independent Rust crate, preserving service re-export and exact schema behavior without server dependencies.

Next: v0.450.0 — Expose typed validated topology (stable authored node IDs, module codes, coordinates, signed cables and labels) and explicit unsupported feature inventory; never ignore an unsupported field..
