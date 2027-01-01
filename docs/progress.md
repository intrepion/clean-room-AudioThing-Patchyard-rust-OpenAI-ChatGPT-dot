# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.460.0 — Shared exact transport and MIDI timeline compilation into native plan preparation, including same-tick order and rational rounding; only caller-provided authored data and isolated synthetic tests.. Shared integer-rational event timing, stopped native load and roundtrip, and target deletion semantics. Full integration passed: 591 workspace Rust, 19 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 158/158 DSP semantic mutants, 98.53% line/88.15% branch coverage, lint, and both audits.

Next: v0.461.0 — Shared native graph bypass and signed cable semantics in load/save, test stopped restoration and no output until explicit monitor..
