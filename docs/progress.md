# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.380.0 — device-independent exact native buffering verification probe. Rust tests and exact Linux release executable verify alignment at three reference rates, before any window/audio device.

Integration at v0.380: 538 Rust workspace tests, 18 optional CLAP tests, 238 Node tests, 178/178 muted Chromium tests on each root and Pages path, 16 editor coverage gates, 16/16 editor semantic mutants, DSP 22,521/22,839 lines (98.61%) and 4,552/5,118 branches (88.94%). Swift syntax and three host checks passed; Kotlin JNI, playback, and authored scene host checks passed. Linux release-mode buffering probe (source before metadata bump) verified 1,245/1,264/1,504 aligned frames at 44.1/48/96 kHz without devices. Exact extracted archive check is v0.382. Formatting, exact workspace lock metadata, both lint gates, and dependency audits passed. Full DSP mutation gate killed all 133/133 mutants.

Next: v0.381.0 — independently verify first-party CLAP compatibility against pinned validator and address observed defects.
