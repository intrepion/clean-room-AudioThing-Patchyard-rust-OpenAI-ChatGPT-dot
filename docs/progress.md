# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.105.0 — native Swift engine bridge. Native C ABI with independent Rust handles, transactional edit/catalog API, explicit monitor mailbox and planar/interleaved caller-owned buffers. Actual Swift host smoke linked and tested the Rust engine; ARM64 iOS device and simulator static archives built with exported symbol checks. Apple SDK/Xcode app linking remains unverified.

Next: v0.106.0 — iOS audio session.
