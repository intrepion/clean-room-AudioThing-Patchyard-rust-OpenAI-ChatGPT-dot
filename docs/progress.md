# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.247.0 — portable patch service import/export conflicts and validation. Portable 1.1 MB bounded exact-document envelope, explicit destination revision and ID, authenticated ExportPatch/ImportPatch Connect RPCs, strict metadata/unknown-field validation and owner-only import. Memory/SQLite tests and actual 512 KiB loopback transfer/restart passed.

Next: v0.248.0 — offline multi-client sync and privacy boundary regression.
