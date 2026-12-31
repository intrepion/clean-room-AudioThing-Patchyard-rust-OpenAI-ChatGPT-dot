# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.185.0 — buffer recorder opt-in and explicit duration limits. Graph buffer recorder module 101: explicit nonserialized host arm/stop/clear, preallocated bounded five-second or 262144-frame storage, graph stereo passthrough, read only after stop, and shared plan memory accounting. Offline browser capture into a session-only PCM16 sampler rejects device input, supports cancellation, and does not monitor or persist. Synthetic native and WASM/capture tests passed.

Next: v0.186.0 — loop points and crossfaded boundaries.
