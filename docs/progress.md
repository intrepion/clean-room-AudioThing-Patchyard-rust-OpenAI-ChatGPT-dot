# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.432.0 — mono low/high/last note priority modes with exact held-note return and retrigger control; preserve last-note default. Last, low, and high priority with portable numeric control and exact deferred note fallback. Full integration passed: 559 workspace Rust, 19 optional CLAP, 281 Node, 217 browser checks per URL layout, 33/33 editor mutations, 150/150 DSP semantic mutants, 98.55% line/88.54% branch coverage, lint, and both audits.

Next: v0.433.0 — alternative poly voice allocation policy (oldest/quietest/released priority) deterministic tie break, measured CPU and note-state tests.
