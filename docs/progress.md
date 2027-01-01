# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.456.0 — Explicit native save to selected output path, non-overwriting by default, same-directory atomic creation, no paths embedded in document; verify extracted Linux binary and transport equality.. Same-directory atomic non-overwriting save with exact authored identity, private extracted Linux archive, and CLI roundtrip acceptance. Full integration passed: 587 workspace Rust, 19 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 158/158 DSP semantic mutants, 98.41% line/87.99% branch coverage, lint, and both audits.

Next: v0.457.0 — Shared Rust dispatch for existing stable finite control IDs, factor directly out of WASM without changing known semantics; test old/new exact output and control validity..
