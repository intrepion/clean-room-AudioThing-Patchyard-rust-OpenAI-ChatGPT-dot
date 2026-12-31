# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.336.0 — integrated sample workflow CPU and memory benchmark plus exact private bundle rehearsal. Exact PCM24 media bundle and independent source-marker restore passed; serial uninstrumented sample workflow p99 6.041–51.208µs per 128-frame block at 48/96k. Native/service, Node, and muted workflow test passed.

Next: v0.337.0 — reusable bounded overlap-add transform core with exact identity latency and numerical reconstruction tests.
