#!/usr/bin/env python3
"""Check sequential milestones and exact version metadata before internal acceptance."""
import json
from pathlib import Path
import re
import subprocess
import sys

root=Path(__file__).resolve().parent.parent
milestone=int(sys.argv[1])
assert 1 <= milestone <= 512, "First consolidated PR boundary is v0.512"
version=f"0.{milestone}.0"
rows=re.findall(r"^- \[( |x)\] v0\.(\d+)\.0 — (.+)$",(root/"docs/roadmap.md").read_text(),re.M)
assert [int(n) for checked,n,_ in rows if checked=="x"]==list(range(1,milestone+1))
assert all((checked=="x")== (int(n)<=milestone) for checked,n,_ in rows)
metadata=json.loads(subprocess.check_output(["cargo","metadata","--locked","--no-deps","--format-version","1"],cwd=root))
assert all(p["version"]==version for p in metadata["packages"])
for name in ("package.json","package-lock.json"):
    data=json.loads((root/"web"/name).read_text())
    assert data["version"]==version
    if "packages" in data:assert data["packages"][""]["version"]==version
assert f"MODULAR AUDIO / {version}" in (root/"web/src/pages/index.astro").read_text()
assert (root/"docs/progress.md").read_text().count(f"Current: v{version}") == 1
assert "Target: v0.512.0" in (root/"docs/progress.md").read_text()
print(f"{milestone} sequential milestones and exact Rust/web {version} metadata verified; target remains v0.512.")
