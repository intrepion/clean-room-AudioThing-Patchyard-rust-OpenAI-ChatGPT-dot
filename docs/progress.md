# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.235.0 — native sample rate change and hotplug recovery. First-fault atomic session latch distinguishes route, invalidated format, device, permission, xrun, and queue failures; silences and closes streams, ignores retired generation events, and directs mode-specific explicit retry with freshly negotiated sample rate. Nineteen synthetic desktop tests and Clippy passed.

Next: v0.236.0 — native MIDI reconnect and port selectors.
