# Development checkpoint

Target: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.342.0 — selective frequency-range spectral hold with authored low/high boundaries and live mix. Gated capture, authored frequency-range isolation, measured phase advance, bounded release, and aligned mix. Moved large fixed state onto preallocated heap and verified resource-cap rejection without increasing thread stack. Focused Rust, service, WASM, and browser tests passed.

Next: v0.343.0 — bounded spectral frequency remapping with measured phase continuity and explicit quality limits.
