# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.337.0 — reusable bounded overlap-add transform core with exact identity latency and numerical reconstruction tests. Preallocated 1024-point overlap-add identity core with fixed 1024-frame latency, numerical reconstruction, exact scalar bin processing, reset and finite-input tests. Native DSP/service, Node, and muted workflow regression passed.

Next: v0.338.0 — frequency-domain stereo band isolation with authored pass/reject range and latency-aligned wet mix.
