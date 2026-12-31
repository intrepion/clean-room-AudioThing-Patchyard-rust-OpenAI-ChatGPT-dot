# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.95.0 — stereo audio input opt-in. Append-only stereo input module and sample-frame Rust/WASM input path; browser source acquisition is a distinct explicit user action, mutes monitor before connection, and releases every track on stop/cancel. Synthetic offline stereo matches Rust sample-for-sample; denial and synthetic lease lifecycle verified without accessing a physical microphone.

Next: v0.96.0 — offline WAV bounce and safe recording.
