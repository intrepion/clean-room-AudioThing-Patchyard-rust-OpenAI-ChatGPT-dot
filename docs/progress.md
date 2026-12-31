# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.384.0 — previous-candidate offline migration and full internal integration checkpoint. Exact prior v0.368 offline upgrade on both URL layouts and internal integration checkpoint; all integration gates passed: 540 Rust, 19 optional CLAP, 238 Node, 178 browser checks per URL layout, 16 editor component gates and 16/16 editor semantic mutants, DSP 22,576/22,894 lines (98.61%) and 4,556/5,122 branches (88.95%), 135/135 DSP semantic mutants, lint, and both dependency audits.

Next: v0.385.0 — bounded directed graph selection traversal by authored identity.
