# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.488.0 — Native startup/idle CPU/RSS and headless frame-time benchmark, no unrelated process sampling or physical audio.. Three uninstrumented native headless processes, 120 completed offscreen frames, own idle CPU and peak RSS. Full integration passed: 609 workspace Rust, 20 optional CLAP, 296 Node, 228 browser checks per URL layout, 38/38 editor mutations, 160/160 DSP semantic mutants, 98.53% line/88.12% branch coverage, lint, both audits.

Next: v0.489.0 — CLAP binary and render resource measurements in uninstrumented release mode; compare against exact prior baseline..
