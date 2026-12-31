# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.98.0 — native output backend. Native output-only CPAL adapter uses shared Rust graph in allocation-free sample callback, maps mono/stereo/extra channels, limits monitor level, and opens only after explicit Space. Audio stops on focus loss or repeat toggle. Synthetic callback tests and actual headless graphics pass; no physical audio device opened.

Next: v0.99.0 — native device negotiation and recovery.
