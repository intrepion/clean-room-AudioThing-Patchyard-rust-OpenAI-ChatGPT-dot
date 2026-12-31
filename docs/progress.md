# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.233.0 — explicit native stereo input and device permission UX. Native input enabled only through explicit N, defaults monitor muted, V optionally listens, stereo/mono mapping with matching-rate negotiation, bounded atomic SPSC bridge, no recorder coexistence, and fail-closed overflow/disconnect. Four synthetic device-free desktop tests and Clippy passed.

Next: v0.234.0 — native audio buffer size negotiation.
