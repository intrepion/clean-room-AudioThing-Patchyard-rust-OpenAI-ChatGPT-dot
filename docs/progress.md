# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.291.0 — pulse width and period measurement with validity and missing-clock expiry. Pulse width and period (140), one coherent completed-cycle pair with optional duty fraction, bounded timeout, and explicit reset; invalid measurements return zero. Native exact timing and expiry reference, strict service/WASM validation, and muted browser roundtrip passed. Full integration follows.

Next: v0.292.0 — CV-addressed three-way signal selector with optional bounded transition smoothing.
