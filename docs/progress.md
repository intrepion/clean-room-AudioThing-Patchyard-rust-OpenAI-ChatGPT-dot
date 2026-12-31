# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.310.0 — strict big-endian AIFF PCM parser and explicit canonical WAV conversion for local source files. Strict bounded uncompressed AIFF16/24 conversion into same-width PCM WAV with exact positive integral extended-rate representation, frame count, offset, and endian validation. Native DSP/service, WASM/Node conversion, and existing muted attachment regressions passed; explicit browser workflow follows.

Next: v0.311.0 — web/private bundle AIFF conversion workflow with original retained and conversion fingerprint verification.
