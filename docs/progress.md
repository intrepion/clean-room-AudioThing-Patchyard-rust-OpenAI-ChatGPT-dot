# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.335.0 — sample slice audition through explicit offline renders, never automatic playback. Explicit local bounded-attenuation PCM16 audition copy, strict canonical header and nonaliasing source preservation, no automatic audio output. Native/service, Node, muted render/download, 100% audition lines/branches, and 13 editor mutants passed.

Integration: 493 Rust tests, 18 optional CLAP tests, 208 Node tests, 150 muted browser checks per root/Pages layout, 15 editor coverage gates (navigator and audition both 100% lines/branches), 13/13 editor semantic mutants, DSP 20,801/21,098 lines (98.59%) and 4,122/4,654 branches (88.57%), both Clippy runs, dependency audits, and exact checkpoint verification passed. Full DSP mutation gate killed all 114/114 mutants.

Next: v0.336.0 — integrated sample workflow CPU and memory benchmark plus exact private bundle rehearsal.
