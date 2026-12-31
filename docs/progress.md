# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.116.0 — safe plugin discovery without automatic execution. Bounded explicit-directory inert CLAP discovery: 4 KiB header reads, max 512 entries, ELF/PE/Mach-O fixtures, symlink/nested/oversize rejection, and actual self-built ARM64 plugin header inspection. No third-party plugin directories scanned and no library loaded.

Next: v0.117.0 — opt-in host routing.
