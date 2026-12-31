# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.171.0 — reverse-buffer echo. Reverse-buffer echo module 91, two preallocated 50–2000 ms windows, previous window reversed with optional 0–10 ms edge fade, signed feedback and mix (135–138). Size/fade restart-only, gain ramps live, exact reversed samples and alternating feedback; bounded resource budget. 206 DSP, 75 WASM Node tests.

Next: v0.172.0 — modulated delay wow and flutter.
