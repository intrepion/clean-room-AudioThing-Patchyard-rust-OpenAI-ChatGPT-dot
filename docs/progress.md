# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.119.0 — SQLite storage and versioned patch sync. SQLite 0.44 bundled persistent store with explicit path and schema/application identity, retained eight revisions, bounded DB pages and worker slots, atomic independent-connection CAS, exact GetPatch revision and ListVersions. Actual two-process restart rehearsal and four Rust integration tests passed.

Next: v0.120.0 — local-first conflict resolution and permissions.
