# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.440.0 — explicit local scale specification export and exact re-import, no private patch/device data, not authored music. Bounded first-party scale JSON, exact local-only preview export and review without graph modification, and editor component gates. Full integration passed: 567 workspace Rust, 19 optional CLAP, 289 Node, 224 browser checks per URL layout, 37/37 editor mutations, 154/154 DSP semantic mutants, 98.41% line/88.12% branch coverage, lint, and both audits.

Next: v0.441.0 — bounded Standard MIDI File import parser for caller-provided bytes; type 0 and type 1 scope, VLQ/channel/running-status strictness, no playback or external data.
