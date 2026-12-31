# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.109.0 — native Kotlin bridge. Kotlin/JVM and C JNI bridge linked to the real Rust engine; 55 descriptors, independent handles, rejected invalid ports and buffers (including misaligned direct memory), stereo rendering, silent graph edits, and idempotent close verified on Linux. Android SDK/device build remains pending.

Next: v0.110.0 — Android low-latency audio adapter.
