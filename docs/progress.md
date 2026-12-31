# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.240.0 — native Android audio focus and route change handling. Android first-fault focus/route latch and track-rate checks stop output even during short writes/backpressure; specific interrupted state, explicit new sink on retry, stale sink events isolated. Three device-free Kotlin JNI smokes passed; Android SDK and physical runtime deferred.

Next: v0.241.0 — open plugin parameter descriptor compatibility.
