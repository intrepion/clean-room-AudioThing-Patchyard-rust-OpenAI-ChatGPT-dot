# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.457.0 — Shared Rust dispatch for existing stable finite control IDs, factor directly out of WASM without changing known semantics; test old/new exact output and control validity.. Direct Rust authored scalar dispatcher shared by WASM, deterministic parity and absent-target rejection.

Next: v0.458.0 — Move supported oscillator/general scalar authored controls into shared portable native plan preparation; reject unknown/unimplemented controls with exact label, no silent defaulting..
