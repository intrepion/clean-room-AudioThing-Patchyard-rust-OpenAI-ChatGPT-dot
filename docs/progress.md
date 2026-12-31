# Development checkpoint

Target: v0.1024.0. Branch: dev/v0.128. No PR before all 1024 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.

Current: v0.85.0 — local autosave and recovery. Two alternating validated autosave slots preserve the prior valid revision, debounce committed edits, flush on page exit, recover a torn newest save, and never auto-start audio. Invalid storage remains untouched.

Next: v0.86.0 — offline web app cache.
