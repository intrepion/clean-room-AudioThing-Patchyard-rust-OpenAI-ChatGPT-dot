# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.229.0 — spectrum peak hold and spectral window selection. Selectable coherent-gain Hann/rectangular/Hamming/Blackman windows and bounded independent stereo peak hold with overlay and reset rules. Native DSP tests, 118 Node tests, and three targeted muted browser tests passed.

Next: v0.230.0 — phase correlation meter.

Integrated verification: 304 Rust workspace tests, 9 optional CLAP tests, 118 Node tests, 69/69 muted browser checks on both root and Pages paths, nine per-component editor coverage gates, DSP source 98.15% line / 86.32% branch, formatting, Clippy, and both dependency audits passed. Full DSP semantic mutation rerun (35 cases) is in progress; it includes waveform stability and spectral gain correction. No PR, deployment, release, physical device access, recording, or external music.
