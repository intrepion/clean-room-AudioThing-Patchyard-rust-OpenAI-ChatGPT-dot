# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.239.0 — native iOS audio interruption and route change handling. iOS interruption, route change, configuration change, and media-service-reset events close and invalidate the session, ignore stale callbacks and interruption-ended auto-resume, rebuild the engine at a fresh rate on explicit start, and report reason. Three device-free Swift/Rust bridge smokes and iOS-target Swift syntax parse passed; Apple SDK/physical runtime deferred.

Next: v0.240.0 — native Android audio focus and route change handling.
