# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.452.0 — Export current native topology to the canonical v1 document, including portable stable IDs, metadata, and default empty macro/automation collections; independent web/Rust decode fixture, exact topology roundtrip.. Deterministic v1 JSON roundtrip with stable IDs, signed gain, canonical metadata, explicit rejection of incomplete mappings. Full integration passed: 581 workspace Rust, 19 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 158/158 DSP semantic mutants, 98.41% line/87.99% branch coverage, lint, and both audits.

Next: v0.453.0 — Native stopped-only CLI --inspect-patch explicit local file path, bounded read, no audio/device/window startup; report unsupported features and graph budgets..
