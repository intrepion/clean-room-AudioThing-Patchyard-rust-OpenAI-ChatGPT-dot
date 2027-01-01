"""Mark only a previously tested sequential milestone; never publishes a PR."""
import json
import re
import sys
from pathlib import Path
n = int(sys.argv[1])
assert 1 <= n <= 512, "First consolidated PR boundary is v0.512"
root = Path(__file__).resolve().parent.parent
road = root / 'docs/roadmap.md'
s = road.read_text()
assert len(re.findall(r'^- \[x\] v0\.',s,re.M)) == n-1
old = f'- [ ] v0.{n}.0 — '
assert old in s
road.write_text(s.replace(old, f'- [x] v0.{n}.0 — ',1))
p = root / 'Cargo.toml'
p.write_text(re.sub(r'^version = "0\.\d+\.0"$', f'version = "0.{n}.0"', p.read_text(), flags=re.M))
for name in ('package.json', 'package-lock.json'):
    p = root / 'web' / name
    d = json.loads(p.read_text())
    d['version'] = f'0.{n}.0'
    if 'packages' in d:
        d['packages']['']['version'] = d['version']
    p.write_text(json.dumps(d,indent=2)+'\n')
p = root/'web/src/pages/index.astro'
p.write_text(re.sub(r'MODULAR AUDIO / 0\.\d+\.0', f'MODULAR AUDIO / 0.{n}.0', p.read_text()))
p = root/'docs/progress.md'
desc = re.search(rf'^- \[x\] v0\.{n}\.0 — (.*)$',road.read_text(),re.M)[1]
next_desc = re.search(rf'^- \[ \] v0\.{n+1}\.0 — (.*)$',road.read_text(),re.M)
p.write_text(f'# Development checkpoint\n\nTarget: v0.512.0. Branch: dev/v0.128. No PR before all 512 milestones are implemented and verified. Work on Omarchy, serial builds, bounded disk. No cloud resources, system installs, or publication without authorization.\n\nCurrent: v0.{n}.0 — {desc}. {sys.argv[2]}\n\nNext: '+(f'v0.{n+1}.0 — {next_desc[1]}.' if next_desc else ('Consolidated PR after final acceptance.' if n == 512 else 'Define the next concrete milestone before continuing; no PR.'))+'\n')
