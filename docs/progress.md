# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.376.0 — Swift typed buffering ABI and authored identity mapping. Swift host tests verify typed results and nonconsecutive authored scene-node mapping, without opening audio. Focused Rust and native host checks passed.

Integration at v0.376: 537 Rust workspace tests, 18 optional CLAP tests, 238 Node tests, 178/178 muted Chromium tests on each root and Pages path, 16 editor coverage gates, 16/16 editor semantic mutants, DSP 22,521/22,839 lines (98.61%) and 4,552/5,118 branches (88.94%). Three Swift host checks passed for ABI, playback control, and scene geometry without devices. Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 133/133 mutants.

Next: v0.377.0 — native iOS inspector and reference picker with host checks.
