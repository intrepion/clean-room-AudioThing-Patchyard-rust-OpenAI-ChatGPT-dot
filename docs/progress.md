# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.106.0 — iOS audio session. Native iOS AVAudioSession/AVAudioSourceNode output candidate, explicit start at negotiated sample rate, single render lease, stop on interruptions and route changes, and no input capture. Actual Swift host mock-driver lifecycle verified failure, retry, stop, and shared engine rendering; Apple framework build remains pending.

Next: v0.107.0 — iOS Metal rack UI.
